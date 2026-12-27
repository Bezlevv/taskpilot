use std::collections::HashSet;
use std::mem::{size_of, zeroed};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    ERROR_INSUFFICIENT_BUFFER, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_SERVICE_ALREADY_RUNNING,
    GetLastError,
};
use windows_sys::Win32::Security::SC_HANDLE;
use windows_sys::Win32::System::Services::{
    ChangeServiceConfigW, CloseServiceHandle, ControlService, ENUM_SERVICE_STATUS_PROCESSW,
    EnumServicesStatusExW, OpenSCManagerW, OpenServiceW, QUERY_SERVICE_CONFIGW,
    QueryServiceConfig2W, QueryServiceConfigW, QueryServiceStatusEx, SC_ENUM_PROCESS_INFO,
    SC_MANAGER_CONNECT, SC_MANAGER_ENUMERATE_SERVICE, SC_STATUS_PROCESS_INFO,
    SERVICE_CHANGE_CONFIG, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, SERVICE_CONTROL_STOP,
    SERVICE_NO_CHANGE, SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_START,
    SERVICE_STATE_ALL, SERVICE_STATUS, SERVICE_STATUS_PROCESS, SERVICE_STOP, SERVICE_STOPPED,
    SERVICE_WIN32, StartServiceW,
};

use super::error::{AppError, AppResult};
use super::i18n::tr;
use super::types::ServiceInfo;
use super::util::{read_pwstr, to_wide};

fn state_key(dw: u32) -> &'static str {
    match dw {
        1 => "stopped",
        2 => "start_pending",
        3 => "stop_pending",
        4 => "running",
        5 => "continue_pending",
        6 => "pause_pending",
        7 => "paused",
        _ => "unknown",
    }
}

fn start_type_key(dw: u32, delayed: bool) -> &'static str {
    match dw {
        0 => "boot",
        1 => "system",
        2 => {
            if delayed {
                "auto_delayed"
            } else {
                "auto"
            }
        }
        3 => "manual",
        4 => "disabled",
        _ => "unknown",
    }
}

unsafe fn query_start_type(scm: SC_HANDLE, name: &str) -> &'static str {
    let wname = to_wide(name);
    let svc = OpenServiceW(scm, wname.as_ptr(), SERVICE_QUERY_CONFIG);
    if svc == 0 {
        return "unknown";
    }
    let mut cfg: Vec<u64> = vec![0; 1024]; // 8 KiB
    let mut needed: u32 = 0;
    let mut ok = QueryServiceConfigW(
        svc,
        cfg.as_mut_ptr() as *mut QUERY_SERVICE_CONFIGW,
        (cfg.len() * 8) as u32,
        &mut needed,
    );
    if ok == 0 && GetLastError() == ERROR_INSUFFICIENT_BUFFER && needed > 0 {
        cfg = vec![0; (needed as usize).div_ceil(8) + 1];
        ok = QueryServiceConfigW(
            svc,
            cfg.as_mut_ptr() as *mut QUERY_SERVICE_CONFIGW,
            (cfg.len() * 8) as u32,
            &mut needed,
        );
    }
    let mut result = "unknown";
    if ok != 0 {
        let q = &*(cfg.as_ptr() as *const QUERY_SERVICE_CONFIGW);
        let mut delayed = false;
        if q.dwStartType == 2 {
            let mut d: u32 = 0;
            let mut n2: u32 = 0;
            if QueryServiceConfig2W(
                svc,
                SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
                &mut d as *mut u32 as *mut u8,
                size_of::<u32>() as u32,
                &mut n2,
            ) != 0
            {
                delayed = d != 0;
            }
        }
        result = start_type_key(q.dwStartType, delayed);
    }
    CloseServiceHandle(svc);
    result
}

pub fn list_services() -> AppResult<Vec<ServiceInfo>> {
    unsafe {
        let scm = OpenSCManagerW(
            std::ptr::null(),
            std::ptr::null(),
            SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE,
        );
        if scm == 0 {
            return Err(AppError::io(tr(
                &format!(
                    "Не удалось открыть диспетчер служб (код Windows {}).",
                    GetLastError()
                ),
                &format!(
                    "Failed to open the service manager (Windows error code {}).",
                    GetLastError()
                ),
            )));
        }
        let mut buf: Vec<u64> = vec![0; 256 * 1024 / 8];
        let mut services: Vec<ServiceInfo> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut resume: u32 = 0;
        let mut pages = 0;
        loop {
            pages += 1;
            if pages > 200 {
                break;
            }
            let mut needed: u32 = 0;
            let mut returned: u32 = 0;
            let ok = EnumServicesStatusExW(
                scm,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                buf.as_mut_ptr() as *mut u8,
                (buf.len() * 8) as u32,
                &mut needed,
                &mut returned,
                &mut resume,
                std::ptr::null(),
            );
            if ok == 0 {
                let err = GetLastError();
                if err == ERROR_MORE_DATA {
                    let words = (needed as usize).div_ceil(8) + 1;
                    if words > buf.len() {
                        buf = vec![0; words];
                    }
                    continue;
                }
                if err == ERROR_NO_MORE_ITEMS {
                    break;
                }
                if services.is_empty() {
                    CloseServiceHandle(scm);
                    return Err(AppError::io(tr(
                        &format!("Ошибка перечисления служб (код Windows {}).", err),
                        &format!("Failed to enumerate services (Windows error code {}).", err),
                    )));
                }
                break;
            }
            let ptr = buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW;
            let mut new_count = 0usize;
            for i in 0..returned as usize {
                let e = &*ptr.add(i);
                let name = read_pwstr(e.lpServiceName);
                if !seen.insert(name.clone()) {
                    continue;
                }
                new_count += 1;
                let display = read_pwstr(e.lpDisplayName);
                let st = &e.ServiceStatusProcess;
                let start_type = query_start_type(scm, &name);
                services.push(ServiceInfo {
                    display_name: if display.is_empty() {
                        name.clone()
                    } else {
                        display
                    },
                    name,
                    state: state_key(st.dwCurrentState).to_string(),
                    start_type: start_type.to_string(),
                    pid: st.dwProcessId,
                });
            }
            // The API may keep returning the same page when everything fits into one buffer.
            if returned == 0 || new_count == 0 {
                break;
            }
        }
        CloseServiceHandle(scm);
        services.sort_by(|a, b| {
            a.display_name
                .to_lowercase()
                .cmp(&b.display_name.to_lowercase())
        });
        Ok(services)
    }
}

unsafe fn query_state(svc: SC_HANDLE) -> u32 {
    let mut ssp: SERVICE_STATUS_PROCESS = zeroed();
    let mut needed: u32 = 0;
    if QueryServiceStatusEx(
        svc,
        SC_STATUS_PROCESS_INFO,
        &mut ssp as *mut _ as *mut u8,
        size_of::<SERVICE_STATUS_PROCESS>() as u32,
        &mut needed,
    ) != 0
    {
        ssp.dwCurrentState
    } else {
        0
    }
}

unsafe fn wait_for_state(svc: SC_HANDLE, want_running: bool, timeout_secs: u64) -> AppResult<()> {
    let start = Instant::now();
    let limit = Duration::from_secs(timeout_secs);
    loop {
        let st = query_state(svc);
        let target = if want_running {
            SERVICE_RUNNING
        } else {
            SERVICE_STOPPED
        };
        if st == target {
            return Ok(());
        }
        if start.elapsed() > limit {
            return Err(AppError::io(tr(
                &format!(
                    "Служба не перешла в состояние «{}» за {} с.",
                    if want_running {
                        "Работает"
                    } else {
                        "Остановлена"
                    },
                    timeout_secs
                ),
                &format!(
                    "The service did not reach the \"{}\" state within {} s.",
                    if want_running { "Running" } else { "Stopped" },
                    timeout_secs
                ),
            )));
        }
        sleep(Duration::from_millis(150));
    }
}

fn map_service_err(e: u32, name: &str) -> AppError {
    match e {
        5 => AppError::access_denied(tr(
            &format!(
                "Отказано в доступе к службе «{}». Запустите TaskPilot от имени администратора.",
                name
            ),
            &format!(
                "Access denied for service \"{}\". Run TaskPilot as administrator.",
                name
            ),
        )),
        1060 => AppError::not_found(tr(
            &format!("Служба «{}» не найдена.", name),
            &format!("Service \"{}\" was not found.", name),
        )),
        1058 => AppError::invalid(tr(
            "Служба отключена — сначала смените тип запуска на «Вручную» или «Авто».",
            "The service is disabled — change its startup type to Manual or Automatic first.",
        )),
        1056 => AppError::invalid(tr(
            "Служба уже запущена.",
            "The service is already running.",
        )),
        1062 => AppError::invalid(tr(
            "Служба уже остановлена.",
            "The service is already stopped.",
        )),
        _ => AppError::io(tr(
            &format!("Ошибка операции со службой (код Windows {}).", e),
            &format!("Service operation failed (Windows error code {}).", e),
        )),
    }
}

unsafe fn start_service(svc: SC_HANDLE, name: &str) -> AppResult<()> {
    if StartServiceW(svc, 0, std::ptr::null()) == 0 {
        let err = GetLastError();
        if err != ERROR_SERVICE_ALREADY_RUNNING {
            return Err(map_service_err(err, name));
        }
    }
    wait_for_state(svc, true, 15)
}

unsafe fn stop_service(svc: SC_HANDLE, name: &str) -> AppResult<()> {
    let mut status: SERVICE_STATUS = zeroed();
    if ControlService(svc, SERVICE_CONTROL_STOP, &mut status) == 0 {
        let err = GetLastError();
        if err != 1062 {
            // 1062 = service not started
            return Err(map_service_err(err, name));
        }
    }
    wait_for_state(svc, false, 15)
}

pub fn service_action(name: &str, action: &str, start_type: Option<u32>) -> AppResult<String> {
    let wname = to_wide(name);
    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if scm == 0 {
            return Err(AppError::io(tr(
                &format!(
                    "Не удалось открыть диспетчер служб (код Windows {}).",
                    GetLastError()
                ),
                &format!(
                    "Failed to open the service manager (Windows error code {}).",
                    GetLastError()
                ),
            )));
        }
        let access = match action {
            "start" => SERVICE_START | SERVICE_QUERY_STATUS,
            "stop" => SERVICE_STOP | SERVICE_QUERY_STATUS,
            "restart" => SERVICE_START | SERVICE_STOP | SERVICE_QUERY_STATUS,
            "set_start_type" => SERVICE_CHANGE_CONFIG,
            _ => {
                CloseServiceHandle(scm);
                return Err(AppError::invalid(tr(
                    "Неизвестное действие со службой.",
                    "Unknown service action.",
                )));
            }
        };
        let svc = OpenServiceW(scm, wname.as_ptr(), access);
        if svc == 0 {
            let err = GetLastError();
            CloseServiceHandle(scm);
            return Err(map_service_err(err, name));
        }
        let result = match action {
            "start" => start_service(svc, name)
                .map(|_| tr("Служба запущена.", "The service has been started.")),
            "stop" => stop_service(svc, name)
                .map(|_| tr("Служба остановлена.", "The service has been stopped.")),
            "restart" => stop_service(svc, name)
                .and_then(|_| start_service(svc, name))
                .map(|_| tr("Служба перезапущена.", "The service has been restarted.")),
            "set_start_type" => {
                let st = start_type.unwrap_or(0);
                if !(2..=4).contains(&st) {
                    Err(AppError::invalid(tr(
                        "Недопустимый тип запуска.",
                        "Invalid startup type.",
                    )))
                } else if ChangeServiceConfigW(
                    svc,
                    SERVICE_NO_CHANGE,
                    st,
                    SERVICE_NO_CHANGE,
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                ) != 0
                {
                    Ok(tr("Тип запуска изменён.", "Startup type has been changed."))
                } else {
                    Err(map_service_err(GetLastError(), name))
                }
            }
            _ => unreachable!(),
        };
        CloseServiceHandle(svc);
        CloseServiceHandle(scm);
        result
    }
}
