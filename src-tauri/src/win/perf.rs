use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::time::Instant;

use ntapi::ntexapi::{
    NtQuerySystemInformation, SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION,
    SystemProcessorPerformanceInformation,
};
use ntapi::winapi::ctypes::c_void as NtVoid;
use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};

use super::pdh::{PdhCounter, PdhQuery};
use super::types::{CpuStats, DiskStats, GpuStats, NetAdapterStats};
use super::util::read_pwstr;

const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC0000004u32 as i32;
const IF_OPER_STATUS_UP: i32 = 1;
const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;

struct PdhSet {
    query: PdhQuery,
    disk_idle: Option<PdhCounter>,
    disk_read: Option<PdhCounter>,
    disk_write: Option<PdhCounter>,
    gpu_util: Option<PdhCounter>,
    gpu_dedicated: Option<PdhCounter>,
    gpu_shared: Option<PdhCounter>,
}

#[derive(Clone)]
struct DxgiAdapterInfo {
    name: String,
    luid: String,
    dedicated_total: u64,
}

pub struct PerfOutput {
    pub cpu: CpuStats,
    pub disks: Vec<DiskStats>,
    pub network: Vec<NetAdapterStats>,
    pub gpus: Vec<GpuStats>,
    pub gpu_available: bool,
    pub gpu_by_pid: HashMap<u32, f32>,
}

pub struct PerfCollector {
    prev_cpu: Vec<(i64, i64, i64)>,
    pdh: Option<PdhSet>,
    prev_net: HashMap<u64, (u64, u64)>,
    prev_net_ts: Option<Instant>,
    adapters: Vec<DxgiAdapterInfo>,
}

impl PerfCollector {
    pub fn new() -> Self {
        let mut pdh = None;
        if let Some(query) = PdhQuery::new() {
            let disk_idle = query.add(r"\PhysicalDisk(*)\% Idle Time");
            let disk_read = query.add(r"\PhysicalDisk(*)\Disk Read Bytes/sec");
            let disk_write = query.add(r"\PhysicalDisk(*)\Disk Write Bytes/sec");
            let gpu_util = query.add(r"\GPU Engine(*)\Utilization Percentage");
            let gpu_dedicated = query.add(r"\GPU Adapter Memory(*)\Dedicated Usage");
            let gpu_shared = query.add(r"\GPU Adapter Memory(*)\Shared Usage");
            // Prime the query so the first collect has data to diff against.
            query.collect();
            pdh = Some(PdhSet {
                query,
                disk_idle,
                disk_read,
                disk_write,
                gpu_util,
                gpu_dedicated,
                gpu_shared,
            });
        }
        Self {
            prev_cpu: Vec::new(),
            pdh,
            prev_net: HashMap::new(),
            prev_net_ts: None,
            adapters: enumerate_adapters(),
        }
    }

    pub fn collect(&mut self) -> PerfOutput {
        let cpu = self.sample_cpu();
        let (disks, gpus, gpu_by_pid, gpu_available) = match &self.pdh {
            Some(pdh) => {
                pdh.query.collect();
                let disks = sample_disks(pdh);
                let (gpus, gpu_by_pid, gpu_available) = sample_gpus(pdh, &self.adapters);
                (disks, gpus, gpu_by_pid, gpu_available)
            }
            None => (Vec::new(), Vec::new(), HashMap::new(), false),
        };
        let network = self.sample_network();
        PerfOutput {
            cpu,
            disks,
            network,
            gpus,
            gpu_available,
            gpu_by_pid,
        }
    }

    fn sample_cpu(&mut self) -> CpuStats {
        unsafe {
            let mut len: u32 = 0;
            let status = NtQuerySystemInformation(
                SystemProcessorPerformanceInformation,
                std::ptr::null_mut(),
                0,
                &mut len,
            );
            if status != STATUS_INFO_LENGTH_MISMATCH || len == 0 {
                return CpuStats::default();
            }
            let mut raw: Vec<u8> = vec![0; len as usize];
            let mut ret = 0u32;
            let status = NtQuerySystemInformation(
                SystemProcessorPerformanceInformation,
                raw.as_mut_ptr() as *mut NtVoid,
                raw.len() as u32,
                &mut ret,
            );
            if status < 0 {
                return CpuStats::default();
            }
            let n = raw.len() / size_of::<SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION>();
            if n == 0 {
                return CpuStats::default();
            }
            let items = raw.as_ptr() as *const SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION;
            let mut per_core = Vec::with_capacity(n);
            let mut cur = Vec::with_capacity(n);
            let mut sum = 0.0f64;
            for i in 0..n {
                let p = &*items.add(i);
                let (idle, kernel, user) = (
                    *p.IdleTime.QuadPart(),
                    *p.KernelTime.QuadPart(),
                    *p.UserTime.QuadPart(),
                );
                cur.push((idle, kernel, user));
                let pct = if let Some(&(pi, pk, pu)) = self.prev_cpu.get(i) {
                    let d_idle = (idle - pi) as f64;
                    let d_total = ((kernel - pk) + (user - pu)) as f64;
                    if d_total > 0.0 {
                        ((d_total - d_idle) / d_total * 100.0).clamp(0.0, 100.0)
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                per_core.push(pct as f32);
                sum += pct;
            }
            self.prev_cpu = cur;
            CpuStats {
                total_pct: (sum / n as f64) as f32,
                per_core,
            }
        }
    }

    fn sample_network(&mut self) -> Vec<NetAdapterStats> {
        unsafe {
            let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
            if GetIfTable2(&mut table) != 0 || table.is_null() {
                return Vec::new();
            }
            let n = (*table).NumEntries as usize;
            let rows = (*table).Table.as_ptr();
            let now = Instant::now();
            let dt = self
                .prev_net_ts
                .map(|t| now.duration_since(t).as_secs_f64())
                .unwrap_or(0.0);
            let mut new_prev: HashMap<u64, (u64, u64)> = HashMap::with_capacity(n);
            let mut out = Vec::new();
            for i in 0..n {
                let row = &*rows.add(i);
                let luid = row.InterfaceLuid.Value;
                new_prev.insert(luid, (row.InOctets, row.OutOctets));
                if row.OperStatus != IF_OPER_STATUS_UP || row.Type == IF_TYPE_SOFTWARE_LOOPBACK {
                    continue;
                }
                // Keep only real hardware interfaces; drop filter drivers and pseudo adapters.
                // InterfaceAndOperStatusFlags: bit0 = HardwareInterface, bit1 = FilterInterface.
                let flags = row.InterfaceAndOperStatusFlags._bitfield;
                if (flags & 0x01) == 0 || (flags & 0x02) != 0 {
                    continue;
                }
                let mut name = read_pwstr(row.Alias.as_ptr());
                if name.is_empty() {
                    name = read_pwstr(row.Description.as_ptr());
                }
                let (rx, tx) = match (self.prev_net.get(&luid), dt > 0.0) {
                    (Some(&(pi, po)), true) => (
                        row.InOctets.saturating_sub(pi) as f64 / dt,
                        row.OutOctets.saturating_sub(po) as f64 / dt,
                    ),
                    _ => (0.0, 0.0),
                };
                out.push(NetAdapterStats {
                    name,
                    rx_bps: rx,
                    tx_bps: tx,
                    link_mbps: row.ReceiveLinkSpeed / 1_000_000,
                });
            }
            FreeMibTable(table as *const c_void);
            self.prev_net = new_prev;
            self.prev_net_ts = Some(now);
            out
        }
    }
}

fn sample_disks(pdh: &PdhSet) -> Vec<DiskStats> {
    let idle = pdh
        .disk_idle
        .as_ref()
        .and_then(|c| c.array())
        .unwrap_or_default();
    let read = pdh
        .disk_read
        .as_ref()
        .and_then(|c| c.array())
        .unwrap_or_default();
    let write = pdh
        .disk_write
        .as_ref()
        .and_then(|c| c.array())
        .unwrap_or_default();
    if idle.is_empty() {
        return Vec::new();
    }
    let read_map: HashMap<&str, f64> = read.iter().map(|(n, v)| (n.as_str(), *v)).collect();
    let write_map: HashMap<&str, f64> = write.iter().map(|(n, v)| (n.as_str(), *v)).collect();
    let mut out = Vec::with_capacity(idle.len());
    for (name, idle_v) in &idle {
        let active = (100.0 - idle_v).clamp(0.0, 100.0);
        out.push(DiskStats {
            name: name.clone(),
            active_pct: active as f32,
            read_bps: read_map.get(name.as_str()).copied().unwrap_or(0.0).max(0.0),
            write_bps: write_map
                .get(name.as_str())
                .copied()
                .unwrap_or(0.0)
                .max(0.0),
        });
    }
    // "_Total" first.
    out.sort_by(|a, b| {
        let ka = if a.name == "_Total" { 0 } else { 1 };
        let kb = if b.name == "_Total" { 0 } else { 1 };
        ka.cmp(&kb).then_with(|| a.name.cmp(&b.name))
    });
    out
}

struct EngineParsed {
    pid: u32,
    luid: String,
    engine: String,
}

fn parse_engine_instance(name: &str) -> Option<EngineParsed> {
    let tokens: Vec<&str> = name.split('_').collect();
    let mut pid: Option<u32> = None;
    let mut luid: Option<String> = None;
    let mut engine: Option<String> = None;
    let mut i = 0usize;
    while i < tokens.len() {
        match tokens[i] {
            "pid" if i + 1 < tokens.len() => {
                pid = tokens[i + 1].parse::<u32>().ok();
                i += 2;
            }
            "luid" if i + 2 < tokens.len() => {
                luid = Some(format!(
                    "luid_{}_{}",
                    tokens[i + 1].to_lowercase(),
                    tokens[i + 2].to_lowercase()
                ));
                i += 3;
            }
            "eng" if i + 1 < tokens.len() => {
                engine = Some(tokens[i + 1].to_string());
                i += 2;
            }
            _ => i += 1,
        }
    }
    Some(EngineParsed {
        pid: pid?,
        luid: luid?,
        engine: engine.unwrap_or_else(|| "0".into()),
    })
}

fn parse_luid_only(name: &str) -> Option<String> {
    let tokens: Vec<&str> = name.split('_').collect();
    for i in 0..tokens.len() {
        if tokens[i] == "luid" && i + 2 < tokens.len() {
            return Some(format!(
                "luid_{}_{}",
                tokens[i + 1].to_lowercase(),
                tokens[i + 2].to_lowercase()
            ));
        }
    }
    None
}

fn sample_gpus(
    pdh: &PdhSet,
    adapters: &[DxgiAdapterInfo],
) -> (Vec<GpuStats>, HashMap<u32, f32>, bool) {
    let util = pdh
        .gpu_util
        .as_ref()
        .and_then(|c| c.array())
        .unwrap_or_default();
    let dedicated = pdh
        .gpu_dedicated
        .as_ref()
        .and_then(|c| c.array())
        .unwrap_or_default();
    let shared = pdh
        .gpu_shared
        .as_ref()
        .and_then(|c| c.array())
        .unwrap_or_default();

    if util.is_empty() && dedicated.is_empty() {
        return (Vec::new(), HashMap::new(), false);
    }

    let mut by_pid: HashMap<u32, f64> = HashMap::new();
    let mut engine_sum: HashMap<(String, String), f64> = HashMap::new();
    for (name, value) in &util {
        if let Some(p) = parse_engine_instance(name) {
            *by_pid.entry(p.pid).or_insert(0.0) += *value;
            *engine_sum
                .entry((p.luid.clone(), p.engine.clone()))
                .or_insert(0.0) += *value;
        }
    }
    let mut adapter_util: HashMap<String, f64> = HashMap::new();
    for ((luid, _engine), value) in &engine_sum {
        let e = adapter_util.entry(luid.clone()).or_insert(0.0);
        if *value > *e {
            *e = *value;
        }
    }
    let gpu_by_pid: HashMap<u32, f32> = by_pid
        .into_iter()
        .map(|(pid, v)| (pid, v.clamp(0.0, 100.0) as f32))
        .collect();

    let mut mem_dedicated: HashMap<String, u64> = HashMap::new();
    for (name, value) in &dedicated {
        if let Some(luid) = parse_luid_only(name) {
            let e = mem_dedicated.entry(luid).or_insert(0);
            *e += value.max(0.0) as u64;
        }
    }
    let mut mem_shared: HashMap<String, u64> = HashMap::new();
    for (name, value) in &shared {
        if let Some(luid) = parse_luid_only(name) {
            let e = mem_shared.entry(luid).or_insert(0);
            *e += value.max(0.0) as u64;
        }
    }

    let mut gpus: Vec<GpuStats> = Vec::new();
    if adapters.is_empty() {
        let mut luids: Vec<String> = adapter_util
            .keys()
            .chain(mem_dedicated.keys())
            .cloned()
            .collect();
        luids.sort();
        luids.dedup();
        for luid in luids {
            gpus.push(GpuStats {
                name: super::i18n::tr("Графический адаптер", "Graphics adapter"),
                utilization_pct: adapter_util
                    .get(&luid)
                    .copied()
                    .unwrap_or(0.0)
                    .clamp(0.0, 100.0) as f32,
                dedicated_used: mem_dedicated.get(&luid).copied().unwrap_or(0),
                dedicated_total: 0,
                shared_used: mem_shared.get(&luid).copied().unwrap_or(0),
                luid,
            });
        }
    } else {
        for a in adapters {
            gpus.push(GpuStats {
                name: a.name.clone(),
                luid: a.luid.clone(),
                utilization_pct: adapter_util
                    .get(&a.luid)
                    .copied()
                    .unwrap_or(0.0)
                    .clamp(0.0, 100.0) as f32,
                dedicated_used: mem_dedicated.get(&a.luid).copied().unwrap_or(0),
                dedicated_total: a.dedicated_total,
                shared_used: mem_shared.get(&a.luid).copied().unwrap_or(0),
            });
        }
    }
    let available = !gpus.is_empty();
    (gpus, gpu_by_pid, available)
}

fn enumerate_adapters() -> Vec<DxgiAdapterInfo> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    let mut out = Vec::new();
    unsafe {
        if let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() {
            let mut i = 0u32;
            while let Ok(adapter) = factory.EnumAdapters1(i) {
                if let Ok(desc) = adapter.GetDesc1() {
                    let flags: u32 = desc.Flags;
                    if flags & 2 == 0 {
                        let desc_arr = &desc.Description;
                        let end = desc_arr
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(desc_arr.len());
                        let name = String::from_utf16_lossy(&desc_arr[..end]);
                        let luid = desc.AdapterLuid;
                        let luid_str =
                            format!("luid_0x{:08x}_0x{:08x}", luid.HighPart as u32, luid.LowPart)
                                .to_lowercase();
                        out.push(DxgiAdapterInfo {
                            name,
                            luid: luid_str,
                            dedicated_total: desc.DedicatedVideoMemory as u64,
                        });
                    }
                }
                i += 1;
            }
        }
    }
    out
}
