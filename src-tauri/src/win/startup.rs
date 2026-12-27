use std::fs;
use std::path::PathBuf;

use winreg::enums::*;
use winreg::{RegKey, RegValue};

use super::error::{AppError, AppResult};
use super::i18n::{t, tr};
use super::types::StartupItem;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_FOLDER_REL: &str = r"Microsoft\Windows\Start Menu\Programs\Startup";

fn approval_path(location: &str, is_32bit: bool) -> String {
    let sub = match location {
        "Run" => {
            if is_32bit {
                "Run32"
            } else {
                "Run"
            }
        }
        "StartupFolder" => "StartupFolder",
        _ => "Run",
    };
    format!(
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\{}",
        sub
    )
}

fn hive_root(hive: &str) -> Option<RegKey> {
    match hive {
        "HKCU" => Some(RegKey::predef(HKEY_CURRENT_USER)),
        "HKLM" => Some(RegKey::predef(HKEY_LOCAL_MACHINE)),
        _ => None,
    }
}

fn approval_enabled(hive: &str, location: &str, is_32bit: bool, name: &str) -> bool {
    let Some(root) = hive_root(hive) else {
        return true;
    };
    let path = approval_path(location, is_32bit);
    let Ok(key) = root.open_subkey_with_flags(&path, KEY_READ | KEY_WOW64_64KEY) else {
        return true;
    };
    match key.get_raw_value(name) {
        Ok(v) => {
            if v.bytes.is_empty() {
                true
            } else {
                (v.bytes[0] & 1) == 0
            }
        }
        Err(_) => true,
    }
}

fn decode_sz(bytes: &[u8]) -> String {
    let mut units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    while units.last() == Some(&0) {
        units.pop();
    }
    String::from_utf16_lossy(&units)
}

fn read_run_entries(hive: &str, is_32bit: bool, label: &str, out: &mut Vec<StartupItem>) {
    let Some(root) = hive_root(hive) else {
        return;
    };
    let view = if is_32bit {
        KEY_WOW64_32KEY
    } else {
        KEY_WOW64_64KEY
    };
    let Ok(key) = root.open_subkey_with_flags(RUN_KEY, KEY_READ | view) else {
        return;
    };
    let values = key.enum_values();
    for item in values.flatten() {
        let (name, value) = item;
        if name.is_empty() {
            continue;
        }
        // REG_SZ = 1, REG_EXPAND_SZ = 2
        if value.vtype != REG_SZ && value.vtype != REG_EXPAND_SZ {
            continue;
        }
        let command = decode_sz(&value.bytes);
        if command.is_empty() {
            continue;
        }
        out.push(StartupItem {
            hive: hive.to_string(),
            location: "Run".to_string(),
            enabled: approval_enabled(hive, "Run", is_32bit, &name),
            name,
            command,
            source_label: label.to_string(),
            is_32bit,
        });
    }
}

fn read_folder_entries(dir: &PathBuf, hive: &str, label: &str, out: &mut Vec<StartupItem>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if file_name.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        out.push(StartupItem {
            hive: hive.to_string(),
            location: "StartupFolder".to_string(),
            enabled: approval_enabled(hive, "StartupFolder", false, file_name),
            name: file_name.to_string(),
            command: path.to_string_lossy().to_string(),
            source_label: label.to_string(),
            is_32bit: false,
        });
    }
}

pub fn list_startup() -> Vec<StartupItem> {
    let mut items: Vec<StartupItem> = Vec::new();
    read_run_entries(
        "HKCU",
        false,
        t("Реестр · HKCU", "Registry · HKCU"),
        &mut items,
    );
    read_run_entries(
        "HKCU",
        true,
        t("Реестр · HKCU (32 бит)", "Registry · HKCU (32-bit)"),
        &mut items,
    );
    read_run_entries(
        "HKLM",
        false,
        t("Реестр · HKLM", "Registry · HKLM"),
        &mut items,
    );
    read_run_entries(
        "HKLM",
        true,
        t("Реестр · HKLM (32 бит)", "Registry · HKLM (32-bit)"),
        &mut items,
    );

    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = PathBuf::from(appdata).join(STARTUP_FOLDER_REL);
        read_folder_entries(
            &dir,
            "HKCU",
            t("Папка автозагрузки", "Startup folder"),
            &mut items,
        );
    }
    if let Ok(program_data) = std::env::var("ProgramData") {
        let dir = PathBuf::from(program_data).join(STARTUP_FOLDER_REL);
        read_folder_entries(
            &dir,
            "HKLM",
            t("Общая папка автозагрузки", "Common startup folder"),
            &mut items,
        );
    }
    items.sort_by_key(|a| a.name.to_lowercase());
    items
}

fn write_approval(
    hive: &str,
    location: &str,
    is_32bit: bool,
    name: &str,
    enabled: bool,
) -> AppResult<()> {
    let root = hive_root(hive).ok_or_else(|| {
        AppError::invalid(tr("Неизвестный раздел реестра.", "Unknown registry hive."))
    })?;
    if location != "Run" && location != "StartupFolder" {
        return Err(AppError::invalid(tr(
            "Неизвестное расположение автозагрузки.",
            "Unknown startup location.",
        )));
    }
    if name.is_empty() || name.contains('\\') || name.contains('\0') {
        return Err(AppError::invalid(tr(
            "Недопустимое имя записи автозагрузки.",
            "Invalid startup entry name.",
        )));
    }
    let path = approval_path(location, is_32bit);
    let (key, _disposition) = root
        .create_subkey_with_flags(&path, KEY_SET_VALUE | KEY_QUERY_VALUE | KEY_WOW64_64KEY)
        .map_err(|e| map_io_err(&e))?;
    let bytes = if enabled {
        vec![0x02u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    } else {
        vec![0x03u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    };
    key.set_raw_value(
        name,
        &RegValue {
            bytes,
            vtype: REG_BINARY,
        },
    )
    .map_err(|e| map_io_err(&e))?;
    Ok(())
}

fn map_io_err(e: &std::io::Error) -> AppError {
    let code = e.raw_os_error().unwrap_or(0);
    if code == 5 || e.kind() == std::io::ErrorKind::PermissionDenied {
        AppError::access_denied(tr(
            "Отказано в доступе к реестру. Для записей HKLM запустите TaskPilot от имени администратора.",
            "Registry access denied. Run TaskPilot as administrator to modify HKLM entries.",
        ))
    } else {
        AppError::io(tr(
            &format!("Ошибка реестра: {}", e),
            &format!("Registry error: {}", e),
        ))
    }
}

pub fn set_startup_enabled(
    hive: &str,
    location: &str,
    name: &str,
    is_32bit: bool,
    enabled: bool,
) -> AppResult<()> {
    write_approval(hive, location, is_32bit, name, enabled)
}
