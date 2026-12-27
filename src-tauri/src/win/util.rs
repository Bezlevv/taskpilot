use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub unsafe fn read_pwstr(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
        if len > 32768 {
            break;
        }
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
}

pub unsafe fn read_unicode_string(us: &ntapi::winapi::shared::ntdef::UNICODE_STRING) -> String {
    if us.Buffer.is_null() || us.Length == 0 {
        return String::new();
    }
    let len = (us.Length / 2) as usize;
    String::from_utf16_lossy(std::slice::from_raw_parts(us.Buffer, len))
}

pub fn filetime_to_unix_ms(ft: i64) -> u64 {
    if ft <= 0 {
        return 0;
    }
    let ms = (ft / 10_000) as u64;
    ms.saturating_sub(11_644_473_600_000)
}

pub fn now_unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn access_denied_hint() -> String {
    super::i18n::tr(
        "Отказано в доступе. Возможно, требуются права администратора — перезапустите TaskPilot от имени администратора.",
        "Access denied. Administrator rights may be required — restart TaskPilot as administrator.",
    )
}
