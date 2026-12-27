use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::sync::OnceLock;
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TOKEN_USER, TokenElevation, TokenUser,
};
use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows_sys::Win32::System::SystemInformation::{
    ComputerNameDnsHostname, GetComputerNameExW, GetLogicalProcessorInformationEx, GetSystemInfo,
    GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX, RelationProcessorCore, SYSTEM_INFO,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use winreg::RegKey;
use winreg::enums::*;

use super::types::{MemoryStats, SystemInfo};

const CURRENT_VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

fn reg_string(path: &str, name: &str) -> Option<String> {
    let root = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = root.open_subkey(path).ok()?;
    key.get_value::<String, _>(name).ok()
}

fn physical_cores() -> u32 {
    unsafe {
        let mut len: u32 = 0;
        GetLogicalProcessorInformationEx(RelationProcessorCore, std::ptr::null_mut(), &mut len);
        if len == 0 {
            return 0;
        }
        let mut buf: Vec<u8> = vec![0; len as usize];
        if GetLogicalProcessorInformationEx(
            RelationProcessorCore,
            buf.as_mut_ptr() as *mut _,
            &mut len,
        ) == 0
        {
            return 0;
        }
        let mut offset = 0usize;
        let mut count = 0u32;
        while offset + 8 <= len as usize {
            let size = u32::from_ne_bytes([
                buf[offset + 4],
                buf[offset + 5],
                buf[offset + 6],
                buf[offset + 7],
            ]) as usize;
            if size < 8 {
                break;
            }
            count += 1;
            offset += size;
        }
        count
    }
}

fn hostname() -> String {
    unsafe {
        let mut buf = [0u16; 256];
        let mut size = buf.len() as u32;
        if GetComputerNameExW(ComputerNameDnsHostname, buf.as_mut_ptr(), &mut size) != 0 {
            return String::from_utf16_lossy(&buf[..size as usize]);
        }
    }
    String::new()
}

fn build_system_info() -> SystemInfo {
    let mut si = SystemInfo {
        hostname: hostname(),
        ..Default::default()
    };

    let mut product =
        reg_string(CURRENT_VERSION, "ProductName").unwrap_or_else(|| "Windows".into());
    let display_version = reg_string(CURRENT_VERSION, "DisplayVersion").unwrap_or_default();
    let build = reg_string(CURRENT_VERSION, "CurrentBuildNumber").unwrap_or_default();
    let ubr = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(CURRENT_VERSION)
        .ok()
        .and_then(|k| k.get_value::<u32, _>("UBR").ok())
        .unwrap_or(0);
    let build_num: u32 = build.parse().unwrap_or(0);
    if build_num >= 22000 && product.contains("Windows 10") {
        product = product.replace("Windows 10", "Windows 11");
    }
    si.os_name = product;
    si.os_version = display_version;
    si.os_build = if ubr > 0 {
        format!("{}.{}", build, ubr)
    } else {
        build
    };

    si.cpu_name = reg_string(
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    )
    .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
    .unwrap_or_else(|| super::i18n::tr("Неизвестный процессор", "Unknown processor"));

    let mut mem: MEMORYSTATUSEX = unsafe { zeroed() };
    unsafe {
        mem.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut mem) != 0 {
            si.total_memory = mem.ullTotalPhys;
        }
        let mut sys: SYSTEM_INFO = zeroed();
        GetSystemInfo(&mut sys);
        si.logical_cores = sys.dwNumberOfProcessors;
        si.page_size = sys.dwPageSize as u64;
    }
    si.physical_cores = physical_cores();
    if si.physical_cores == 0 {
        si.physical_cores = si.logical_cores;
    }
    si
}

pub fn system_info() -> SystemInfo {
    static CACHE: OnceLock<SystemInfo> = OnceLock::new();
    CACHE.get_or_init(build_system_info).clone()
}

pub fn is_elevated() -> bool {
    unsafe {
        let mut token: isize = 0;
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elev: TOKEN_ELEVATION = zeroed();
        let mut ret = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elev as *mut _ as *mut c_void,
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret,
        );
        CloseHandle(token);
        ok != 0 && elev.TokenIsElevated != 0
    }
}

pub fn uptime_secs() -> u64 {
    unsafe { GetTickCount64() / 1000 }
}

pub fn memory_stats() -> MemoryStats {
    let mut ms = MemoryStats::default();
    unsafe {
        let mut m: MEMORYSTATUSEX = zeroed();
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut m) != 0 {
            ms.total = m.ullTotalPhys;
            ms.available = m.ullAvailPhys;
            ms.used = m.ullTotalPhys.saturating_sub(m.ullAvailPhys);
            ms.used_pct = if ms.total > 0 {
                (ms.used as f64 / ms.total as f64 * 100.0) as f32
            } else {
                0.0
            };
        }
        let mut pi: PERFORMANCE_INFORMATION = zeroed();
        if GetPerformanceInfo(&mut pi, size_of::<PERFORMANCE_INFORMATION>() as u32) != 0 {
            let ps = pi.PageSize as u64;
            ms.commit_used = pi.CommitTotal as u64 * ps;
            ms.commit_total = pi.CommitLimit as u64 * ps;
            ms.cache = pi.SystemCache as u64 * ps;
            ms.kernel_paged = pi.KernelPaged as u64 * ps;
            ms.kernel_nonpaged = pi.KernelNonpaged as u64 * ps;
            ms.process_count = pi.ProcessCount as u32;
            ms.thread_count = pi.ThreadCount as u32;
            ms.handle_count = pi.HandleCount as u32;
        }
    }
    ms
}

#[allow(dead_code)]
pub fn token_user_info(token: isize) -> Option<(String, String)> {
    unsafe {
        let mut ret = 0u32;
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut ret);
        if ret == 0 {
            return None;
        }
        let mut buf: Vec<u8> = vec![0; ret as usize];
        if GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr() as *mut c_void,
            ret,
            &mut ret,
        ) == 0
        {
            return None;
        }
        let tu = &*(buf.as_ptr() as *const TOKEN_USER);
        lookup_sid(tu.User.Sid)
    }
}

pub unsafe fn lookup_sid(sid: *mut c_void) -> Option<(String, String)> {
    use windows_sys::Win32::Security::LookupAccountSidW;
    let mut name = [0u16; 256];
    let mut domain = [0u16; 256];
    let mut name_len = name.len() as u32;
    let mut domain_len = domain.len() as u32;
    let mut sid_type = 0i32;
    if LookupAccountSidW(
        std::ptr::null(),
        sid,
        name.as_mut_ptr(),
        &mut name_len,
        domain.as_mut_ptr(),
        &mut domain_len,
        &mut sid_type,
    ) == 0
    {
        return None;
    }
    let user = String::from_utf16_lossy(&name[..name_len as usize]);
    let dom = String::from_utf16_lossy(&domain[..domain_len as usize]);
    Some((dom, user))
}
