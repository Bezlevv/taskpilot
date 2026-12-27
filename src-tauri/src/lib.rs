#![allow(unsafe_op_in_unsafe_fn)]

mod win;

#[cfg(test)]
mod backend_tests;

use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::sync::Mutex;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, State};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::win::error::{AppError, AppResult};
use crate::win::i18n::tr;
use crate::win::types::*;
use crate::win::util::to_wide;

pub struct AppState {
    inner: Mutex<Inner>,
}

struct Inner {
    sampler: win::processes::ProcessSampler,
    perf: win::perf::PerfCollector,
    icons: HashMap<String, Option<String>>,
    last_gpu: HashMap<u32, f32>,
    widget: win::widget::WidgetCfg,
}

impl AppState {
    fn new() -> Self {
        let sys = win::system::system_info();
        Self {
            inner: Mutex::new(Inner {
                sampler: win::processes::ProcessSampler::new(sys.logical_cores),
                perf: win::perf::PerfCollector::new(),
                icons: HashMap::new(),
                last_gpu: HashMap::new(),
                widget: win::widget::WidgetCfg::default(),
            }),
        }
    }
}

fn join_err<E: std::fmt::Display>(e: E) -> AppError {
    AppError::internal(tr(
        &format!("Ошибка фоновой задачи: {}", e),
        &format!("Background task error: {}", e),
    ))
}

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn quit_app(app: &tauri::AppHandle) {
    log::info!("TaskPilot exit requested");
    if let Some(w) = app.get_webview_window(win::widget::WIDGET_LABEL) {
        let _ = w.close();
    }
    app.exit(0);
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(
        app,
        "show",
        "Открыть TaskPilot / Open TaskPilot",
        true,
        None::<&str>,
    )?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Выход / Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &sep, &quit])?;
    let mut builder = TrayIconBuilder::with_id("main-tray")
        .tooltip("TaskPilot")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "quit" => quit_app(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let text = format!("{}", info);
        log::error!("PANIC: {}", text);
        if let Ok(base) = std::env::var("LOCALAPPDATA") {
            let dir = std::path::PathBuf::from(base)
                .join("com.bezlevv.taskpilot")
                .join("logs");
            let _ = std::fs::create_dir_all(&dir);
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("panic.log"))
            {
                use std::io::Write;
                let _ = writeln!(f, "[{}] {}", win::util::now_unix_ms(), text);
            }
        }
        default_hook(info);
    }));
}

#[tauri::command]
async fn get_snapshot(state: State<'_, AppState>) -> AppResult<Snapshot> {
    let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
    let perf = inner.perf.collect();
    let processes = inner.sampler.sample(&perf.gpu_by_pid);
    inner.last_gpu = perf.gpu_by_pid;
    Ok(Snapshot {
        timestamp_ms: win::util::now_unix_ms(),
        uptime_secs: win::system::uptime_secs(),
        elevated: win::system::is_elevated(),
        system: win::system::system_info(),
        cpu: perf.cpu,
        memory: win::system::memory_stats(),
        disks: perf.disks,
        network: perf.network,
        gpus: perf.gpus,
        gpu_available: perf.gpu_available,
        processes,
    })
}

#[tauri::command]
async fn kill_process(pid: u32, tree: bool) -> AppResult<String> {
    let n = win::processes::kill_process(pid, tree)?;
    let msg = if n > 1 {
        tr(
            &format!("Завершено процессов: {}", n),
            &format!("Terminated processes: {}", n),
        )
    } else {
        tr("Процесс завершён.", "Process terminated.")
    };
    log::info!("kill_process pid={} tree={} -> {}", pid, tree, msg);
    Ok(msg)
}

#[tauri::command]
async fn set_language(lang: String) -> AppResult<()> {
    win::i18n::set_lang(&lang);
    log::info!("language set to {}", lang);
    Ok(())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct TaskbarWidgetConfig {
    enabled: bool,
    #[serde(default)]
    align: String,
    #[serde(default)]
    overlay: bool,
}

#[tauri::command]
async fn sync_taskbar_widget(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    config: TaskbarWidgetConfig,
) -> AppResult<()> {
    let cfg = win::widget::WidgetCfg {
        enabled: config.enabled,
        align: if config.align == "left" || config.align == "right" {
            config.align
        } else {
            "center".to_string()
        },
        overlay: config.overlay,
    };
    let changed = {
        let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        let changed = inner.widget.enabled != cfg.enabled
            || inner.widget.align != cfg.align
            || inner.widget.overlay != cfg.overlay;
        inner.widget = cfg.clone();
        changed
    };
    if changed {
        log::info!(
            "taskbar widget enabled={} align={} overlay={}",
            cfg.enabled,
            cfg.align,
            cfg.overlay
        );
    }
    win::widget::apply(&app, &cfg, 0)
}

#[tauri::command]
async fn taskbar_widget_size(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    width: u32,
) -> AppResult<()> {
    let cfg = {
        let inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.widget.clone()
    };
    win::widget::apply(&app, &cfg, width)
}

#[tauri::command]
async fn suspend_process(state: State<'_, AppState>, pid: u32, suspend: bool) -> AppResult<()> {
    win::processes::set_suspended(pid, suspend)?;
    let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
    inner.sampler.mark_suspended(pid, suspend);
    log::info!("suspend_process pid={} suspend={}", pid, suspend);
    Ok(())
}

#[tauri::command]
async fn set_priority(pid: u32, priority: String) -> AppResult<()> {
    win::processes::set_priority(pid, &priority)?;
    log::info!("set_priority pid={} priority={}", pid, priority);
    Ok(())
}

#[tauri::command]
async fn set_ecoqos(pid: u32, enabled: bool) -> AppResult<()> {
    win::processes::set_ecoqos(pid, enabled)?;
    log::info!("set_ecoqos pid={} enabled={}", pid, enabled);
    Ok(())
}

#[tauri::command]
async fn set_affinity(pid: u32, cores: Vec<u32>) -> AppResult<()> {
    win::processes::set_affinity(pid, &cores)?;
    log::info!("set_affinity pid={} cores={:?}", pid, cores);
    Ok(())
}

#[tauri::command]
async fn get_process_details(state: State<'_, AppState>, pid: u32) -> AppResult<ProcessDetails> {
    let gpu = {
        let inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.last_gpu.clone()
    };
    win::processes::process_details(pid, &gpu)
}

#[tauri::command]
async fn open_file_location(path: String) -> AppResult<()> {
    if path.trim().is_empty() {
        return Err(AppError::invalid(tr(
            "Путь к файлу неизвестен.",
            "File path is unknown.",
        )));
    }
    let clean = path.replace('"', "");
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", clean))
        .spawn()
        .map_err(|e| {
            AppError::io(tr(
                &format!("Не удалось открыть проводник: {}", e),
                &format!("Failed to open Explorer: {}", e),
            ))
        })?;
    Ok(())
}

#[tauri::command]
async fn open_logs_folder(app: tauri::AppHandle) -> AppResult<()> {
    let dir = app.path().app_log_dir().unwrap_or_else(|_| {
        std::env::var("LOCALAPPDATA")
            .map(|b| {
                std::path::PathBuf::from(b)
                    .join("com.bezlevv.taskpilot")
                    .join("logs")
            })
            .unwrap_or_else(|_| std::env::temp_dir())
    });
    let _ = std::fs::create_dir_all(&dir);
    std::process::Command::new("explorer.exe")
        .arg(&dir)
        .spawn()
        .map_err(|e| {
            AppError::io(tr(
                &format!("Не удалось открыть папку журнала: {}", e),
                &format!("Failed to open the logs folder: {}", e),
            ))
        })?;
    Ok(())
}

#[tauri::command]
async fn get_taskmgr_replacement() -> AppResult<bool> {
    Ok(win::integration::taskmgr_replaced_by_us())
}

#[tauri::command]
async fn set_taskmgr_replacement(enable: bool) -> AppResult<bool> {
    win::integration::set_taskmgr_replacement(enable)
}

#[tauri::command]
async fn get_icons(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> AppResult<HashMap<String, String>> {
    let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
    let mut out: HashMap<String, String> = HashMap::new();
    for p in paths.into_iter().take(400) {
        if p.is_empty() {
            continue;
        }
        let cached = match inner.icons.get(&p) {
            Some(v) => v.clone(),
            None => {
                let v = win::icons::icon_data_url(&p);
                inner.icons.insert(p.clone(), v.clone());
                v
            }
        };
        if let Some(url) = cached {
            out.insert(p, url);
        }
    }
    if inner.icons.len() > 4000 {
        inner.icons.clear();
    }
    Ok(out)
}

#[tauri::command]
async fn get_services() -> AppResult<Vec<ServiceInfo>> {
    tauri::async_runtime::spawn_blocking(win::services::list_services)
        .await
        .map_err(join_err)?
}

#[tauri::command]
async fn service_action(
    name: String,
    action: String,
    start_type: Option<u32>,
) -> AppResult<String> {
    let res = tauri::async_runtime::spawn_blocking(move || {
        win::services::service_action(&name, &action, start_type)
    })
    .await
    .map_err(join_err)?;
    match &res {
        Ok(msg) => log::info!("service action ok: {}", msg),
        Err(e) => log::warn!("service action failed: {} ({})", e.message, e.code),
    }
    res
}

#[tauri::command]
async fn get_startup() -> AppResult<Vec<StartupItem>> {
    Ok(win::startup::list_startup())
}

#[tauri::command]
async fn set_startup(
    hive: String,
    location: String,
    name: String,
    is_32bit: bool,
    enabled: bool,
) -> AppResult<()> {
    win::startup::set_startup_enabled(&hive, &location, &name, is_32bit, enabled)?;
    log::info!("startup {}\\{} enabled={}", location, name, enabled);
    Ok(())
}

#[tauri::command]
async fn get_connections() -> AppResult<Vec<ConnectionInfo>> {
    tauri::async_runtime::spawn_blocking(win::connections::list_connections)
        .await
        .map_err(join_err)
}

#[tauri::command]
async fn get_users() -> AppResult<Vec<UserSession>> {
    tauri::async_runtime::spawn_blocking(win::users::list_users)
        .await
        .map_err(join_err)
}

#[tauri::command]
async fn get_apps() -> AppResult<Vec<InstalledApp>> {
    tauri::async_runtime::spawn_blocking(win::apps::list_apps)
        .await
        .map_err(join_err)
}

#[tauri::command]
async fn launch_uninstaller(hive: String, key_id: String, quiet: bool) -> AppResult<String> {
    log::info!(
        "launch_uninstaller hive={} key={} quiet={}",
        hive,
        key_id,
        quiet
    );
    let res = tauri::async_runtime::spawn_blocking(move || {
        win::apps::launch_uninstaller(&hive, &key_id, quiet)
    })
    .await
    .map_err(join_err)?;
    if let Err(e) = &res {
        log::warn!("uninstaller failed: {} ({})", e.message, e.code);
    }
    res
}

#[tauri::command]
async fn scan_app_leftovers(
    hive: String,
    key_id: String,
    name: String,
    publisher: String,
    install_location: String,
    uninstall_string: String,
) -> AppResult<Vec<Leftover>> {
    tauri::async_runtime::spawn_blocking(move || {
        win::apps::scan_app_leftovers(
            &hive,
            &key_id,
            &name,
            &publisher,
            &install_location,
            &uninstall_string,
        )
    })
    .await
    .map_err(join_err)
}

#[tauri::command]
async fn cleanup_leftovers(items: Vec<Leftover>) -> AppResult<CleanupReport> {
    let report = tauri::async_runtime::spawn_blocking(move || win::apps::cleanup_leftovers(items))
        .await
        .map_err(join_err)?;
    log::info!(
        "cleanup leftovers: removed={} failed={} freed={}",
        report.removed.len(),
        report.failed.len(),
        report.freed_bytes
    );
    Ok(report)
}

#[tauri::command]
async fn relaunch_elevated(app: tauri::AppHandle) -> AppResult<()> {
    let exe = std::env::current_exe().map_err(|e| AppError::io(e.to_string()))?;
    let exe_w = to_wide(&exe.to_string_lossy());
    let verb = to_wide("runas");
    log::info!("relaunching elevated");
    let ret = unsafe {
        ShellExecuteW(
            0,
            verb.as_ptr(),
            exe_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if ret as isize > 32 {
        quit_app(&app);
        Ok(())
    } else {
        Err(AppError::io(tr(
            "Запуск от имени администратора отменён или не удался.",
            "Elevation was cancelled or failed.",
        )))
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    install_panic_hook();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .clear_targets()
                .target(tauri_plugin_log::Target::new(
                    tauri_plugin_log::TargetKind::LogDir {
                        file_name: Some("taskpilot".to_string()),
                    },
                ))
                .target(tauri_plugin_log::Target::new(
                    tauri_plugin_log::TargetKind::Stdout,
                ))
                .level(log::LevelFilter::Info)
                .max_file_size(2_000_000)
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(AppState::new())
        .setup(|app| {
            setup_tray(app)?;
            log::info!(
                "TaskPilot {} started (elevated={})",
                env!("CARGO_PKG_VERSION"),
                win::system::is_elevated()
            );
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main"
                && let tauri::WindowEvent::CloseRequested { api, .. } = event
            {
                api.prevent_close();
                if let Some(w) = window.app_handle().get_webview_window("main") {
                    let _ = w.hide();
                }
                log::info!("main window hidden to tray");
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            kill_process,
            set_language,
            sync_taskbar_widget,
            taskbar_widget_size,
            suspend_process,
            set_priority,
            set_ecoqos,
            set_affinity,
            get_process_details,
            open_file_location,
            open_logs_folder,
            get_taskmgr_replacement,
            set_taskmgr_replacement,
            get_icons,
            get_services,
            service_action,
            get_startup,
            set_startup,
            get_connections,
            get_users,
            get_apps,
            launch_uninstaller,
            scan_app_leftovers,
            cleanup_leftovers,
            relaunch_elevated
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
