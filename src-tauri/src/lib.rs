#![allow(unsafe_op_in_unsafe_fn)]

mod win;

#[cfg(test)]
mod backend_tests;

use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::sync::Mutex;

use tauri::{Manager, State};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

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

#[tauri::command]
async fn get_snapshot(state: State<'_, AppState>) -> Result<Snapshot, String> {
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
async fn kill_process(pid: u32, tree: bool) -> Result<String, String> {
    let n = win::processes::kill_process(pid, tree)?;
    Ok(if n > 1 {
        win::i18n::tr(
            &format!("Завершено процессов: {}", n),
            &format!("Terminated processes: {}", n),
        )
    } else {
        win::i18n::tr("Процесс завершён.", "Process terminated.")
    })
}

#[tauri::command]
async fn set_language(lang: String) -> Result<(), String> {
    win::i18n::set_lang(&lang);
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
) -> Result<(), String> {
    let cfg = win::widget::WidgetCfg {
        enabled: config.enabled,
        align: if config.align == "left" || config.align == "right" {
            config.align
        } else {
            "center".to_string()
        },
        overlay: config.overlay,
    };
    {
        let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.widget = cfg.clone();
    }
    win::widget::apply(&app, &cfg, 0)
}

#[tauri::command]
async fn taskbar_widget_size(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    width: u32,
) -> Result<(), String> {
    let cfg = {
        let inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.widget.clone()
    };
    win::widget::apply(&app, &cfg, width)
}

#[tauri::command]
async fn suspend_process(state: State<'_, AppState>, pid: u32, suspend: bool) -> Result<(), String> {
    win::processes::set_suspended(pid, suspend)?;
    let mut inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
    inner.sampler.mark_suspended(pid, suspend);
    Ok(())
}

#[tauri::command]
async fn set_priority(pid: u32, priority: String) -> Result<(), String> {
    win::processes::set_priority(pid, &priority)
}

#[tauri::command]
async fn get_process_details(state: State<'_, AppState>, pid: u32) -> Result<ProcessDetails, String> {
    let gpu = {
        let inner = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.last_gpu.clone()
    };
    win::processes::process_details(pid, &gpu)
}

#[tauri::command]
async fn open_file_location(path: String) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err(win::i18n::tr("Путь к файлу неизвестен.", "File path is unknown."));
    }
    let clean = path.replace('"', "");
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", clean))
        .spawn()
        .map_err(|e| format!("Не удалось открыть проводник: {}", e))?;
    Ok(())
}

#[tauri::command]
async fn get_icons(state: State<'_, AppState>, paths: Vec<String>) -> Result<HashMap<String, String>, String> {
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
async fn get_services() -> Result<Vec<ServiceInfo>, String> {
    tauri::async_runtime::spawn_blocking(win::services::list_services)
        .await
        .map_err(|e| format!("Ошибка фоновой задачи: {}", e))?
}

#[tauri::command]
async fn service_action(name: String, action: String, start_type: Option<u32>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || win::services::service_action(&name, &action, start_type))
        .await
        .map_err(|e| format!("Ошибка фоновой задачи: {}", e))?
}

#[tauri::command]
async fn get_startup() -> Result<Vec<StartupItem>, String> {
    Ok(win::startup::list_startup())
}

#[tauri::command]
async fn set_startup(
    hive: String,
    location: String,
    name: String,
    is_32bit: bool,
    enabled: bool,
) -> Result<(), String> {
    win::startup::set_startup_enabled(&hive, &location, &name, is_32bit, enabled)
}

#[tauri::command]
async fn get_connections() -> Result<Vec<ConnectionInfo>, String> {
    tauri::async_runtime::spawn_blocking(win::connections::list_connections)
        .await
        .map_err(|e| format!("Ошибка фоновой задачи: {}", e))
}

#[tauri::command]
async fn get_users() -> Result<Vec<UserSession>, String> {
    tauri::async_runtime::spawn_blocking(win::users::list_users)
        .await
        .map_err(|e| format!("Ошибка фоновой задачи: {}", e))
}

#[tauri::command]
async fn get_apps() -> Result<Vec<InstalledApp>, String> {
    tauri::async_runtime::spawn_blocking(win::apps::list_apps)
        .await
        .map_err(|e| format!("Ошибка фоновой задачи: {}", e))
}

#[tauri::command]
async fn launch_uninstaller(hive: String, key_id: String, quiet: bool) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || win::apps::launch_uninstaller(&hive, &key_id, quiet))
        .await
        .map_err(|e| format!("Ошибка фоновой задачи: {}", e))?
}

#[tauri::command]
async fn scan_app_leftovers(
    hive: String,
    key_id: String,
    name: String,
    publisher: String,
    install_location: String,
    uninstall_string: String,
) -> Result<Vec<Leftover>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        win::apps::scan_app_leftovers(&hive, &key_id, &name, &publisher, &install_location, &uninstall_string)
    })
    .await
    .map_err(|e| format!("Ошибка фоновой задачи: {}", e))
}

#[tauri::command]
async fn cleanup_leftovers(items: Vec<Leftover>) -> Result<CleanupReport, String> {
    tauri::async_runtime::spawn_blocking(move || win::apps::cleanup_leftovers(items))
        .await
        .map_err(|e| format!("Ошибка фоновой задачи: {}", e))
}

#[tauri::command]
async fn relaunch_elevated(app: tauri::AppHandle) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_w = to_wide(&exe.to_string_lossy());
    let verb = to_wide("runas");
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
        app.exit(0);
        Ok(())
    } else {
        Err(win::i18n::tr(
            "Запуск от имени администратора отменён или не удался.",
            "Elevation was cancelled or failed.",
        ))
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::new())
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { .. } = event {
                    if let Some(w) = window.app_handle().get_webview_window(win::widget::WIDGET_LABEL) {
                        let _ = w.close();
                    }
                    window.app_handle().exit(0);
                }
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
            get_process_details,
            open_file_location,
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
