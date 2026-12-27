use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::time::Instant;

use ntapi::ntexapi::{
    NtQuerySystemInformation, SYSTEM_PROCESS_INFORMATION, SystemProcessInformation,
};
use ntapi::ntpsapi::{
    NtQueryInformationProcess, NtResumeProcess, NtSuspendProcess, PROCESSINFOCLASS,
};
use ntapi::winapi::ctypes::c_void as NtVoid;
use ntapi::winapi::shared::ntdef::UNICODE_STRING;
use ntapi::winapi::um::winnt::HANDLE as NtHandle;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::Threading::{
    ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, GetPriorityClass,
    GetProcessAffinityMask, GetProcessInformation, HIGH_PRIORITY_CLASS, IDLE_PRIORITY_CLASS,
    IsWow64Process, IsWow64Process2, NORMAL_PRIORITY_CLASS, OpenProcess, OpenProcessToken,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    PROCESS_POWER_THROTTLING_STATE, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SET_INFORMATION, PROCESS_SUSPEND_RESUME, PROCESS_TERMINATE, ProcessPowerThrottling,
    QueryFullProcessImageNameW, REALTIME_PRIORITY_CLASS, SetPriorityClass, SetProcessAffinityMask,
    SetProcessInformation, TerminateProcess,
};

use super::error::{AppError, AppResult};
use super::i18n::{t, tr};
use super::system;
use super::types::{ProcessDetails, ProcessInfo};
use super::util::{filetime_to_unix_ms, read_unicode_string};

const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC0000004u32 as i32;
const STATUS_BUFFER_TOO_SMALL: i32 = 0xC0000023u32 as i32;
const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_INVALID_PARAMETER: u32 = 87;
const PROCESS_CMD_LINE_CLASS: PROCESSINFOCLASS = 60;

pub struct RawProc {
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
    pub create_time: i64,
    pub user_time: i64,
    pub kernel_time: i64,
    pub base_priority: i32,
    pub threads: u32,
    pub handles: u32,
    pub session_id: u32,
    pub ws_private: u64,
    pub working_set: u64,
    pub peak_working_set: u64,
    pub private_bytes: u64,
    pub virtual_size: u64,
    pub peak_virtual_size: u64,
    pub page_faults: u32,
    pub read_bytes: u64,
    pub write_bytes: u64,
    pub other_bytes: u64,
}

pub fn raw_list() -> Vec<RawProc> {
    unsafe {
        let mut size: u32 = 1 << 20;
        let mut buf: Vec<u8> = Vec::new();
        let mut ok = false;
        for _ in 0..8 {
            buf = vec![0u8; size as usize];
            let mut ret: u32 = 0;
            let status = NtQuerySystemInformation(
                SystemProcessInformation,
                buf.as_mut_ptr() as *mut NtVoid,
                size,
                &mut ret,
            );
            if status == STATUS_INFO_LENGTH_MISMATCH || status == STATUS_BUFFER_TOO_SMALL {
                size = ret.max(size.saturating_mul(2));
                continue;
            }
            if status < 0 {
                return Vec::new();
            }
            ok = true;
            break;
        }
        if !ok {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(256);
        let mut offset = 0usize;
        let total = buf.len();
        for _ in 0..200_000 {
            if offset + size_of::<SYSTEM_PROCESS_INFORMATION>() > total {
                break;
            }
            let pi = &*(buf.as_ptr().add(offset) as *const SYSTEM_PROCESS_INFORMATION);
            let pid = pi.UniqueProcessId as usize as u32;
            let parent_pid = pi.InheritedFromUniqueProcessId as usize as u32;
            let mut name = read_unicode_string(&pi.ImageName);
            if name.is_empty() {
                name = match pid {
                    0 => t("Простой системы", "System Idle Process").to_string(),
                    4 => t("Система", "System").to_string(),
                    _ => format!("PID {}", pid),
                };
            }
            out.push(RawProc {
                pid,
                parent_pid,
                name,
                create_time: *pi.CreateTime.QuadPart(),
                user_time: *pi.UserTime.QuadPart(),
                kernel_time: *pi.KernelTime.QuadPart(),
                base_priority: pi.BasePriority,
                threads: pi.NumberOfThreads,
                handles: pi.HandleCount,
                session_id: pi.SessionId,
                ws_private: if *pi.WorkingSetPrivateSize.QuadPart() > 0 {
                    *pi.WorkingSetPrivateSize.QuadPart() as u64
                } else {
                    0
                },
                working_set: pi.WorkingSetSize as u64,
                peak_working_set: pi.PeakWorkingSetSize as u64,
                private_bytes: pi.PrivatePageCount as u64,
                virtual_size: pi.VirtualSize as u64,
                peak_virtual_size: pi.PeakVirtualSize as u64,
                page_faults: pi.PageFaultCount,
                read_bytes: (*pi.ReadTransferCount.QuadPart()).max(0) as u64,
                write_bytes: (*pi.WriteTransferCount.QuadPart()).max(0) as u64,
                other_bytes: (*pi.OtherTransferCount.QuadPart()).max(0) as u64,
            });
            if pi.NextEntryOffset == 0 {
                break;
            }
            offset += pi.NextEntryOffset as usize;
        }
        out
    }
}

pub fn process_names() -> HashMap<u32, String> {
    raw_list().into_iter().map(|p| (p.pid, p.name)).collect()
}

fn base_priority_key(bp: i32) -> &'static str {
    match bp {
        ..=4 => "idle",
        5..=7 => "below_normal",
        8..=9 => "normal",
        10..=12 => "above_normal",
        13..=23 => "high",
        _ => "realtime",
    }
}

fn class_priority_key(class: u32) -> &'static str {
    if class == IDLE_PRIORITY_CLASS {
        "idle"
    } else if class == BELOW_NORMAL_PRIORITY_CLASS {
        "below_normal"
    } else if class == NORMAL_PRIORITY_CLASS {
        "normal"
    } else if class == ABOVE_NORMAL_PRIORITY_CLASS {
        "above_normal"
    } else if class == HIGH_PRIORITY_CLASS {
        "high"
    } else if class == REALTIME_PRIORITY_CLASS {
        "realtime"
    } else {
        "normal"
    }
}

#[derive(Default, Clone)]
struct Identity {
    path: Option<String>,
    user: Option<String>,
    elevated: Option<bool>,
}

unsafe fn resolve_identity(pid: u32) -> Identity {
    let mut id = Identity::default();
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if h == 0 {
        return id;
    }
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) != 0 {
        id.path = Some(String::from_utf16_lossy(&buf[..len as usize]));
    }
    let mut token: isize = 0;
    if OpenProcessToken(h, TOKEN_QUERY, &mut token) != 0 {
        id.user = system::token_user_info(token).map(|(d, u)| {
            if d.is_empty() {
                u
            } else {
                format!("{}\\{}", d, u)
            }
        });
        let mut elev: TOKEN_ELEVATION = zeroed();
        let mut ret = 0u32;
        if GetTokenInformation(
            token,
            TokenElevation,
            &mut elev as *mut _ as *mut c_void,
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret,
        ) != 0
        {
            id.elevated = Some(elev.TokenIsElevated != 0);
        }
        CloseHandle(token);
    }
    CloseHandle(h);
    id
}

pub struct ProcessSampler {
    prev: HashMap<u32, (i64, i64, i64)>,
    prev_at: Option<Instant>,
    identities: HashMap<(u32, i64), Identity>,
    suspended: HashSet<(u32, i64)>,
    cores: u32,
}

impl ProcessSampler {
    pub fn new(cores: u32) -> Self {
        Self {
            prev: HashMap::new(),
            prev_at: None,
            identities: HashMap::new(),
            suspended: HashSet::new(),
            cores: cores.max(1),
        }
    }

    pub fn mark_suspended(&mut self, pid: u32, suspended: bool) {
        let raws = raw_list();
        if let Some(r) = raws.iter().find(|r| r.pid == pid) {
            let key = (pid, r.create_time);
            if suspended {
                self.suspended.insert(key);
            } else {
                self.suspended.remove(&key);
            }
        }
    }

    pub fn sample(&mut self, gpu_by_pid: &HashMap<u32, f32>) -> Vec<ProcessInfo> {
        let raws = raw_list();
        let now = Instant::now();
        let dt_ms = self
            .prev_at
            .map(|t| now.duration_since(t).as_secs_f64() * 1000.0)
            .unwrap_or(0.0);
        let cores = self.cores.max(1) as f64;

        let mut new_prev: HashMap<u32, (i64, i64, i64)> = HashMap::with_capacity(raws.len());
        let mut out: Vec<ProcessInfo> = Vec::with_capacity(raws.len());

        for r in &raws {
            let cpu_total = r.user_time + r.kernel_time;
            let io_total = (r.read_bytes.saturating_add(r.write_bytes)).min(i64::MAX as u64) as i64;
            let mut cpu_pct = 0.0f32;
            let mut disk_bps = 0.0f64;
            if let Some(&(ct, prev_cpu, prev_io)) = self.prev.get(&r.pid)
                && ct == r.create_time
                && dt_ms > 0.0
            {
                let delta = (cpu_total - prev_cpu).max(0) as f64;
                // 1 ms = 10_000 * 100ns units
                let pct = delta / (dt_ms * 10_000.0 * cores) * 100.0;
                cpu_pct = pct.clamp(0.0, 100.0) as f32;
                let io_delta = (io_total - prev_io).max(0) as f64;
                disk_bps = io_delta / (dt_ms / 1000.0);
            }
            // Idle process kernel time accumulates idle time; report it as 0% like Task Manager does.
            if r.pid == 0 {
                cpu_pct = 0.0;
                disk_bps = 0.0;
            }
            new_prev.insert(r.pid, (r.create_time, cpu_total, io_total));

            let key = (r.pid, r.create_time);
            let ident = self
                .identities
                .entry(key)
                .or_insert_with(|| unsafe { resolve_identity(r.pid) })
                .clone();

            let memory = if r.ws_private > 0 {
                r.ws_private
            } else {
                r.working_set
            };

            out.push(ProcessInfo {
                pid: r.pid,
                parent_pid: r.parent_pid,
                name: r.name.clone(),
                path: ident.path,
                cpu_pct,
                memory,
                working_set: r.working_set,
                private_bytes: r.private_bytes,
                disk_bps,
                user: ident.user,
                threads: r.threads,
                handles: r.handles,
                priority: base_priority_key(r.base_priority).to_string(),
                gpu_pct: *gpu_by_pid.get(&r.pid).unwrap_or(&0.0),
                suspended: self.suspended.contains(&key),
                elevated: ident.elevated,
                session_id: r.session_id,
                start_time_ms: filetime_to_unix_ms(r.create_time),
                cpu_time_ms: (cpu_total.max(0) / 10_000) as u64,
            });
        }

        self.prev = new_prev;
        self.prev_at = Some(now);
        // Drop stale cache entries (processes that no longer exist).
        let alive: HashSet<(u32, i64)> = self
            .prev
            .iter()
            .map(|(&pid, &(ct, _, _))| (pid, ct))
            .collect();
        self.identities.retain(|k, _| alive.contains(k));
        self.suspended.retain(|k| alive.contains(k));

        out
    }
}

fn open_error(pid: u32, action_ru: &str, action_en: &str) -> AppError {
    let err = unsafe { GetLastError() };
    if err == ERROR_ACCESS_DENIED {
        AppError::denied()
    } else if err == ERROR_INVALID_PARAMETER {
        AppError::not_found(tr(
            &format!("Не удалось {}: процесс уже завершён.", action_ru),
            &format!("Failed to {}: the process has already exited.", action_en),
        ))
    } else {
        AppError::io(tr(
            &format!(
                "Не удалось {} (PID {}). Код ошибки Windows: {}",
                action_ru, pid, err
            ),
            &format!(
                "Failed to {} (PID {}). Windows error code: {}",
                action_en, pid, err
            ),
        ))
    }
}

fn terminate_single(pid: u32) -> AppResult<()> {
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if h == 0 {
            return Err(open_error(pid, "завершить процесс", "terminate process"));
        }
        let ok = TerminateProcess(h, 1);
        let err = GetLastError();
        CloseHandle(h);
        if ok == 0 {
            if err == ERROR_ACCESS_DENIED {
                return Err(AppError::denied());
            }
            return Err(AppError::io(tr(
                &format!(
                    "Не удалось завершить процесс (PID {}). Код ошибки Windows: {}",
                    pid, err
                ),
                &format!(
                    "Failed to terminate process (PID {}). Windows error code: {}",
                    pid, err
                ),
            )));
        }
        Ok(())
    }
}

pub fn kill_process(pid: u32, tree: bool) -> AppResult<u32> {
    if pid == 0 || pid == 4 {
        return Err(AppError::invalid(tr(
            "Системный процесс (PID 0 или 4) защищён Windows и не может быть завершён.",
            "System process (PID 0 or 4) is protected by Windows and cannot be terminated.",
        )));
    }
    let mut targets: Vec<u32> = Vec::new();
    if tree {
        let raws = raw_list();
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        for r in &raws {
            if r.pid != 0 && r.pid != 4 {
                children.entry(r.parent_pid).or_default().push(r.pid);
            }
        }
        // Post-order: children first, root last.
        fn walk(
            p: u32,
            children: &HashMap<u32, Vec<u32>>,
            visited: &mut HashSet<u32>,
            out: &mut Vec<u32>,
        ) {
            if !visited.insert(p) {
                return;
            }
            if let Some(kids) = children.get(&p) {
                for &k in kids {
                    if k != p {
                        walk(k, children, visited, out);
                    }
                }
            }
            out.push(p);
        }
        let mut visited = HashSet::new();
        walk(pid, &children, &mut visited, &mut targets);
    } else {
        targets.push(pid);
    }

    let mut killed = 0u32;
    let mut first_err: Option<AppError> = None;
    for &t in &targets {
        match terminate_single(t) {
            Ok(()) => killed += 1,
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
    }
    if killed == 0 {
        Err(first_err.unwrap_or_else(|| {
            AppError::io(tr(
                "Не удалось завершить процесс.",
                "Failed to terminate the process.",
            ))
        }))
    } else {
        Ok(killed)
    }
}

pub fn set_suspended(pid: u32, suspend: bool) -> AppResult<()> {
    if pid == 0 || pid == 4 {
        return Err(AppError::invalid(tr(
            "Системный процесс нельзя приостановить или возобновить.",
            "A system process cannot be suspended or resumed.",
        )));
    }
    unsafe {
        let h = OpenProcess(PROCESS_SUSPEND_RESUME, 0, pid);
        if h == 0 {
            return Err(open_error(
                pid,
                if suspend {
                    "приостановить процесс"
                } else {
                    "возобновить процесс"
                },
                if suspend {
                    "suspend process"
                } else {
                    "resume process"
                },
            ));
        }
        let status = if suspend {
            NtSuspendProcess(h as NtHandle)
        } else {
            NtResumeProcess(h as NtHandle)
        };
        CloseHandle(h);
        if status < 0 {
            return Err(AppError::io(tr(
                &format!(
                    "Не удалось изменить состояние процесса (код 0x{:08X}).",
                    status as u32
                ),
                &format!(
                    "Failed to change the process state (code 0x{:08X}).",
                    status as u32
                ),
            )));
        }
    }
    Ok(())
}

pub fn set_priority(pid: u32, key: &str) -> AppResult<()> {
    let class = match key {
        "idle" => IDLE_PRIORITY_CLASS,
        "below_normal" => BELOW_NORMAL_PRIORITY_CLASS,
        "normal" => NORMAL_PRIORITY_CLASS,
        "above_normal" => ABOVE_NORMAL_PRIORITY_CLASS,
        "high" => HIGH_PRIORITY_CLASS,
        "realtime" => REALTIME_PRIORITY_CLASS,
        _ => {
            return Err(AppError::invalid(tr(
                "Неизвестный уровень приоритета.",
                "Unknown priority level.",
            )));
        }
    };
    if pid == 0 || pid == 4 {
        return Err(AppError::invalid(tr(
            "Нельзя изменить приоритет системного процесса.",
            "Cannot change the priority of a system process.",
        )));
    }
    unsafe {
        let h = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
        if h == 0 {
            return Err(open_error(pid, "изменить приоритет", "change priority"));
        }
        let ok = SetPriorityClass(h, class);
        let err = GetLastError();
        CloseHandle(h);
        if ok == 0 {
            if err == ERROR_ACCESS_DENIED {
                return Err(AppError::denied());
            }
            return Err(AppError::io(tr(
                &format!("Не удалось изменить приоритет. Код ошибки Windows: {}", err),
                &format!("Failed to change the priority. Windows error code: {}", err),
            )));
        }
    }
    Ok(())
}

unsafe fn query_cmdline(h: isize) -> Option<String> {
    let mut size: u32 = 1024;
    for _ in 0..8 {
        let mut buf: Vec<u8> = vec![0; size as usize];
        let mut ret: u32 = 0;
        let status = NtQueryInformationProcess(
            h as NtHandle,
            PROCESS_CMD_LINE_CLASS,
            buf.as_mut_ptr() as *mut NtVoid,
            size,
            &mut ret,
        );
        if status == STATUS_INFO_LENGTH_MISMATCH || status == STATUS_BUFFER_TOO_SMALL {
            let next = if ret > size { ret + 16 } else { size * 2 };
            size = next.min(128 * 1024);
            continue;
        }
        if status < 0 {
            return None;
        }
        if buf.len() < size_of::<UNICODE_STRING>() {
            return None;
        }
        let us = &*(buf.as_ptr() as *const UNICODE_STRING);
        let s = read_unicode_string(us);
        let max_chars = (buf.len().saturating_sub(size_of::<UNICODE_STRING>())) / 2;
        if s.len() > max_chars + 4096 {
            return None;
        }
        return if s.is_empty() { None } else { Some(s) };
    }
    None
}

unsafe fn process_arch(h: isize) -> String {
    let mut process_machine: u16 = 0;
    let mut native_machine: u16 = 0;
    if IsWow64Process2(h, &mut process_machine, &mut native_machine) != 0 {
        let machine = if process_machine == 0 {
            native_machine
        } else {
            process_machine
        };
        return match machine {
            0x8664 => "x64".to_string(),
            0x014C => "x86".to_string(),
            0xAA64 => "ARM64".to_string(),
            0x0200 => "IA64".to_string(),
            _ => tr("неизвестно", "unknown"),
        };
    }
    let mut wow: i32 = 0;
    if IsWow64Process(h, &mut wow) != 0 {
        if wow != 0 {
            "x86".to_string()
        } else {
            "x64".to_string()
        }
    } else {
        tr("неизвестно", "unknown")
    }
}

unsafe fn open_for_control(pid: u32) -> isize {
    let mut h = OpenProcess(
        PROCESS_SET_INFORMATION | PROCESS_QUERY_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
        0,
        pid,
    );
    if h == 0 {
        h = OpenProcess(
            PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        );
    }
    h
}

unsafe fn query_ecoqos(h: isize) -> Option<bool> {
    let mut state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: 0,
        StateMask: 0,
    };
    if GetProcessInformation(
        h,
        ProcessPowerThrottling,
        &mut state as *mut _ as *mut c_void,
        size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
    ) == 0
    {
        return None;
    }
    Some((state.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED) != 0)
}

unsafe fn query_affinity(h: isize) -> Option<Vec<u32>> {
    let mut process_mask: usize = 0;
    let mut system_mask: usize = 0;
    if GetProcessAffinityMask(h, &mut process_mask, &mut system_mask) == 0 || process_mask == 0 {
        return None;
    }
    let mut cores = Vec::new();
    for i in 0..64u32 {
        if (process_mask >> i) & 1 == 1 {
            cores.push(i);
        }
    }
    Some(cores)
}

pub fn set_ecoqos(pid: u32, enabled: bool) -> AppResult<()> {
    if pid == 0 || pid == 4 {
        return Err(AppError::invalid(tr(
            "Системный процесс нельзя перевести в режим EcoQoS.",
            "A system process cannot be switched to EcoQoS mode.",
        )));
    }
    unsafe {
        let h = open_for_control(pid);
        if h == 0 {
            return Err(open_error(
                pid,
                "изменить режим EcoQoS",
                "change EcoQoS mode",
            ));
        }
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: if enabled {
                PROCESS_POWER_THROTTLING_EXECUTION_SPEED
            } else {
                0
            },
        };
        let ok = SetProcessInformation(
            h,
            ProcessPowerThrottling,
            &state as *const _ as *const c_void,
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
        let err = GetLastError();
        CloseHandle(h);
        if ok == 0 {
            if err == ERROR_ACCESS_DENIED {
                return Err(AppError::denied());
            }
            return Err(AppError::io(tr(
                &format!("Не удалось изменить режим EcoQoS (код Windows {}).", err),
                &format!("Failed to change EcoQoS mode (Windows error code {}).", err),
            )));
        }
    }
    Ok(())
}

pub fn set_affinity(pid: u32, cores: &[u32]) -> AppResult<()> {
    if pid == 0 || pid == 4 {
        return Err(AppError::invalid(tr(
            "Нельзя изменить привязку к ядрам системного процесса.",
            "Cannot change CPU affinity of a system process.",
        )));
    }
    if cores.is_empty() {
        return Err(AppError::invalid(tr(
            "Нужно выбрать хотя бы одно ядро.",
            "Select at least one core.",
        )));
    }
    let logical = crate::win::system::system_info().logical_cores;
    let mut mask: u64 = 0;
    for &c in cores {
        if c >= logical || c >= 64 {
            return Err(AppError::invalid(tr(
                &format!("Недопустимый номер ядра: {}.", c),
                &format!("Invalid core index: {}.", c),
            )));
        }
        mask |= 1u64 << c;
    }
    unsafe {
        let h = open_for_control(pid);
        if h == 0 {
            return Err(open_error(
                pid,
                "изменить привязку к ядрам",
                "change CPU affinity",
            ));
        }
        let ok = SetProcessAffinityMask(h, mask as usize);
        let err = GetLastError();
        CloseHandle(h);
        if ok == 0 {
            if err == ERROR_ACCESS_DENIED {
                return Err(AppError::denied());
            }
            if err == ERROR_INVALID_PARAMETER {
                return Err(AppError::invalid(tr(
                    "Недопустимый набор ядер для этого процесса.",
                    "Invalid core set for this process.",
                )));
            }
            return Err(AppError::io(tr(
                &format!(
                    "Не удалось изменить привязку к ядрам (код Windows {}).",
                    err
                ),
                &format!(
                    "Failed to change CPU affinity (Windows error code {}).",
                    err
                ),
            )));
        }
    }
    Ok(())
}

pub fn process_details(pid: u32, gpu_by_pid: &HashMap<u32, f32>) -> AppResult<ProcessDetails> {
    let raws = raw_list();
    let r = raws.into_iter().find(|r| r.pid == pid).ok_or_else(|| {
        AppError::not_found(tr(
            "Процесс не найден — возможно, он уже завершён.",
            "Process not found — it may have already exited.",
        ))
    })?;

    let mut d = ProcessDetails {
        pid,
        parent_pid: r.parent_pid,
        name: r.name.clone(),
        arch: tr("неизвестно", "unknown"),
        priority: base_priority_key(r.base_priority).to_string(),
        threads: r.threads,
        handles: r.handles,
        session_id: r.session_id,
        start_time_ms: filetime_to_unix_ms(r.create_time),
        cpu_time_ms: ((r.user_time + r.kernel_time).max(0) / 10_000) as u64,
        working_set: r.working_set,
        peak_working_set: r.peak_working_set,
        private_bytes: r.private_bytes,
        virtual_size: r.virtual_size,
        peak_virtual_size: r.peak_virtual_size,
        page_faults: r.page_faults,
        read_bytes: r.read_bytes,
        write_bytes: r.write_bytes,
        other_bytes: r.other_bytes,
        gpu_pct: *gpu_by_pid.get(&pid).unwrap_or(&0.0),
        ..Default::default()
    };

    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h != 0 {
            let ident = resolve_identity(pid);
            d.path = ident.path;
            d.user = ident.user;
            d.elevated = ident.elevated;
            d.cmdline = query_cmdline(h);
            d.arch = process_arch(h);
            let class = GetPriorityClass(h);
            if class != 0 {
                d.priority = class_priority_key(class).to_string();
            }
            CloseHandle(h);
        }
        let hc = open_for_control(pid);
        if hc != 0 {
            d.ecoqos_enabled = query_ecoqos(hc);
            d.affinity_cores = query_affinity(hc);
            CloseHandle(hc);
        }
    }
    Ok(d)
}
