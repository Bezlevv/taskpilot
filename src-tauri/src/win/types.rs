use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Serialize, Clone, Default, Debug, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub hostname: String,
    pub os_name: String,
    pub os_version: String,
    pub os_build: String,
    pub cpu_name: String,
    pub physical_cores: u32,
    pub logical_cores: u32,
    pub total_memory: u64,
    pub page_size: u64,
}

#[derive(Serialize, Clone, Default, Debug, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct CpuStats {
    pub total_pct: f32,
    pub per_core: Vec<f32>,
}

#[derive(Serialize, Clone, Default, Debug, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct MemoryStats {
    pub total: u64,
    pub used: u64,
    pub available: u64,
    pub used_pct: f32,
    pub commit_used: u64,
    pub commit_total: u64,
    pub cache: u64,
    pub kernel_paged: u64,
    pub kernel_nonpaged: u64,
    pub process_count: u32,
    pub thread_count: u32,
    pub handle_count: u32,
}

#[derive(Serialize, Clone, Default, Debug, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct DiskStats {
    pub name: String,
    pub active_pct: f32,
    pub read_bps: f64,
    pub write_bps: f64,
}

#[derive(Serialize, Clone, Default, Debug, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct NetAdapterStats {
    pub name: String,
    pub rx_bps: f64,
    pub tx_bps: f64,
    pub link_mbps: u64,
}

#[derive(Serialize, Clone, Default, Debug, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct GpuStats {
    pub name: String,
    pub luid: String,
    pub utilization_pct: f32,
    pub dedicated_used: u64,
    pub dedicated_total: u64,
    pub shared_used: u64,
}

#[derive(Serialize, Clone, Default, Debug, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct ProcessInfo {
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
    pub path: Option<String>,
    pub cpu_pct: f32,
    pub memory: u64,
    pub working_set: u64,
    pub private_bytes: u64,
    pub disk_bps: f64,
    pub user: Option<String>,
    pub threads: u32,
    pub handles: u32,
    pub priority: String,
    pub gpu_pct: f32,
    pub suspended: bool,
    pub elevated: Option<bool>,
    pub session_id: u32,
    pub start_time_ms: u64,
    pub cpu_time_ms: u64,
}

#[derive(Serialize, Clone, Default, Debug, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub timestamp_ms: u64,
    pub uptime_secs: u64,
    pub elevated: bool,
    pub system: SystemInfo,
    pub cpu: CpuStats,
    pub memory: MemoryStats,
    pub disks: Vec<DiskStats>,
    pub network: Vec<NetAdapterStats>,
    pub gpus: Vec<GpuStats>,
    pub gpu_available: bool,
    pub processes: Vec<ProcessInfo>,
}

#[derive(Serialize, Clone, Default, Debug, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct ProcessDetails {
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
    pub path: Option<String>,
    pub cmdline: Option<String>,
    pub user: Option<String>,
    pub elevated: Option<bool>,
    pub arch: String,
    pub priority: String,
    pub threads: u32,
    pub handles: u32,
    pub session_id: u32,
    pub start_time_ms: u64,
    pub cpu_time_ms: u64,
    pub working_set: u64,
    pub peak_working_set: u64,
    pub private_bytes: u64,
    pub virtual_size: u64,
    pub peak_virtual_size: u64,
    pub page_faults: u32,
    pub read_bytes: u64,
    pub write_bytes: u64,
    pub other_bytes: u64,
    pub gpu_pct: f32,
    pub ecoqos_enabled: Option<bool>,
    pub affinity_cores: Option<Vec<u32>>,
}

#[derive(Serialize, Clone, Default, Debug, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct ServiceInfo {
    pub name: String,
    pub display_name: String,
    pub state: String,
    pub start_type: String,
    pub pid: u32,
}

#[derive(Serialize, Clone, Default, Debug, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct StartupItem {
    pub hive: String,
    pub location: String,
    pub name: String,
    pub command: String,
    pub source_label: String,
    pub is_32bit: bool,
    pub enabled: bool,
}

#[derive(Serialize, Clone, Default, Debug, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInfo {
    pub protocol: String,
    pub ip_version: u8,
    pub local_addr: String,
    pub remote_addr: Option<String>,
    pub state: Option<String>,
    pub pid: u32,
    pub process_name: Option<String>,
}

#[derive(Serialize, Clone, Default, Debug, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct UserSession {
    pub session_id: u32,
    pub user: String,
    pub domain: String,
    pub state: String,
    pub client_name: Option<String>,
    pub process_count: u32,
}

#[derive(Serialize, Clone, Default, Debug, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    pub hive: String,
    pub key_id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub install_location: String,
    pub uninstall_string: String,
    pub quiet_uninstall_string: String,
    pub windows_installer: bool,
    pub size_bytes: u64,
    pub install_date: String,
    pub icon_path: String,
    pub location_hint: String,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct Leftover {
    pub kind: String,
    pub path: String,
    pub label: String,
    pub size_bytes: u64,
    pub hive: String,
    pub key_path: String,
}

#[derive(Serialize, Clone, Default, Debug, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct CleanupReport {
    pub removed: Vec<String>,
    pub failed: Vec<String>,
    pub freed_bytes: u64,
}
