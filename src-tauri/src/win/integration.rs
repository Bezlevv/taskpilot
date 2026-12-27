use winreg::RegKey;
use winreg::enums::*;

use super::error::{AppError, AppResult};
use super::i18n::tr;
use super::system;

const IFEO_TASKMGR: &str =
    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe";
const CONFLICT_CODE: &str = "conflict";

fn norm_path(s: &str) -> String {
    s.trim().trim_matches('"').replace('/', "\\").to_lowercase()
}

fn stored_debugger() -> Option<String> {
    let root = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = root
        .open_subkey_with_flags(IFEO_TASKMGR, KEY_READ | KEY_WOW64_64KEY)
        .ok()?;
    key.get_value::<String, _>("Debugger").ok()
}

fn current_exe_matches(stored: &str) -> bool {
    std::env::current_exe()
        .map(|exe| norm_path(stored) == norm_path(&exe.to_string_lossy()))
        .unwrap_or(false)
}

/// True when taskmgr.exe is redirected to this TaskPilot executable.
pub fn taskmgr_replaced_by_us() -> bool {
    stored_debugger()
        .map(|s| current_exe_matches(&s))
        .unwrap_or(false)
}

fn admin_required() -> AppError {
    AppError::access_denied(tr(
        "Для замены диспетчера задач нужны права администратора. Перезапустите TaskPilot от имени администратора (Настройки → «Перезапустить от имени администратора»).",
        "Administrator rights are required to replace Task Manager. Restart TaskPilot as administrator (Settings → \"Restart as administrator\").",
    ))
}

fn map_write_err(e: std::io::Error) -> AppError {
    let code = e.raw_os_error().unwrap_or(0);
    if code == 5 || e.kind() == std::io::ErrorKind::PermissionDenied {
        admin_required()
    } else {
        AppError::io(tr(
            &format!("Ошибка реестра: {}", e),
            &format!("Registry error: {}", e),
        ))
    }
}

pub fn set_taskmgr_replacement(enable: bool) -> AppResult<bool> {
    let root = RegKey::predef(HKEY_LOCAL_MACHINE);
    if enable {
        if !system::is_elevated() {
            return Err(admin_required());
        }
        let exe = std::env::current_exe().map_err(|e| AppError::io(e.to_string()))?;
        let path = exe.to_string_lossy().to_string();
        let value = if path.contains(' ') {
            format!("\"{}\"", path)
        } else {
            path
        };
        let (key, _) = root
            .create_subkey_with_flags(
                IFEO_TASKMGR,
                KEY_SET_VALUE | KEY_QUERY_VALUE | KEY_WOW64_64KEY,
            )
            .map_err(map_write_err)?;
        key.set_value("Debugger", &value).map_err(map_write_err)?;
        log::info!("taskmgr replacement enabled -> {}", value);
        Ok(true)
    } else {
        if !system::is_elevated() {
            if taskmgr_replaced_by_us() {
                return Err(admin_required());
            }
            return Ok(false);
        }
        let Ok(key) = root.open_subkey_with_flags(
            IFEO_TASKMGR,
            KEY_SET_VALUE | KEY_QUERY_VALUE | KEY_WOW64_64KEY,
        ) else {
            return Ok(false);
        };
        if let Some(stored) = stored_debugger() {
            if current_exe_matches(&stored) {
                key.delete_value("Debugger").map_err(map_write_err)?;
                log::info!("taskmgr replacement disabled");
                return Ok(false);
            }
            return Err(AppError::new(
                CONFLICT_CODE,
                tr(
                    "Замена диспетчера задач уже настроена другой программой — TaskPilot не изменяет её.",
                    "Task Manager replacement is already configured by another program — TaskPilot leaves it untouched.",
                ),
            ));
        }
        Ok(false)
    }
}
