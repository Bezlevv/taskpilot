use std::collections::HashMap;
use std::ffi::c_void;

use windows_sys::Win32::System::RemoteDesktop::{
    WTSEnumerateSessionsW, WTSFreeMemory, WTSQuerySessionInformationW, WTS_SESSION_INFOW,
    WTSClientName, WTSConnectState, WTSDomainName, WTSUserName,
};

use super::processes;
use super::types::UserSession;
use super::util::read_pwstr;

fn state_key(state: u32) -> &'static str {
    match state {
        0 => "active",
        1 => "connected",
        2 => "connect_query",
        3 => "shadow",
        4 => "disconnected",
        5 => "idle",
        6 => "listen",
        7 => "reset",
        8 => "down",
        9 => "init",
        _ => "unknown",
    }
}

unsafe fn query_str(session: u32, class: i32) -> Option<String> {
    let mut buf: *mut u16 = std::ptr::null_mut();
    let mut bytes: u32 = 0;
    if WTSQuerySessionInformationW(0, session, class, &mut buf, &mut bytes) == 0 || buf.is_null() {
        return None;
    }
    let s = read_pwstr(buf);
    WTSFreeMemory(buf as *mut c_void);
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

unsafe fn query_u32(session: u32, class: i32) -> Option<u32> {
    let mut buf: *mut u16 = std::ptr::null_mut();
    let mut bytes: u32 = 0;
    if WTSQuerySessionInformationW(0, session, class, &mut buf, &mut bytes) == 0 || buf.is_null() {
        return None;
    }
    let value = if bytes >= 4 {
        Some(*(buf as *const u32))
    } else {
        None
    };
    WTSFreeMemory(buf as *mut c_void);
    value
}

pub fn list_users() -> Vec<UserSession> {
    let raws = processes::raw_list();
    let mut counts: HashMap<u32, u32> = HashMap::new();
    for r in &raws {
        *counts.entry(r.session_id).or_insert(0) += 1;
    }

    let mut out: Vec<UserSession> = Vec::new();
    unsafe {
        let mut info: *mut WTS_SESSION_INFOW = std::ptr::null_mut();
        let mut count: u32 = 0;
        if WTSEnumerateSessionsW(0, 0, 1, &mut info, &mut count) == 0 || info.is_null() {
            return out;
        }
        for i in 0..count as usize {
            let s = &*info.add(i);
            let Some(user) = query_str(s.SessionId, WTSUserName) else {
                continue;
            };
            let domain = query_str(s.SessionId, WTSDomainName).unwrap_or_default();
            let state = query_u32(s.SessionId, WTSConnectState).unwrap_or(255);
            let client_name = query_str(s.SessionId, WTSClientName);
            out.push(UserSession {
                session_id: s.SessionId,
                user,
                domain,
                state: state_key(state).to_string(),
                client_name,
                process_count: counts.get(&s.SessionId).copied().unwrap_or(0),
            });
        }
        WTSFreeMemory(info as *mut c_void);
    }
    out.sort_by_key(|u| u.session_id);
    out
}
