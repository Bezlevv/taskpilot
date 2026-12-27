use std::ffi::c_void;
use std::net::{Ipv4Addr, Ipv6Addr};

use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID,
    MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, MIB_UDP6ROW_OWNER_PID, MIB_UDP6TABLE_OWNER_PID,
    MIB_UDPROW_OWNER_PID, MIB_UDPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
};

use super::processes;
use super::types::ConnectionInfo;

const AF_INET_VALUE: u32 = 2;
const AF_INET6_VALUE: u32 = 23;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;

fn tcp_state_key(state: u32) -> &'static str {
    match state {
        1 => "closed",
        2 => "listen",
        3 => "syn_sent",
        4 => "syn_rcvd",
        5 => "established",
        6 => "fin_wait1",
        7 => "fin_wait2",
        8 => "close_wait",
        9 => "closing",
        10 => "last_ack",
        11 => "time_wait",
        12 => "delete_tcb",
        _ => "unknown",
    }
}

fn port_from_dword(dw: u32) -> u16 {
    u16::from_be((dw & 0xFFFF) as u16)
}

unsafe fn tcp_v4(out: &mut Vec<ConnectionInfo>) {
    let mut size: u32 = 0;
    let mut st = GetExtendedTcpTable(
        std::ptr::null_mut(),
        &mut size,
        0,
        AF_INET_VALUE,
        TCP_TABLE_OWNER_PID_ALL,
        0,
    );
    if st != ERROR_INSUFFICIENT_BUFFER || size == 0 {
        return;
    }
    let mut buf: Vec<u64> = vec![0; (size as usize).div_ceil(8) + 1];
    let mut size2 = (buf.len() * 8) as u32;
    st = GetExtendedTcpTable(
        buf.as_mut_ptr() as *mut c_void,
        &mut size2,
        0,
        AF_INET_VALUE,
        TCP_TABLE_OWNER_PID_ALL,
        0,
    );
    if st != 0 {
        return;
    }
    let table = &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID);
    let rows: &[MIB_TCPROW_OWNER_PID] =
        std::slice::from_raw_parts(table.table.as_ptr(), table.dwNumEntries as usize);
    for r in rows {
        let local = format!(
            "{}:{}",
            Ipv4Addr::from(u32::from_be(r.dwLocalAddr)),
            port_from_dword(r.dwLocalPort)
        );
        let remote = format!(
            "{}:{}",
            Ipv4Addr::from(u32::from_be(r.dwRemoteAddr)),
            port_from_dword(r.dwRemotePort)
        );
        out.push(ConnectionInfo {
            protocol: "TCP".into(),
            ip_version: 4,
            local_addr: local,
            remote_addr: Some(remote),
            state: Some(tcp_state_key(r.dwState).into()),
            pid: r.dwOwningPid,
            process_name: None,
        });
    }
}

unsafe fn tcp_v6(out: &mut Vec<ConnectionInfo>) {
    let mut size: u32 = 0;
    let mut st = GetExtendedTcpTable(
        std::ptr::null_mut(),
        &mut size,
        0,
        AF_INET6_VALUE,
        TCP_TABLE_OWNER_PID_ALL,
        0,
    );
    if st != ERROR_INSUFFICIENT_BUFFER || size == 0 {
        return;
    }
    let mut buf: Vec<u64> = vec![0; (size as usize).div_ceil(8) + 1];
    let mut size2 = (buf.len() * 8) as u32;
    st = GetExtendedTcpTable(
        buf.as_mut_ptr() as *mut c_void,
        &mut size2,
        0,
        AF_INET6_VALUE,
        TCP_TABLE_OWNER_PID_ALL,
        0,
    );
    if st != 0 {
        return;
    }
    let table = &*(buf.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID);
    let rows: &[MIB_TCP6ROW_OWNER_PID] =
        std::slice::from_raw_parts(table.table.as_ptr(), table.dwNumEntries as usize);
    for r in rows {
        let local = format!(
            "[{}]:{}",
            Ipv6Addr::from(r.ucLocalAddr),
            port_from_dword(r.dwLocalPort)
        );
        let remote = format!(
            "[{}]:{}",
            Ipv6Addr::from(r.ucRemoteAddr),
            port_from_dword(r.dwRemotePort)
        );
        out.push(ConnectionInfo {
            protocol: "TCP".into(),
            ip_version: 6,
            local_addr: local,
            remote_addr: Some(remote),
            state: Some(tcp_state_key(r.dwState).into()),
            pid: r.dwOwningPid,
            process_name: None,
        });
    }
}

unsafe fn udp_v4(out: &mut Vec<ConnectionInfo>) {
    let mut size: u32 = 0;
    let mut st = GetExtendedUdpTable(
        std::ptr::null_mut(),
        &mut size,
        0,
        AF_INET_VALUE,
        UDP_TABLE_OWNER_PID,
        0,
    );
    if st != ERROR_INSUFFICIENT_BUFFER || size == 0 {
        return;
    }
    let mut buf: Vec<u64> = vec![0; (size as usize).div_ceil(8) + 1];
    let mut size2 = (buf.len() * 8) as u32;
    st = GetExtendedUdpTable(
        buf.as_mut_ptr() as *mut c_void,
        &mut size2,
        0,
        AF_INET_VALUE,
        UDP_TABLE_OWNER_PID,
        0,
    );
    if st != 0 {
        return;
    }
    let table = &*(buf.as_ptr() as *const MIB_UDPTABLE_OWNER_PID);
    let rows: &[MIB_UDPROW_OWNER_PID] =
        std::slice::from_raw_parts(table.table.as_ptr(), table.dwNumEntries as usize);
    for r in rows {
        out.push(ConnectionInfo {
            protocol: "UDP".into(),
            ip_version: 4,
            local_addr: format!(
                "{}:{}",
                Ipv4Addr::from(u32::from_be(r.dwLocalAddr)),
                port_from_dword(r.dwLocalPort)
            ),
            remote_addr: None,
            state: None,
            pid: r.dwOwningPid,
            process_name: None,
        });
    }
}

unsafe fn udp_v6(out: &mut Vec<ConnectionInfo>) {
    let mut size: u32 = 0;
    let mut st = GetExtendedUdpTable(
        std::ptr::null_mut(),
        &mut size,
        0,
        AF_INET6_VALUE,
        UDP_TABLE_OWNER_PID,
        0,
    );
    if st != ERROR_INSUFFICIENT_BUFFER || size == 0 {
        return;
    }
    let mut buf: Vec<u64> = vec![0; (size as usize).div_ceil(8) + 1];
    let mut size2 = (buf.len() * 8) as u32;
    st = GetExtendedUdpTable(
        buf.as_mut_ptr() as *mut c_void,
        &mut size2,
        0,
        AF_INET6_VALUE,
        UDP_TABLE_OWNER_PID,
        0,
    );
    if st != 0 {
        return;
    }
    let table = &*(buf.as_ptr() as *const MIB_UDP6TABLE_OWNER_PID);
    let rows: &[MIB_UDP6ROW_OWNER_PID] =
        std::slice::from_raw_parts(table.table.as_ptr(), table.dwNumEntries as usize);
    for r in rows {
        out.push(ConnectionInfo {
            protocol: "UDP".into(),
            ip_version: 6,
            local_addr: format!(
                "[{}]:{}",
                Ipv6Addr::from(r.ucLocalAddr),
                port_from_dword(r.dwLocalPort)
            ),
            remote_addr: None,
            state: None,
            pid: r.dwOwningPid,
            process_name: None,
        });
    }
}

pub fn list_connections() -> Vec<ConnectionInfo> {
    let mut out: Vec<ConnectionInfo> = Vec::new();
    unsafe {
        tcp_v4(&mut out);
        tcp_v6(&mut out);
        udp_v4(&mut out);
        udp_v6(&mut out);
    }
    let names = processes::process_names();
    for c in &mut out {
        c.process_name = names.get(&c.pid).cloned();
    }
    out.sort_by(|a, b| {
        let ka = a.process_name.as_deref().unwrap_or("").to_lowercase();
        let kb = b.process_name.as_deref().unwrap_or("").to_lowercase();
        ka.cmp(&kb)
            .then_with(|| a.protocol.cmp(&b.protocol))
            .then_with(|| a.local_addr.cmp(&b.local_addr))
    });
    out
}
