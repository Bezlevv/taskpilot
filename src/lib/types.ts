export interface SystemInfo {
  hostname: string;
  osName: string;
  osVersion: string;
  osBuild: string;
  cpuName: string;
  physicalCores: number;
  logicalCores: number;
  totalMemory: number;
  pageSize: number;
}

export interface CpuStats {
  totalPct: number;
  perCore: number[];
}

export interface MemoryStats {
  total: number;
  used: number;
  available: number;
  usedPct: number;
  commitUsed: number;
  commitTotal: number;
  cache: number;
  kernelPaged: number;
  kernelNonpaged: number;
  processCount: number;
  threadCount: number;
  handleCount: number;
}

export interface DiskStats {
  name: string;
  activePct: number;
  readBps: number;
  writeBps: number;
}

export interface NetAdapterStats {
  name: string;
  rxBps: number;
  txBps: number;
  linkMbps: number;
}

export interface GpuStats {
  name: string;
  luid: string;
  utilizationPct: number;
  dedicatedUsed: number;
  dedicatedTotal: number;
  sharedUsed: number;
}

export interface ProcessInfo {
  pid: number;
  parentPid: number;
  name: string;
  path: string | null;
  cpuPct: number;
  memory: number;
  workingSet: number;
  privateBytes: number;
  user: string | null;
  threads: number;
  handles: number;
  priority: string;
  gpuPct: number;
  suspended: boolean;
  elevated: boolean | null;
  sessionId: number;
  startTimeMs: number;
  cpuTimeMs: number;
}

export interface Snapshot {
  timestampMs: number;
  uptimeSecs: number;
  elevated: boolean;
  system: SystemInfo;
  cpu: CpuStats;
  memory: MemoryStats;
  disks: DiskStats[];
  network: NetAdapterStats[];
  gpus: GpuStats[];
  gpuAvailable: boolean;
  processes: ProcessInfo[];
}

export interface ProcessDetails {
  pid: number;
  parentPid: number;
  name: string;
  path: string | null;
  cmdline: string | null;
  user: string | null;
  elevated: boolean | null;
  arch: string;
  priority: string;
  threads: number;
  handles: number;
  sessionId: number;
  startTimeMs: number;
  cpuTimeMs: number;
  workingSet: number;
  peakWorkingSet: number;
  privateBytes: number;
  virtualSize: number;
  peakVirtualSize: number;
  pageFaults: number;
  readBytes: number;
  writeBytes: number;
  otherBytes: number;
  gpuPct: number;
}

export interface ServiceInfo {
  name: string;
  displayName: string;
  state: string;
  startType: string;
  pid: number;
}

export interface StartupItem {
  hive: string;
  location: string;
  name: string;
  command: string;
  sourceLabel: string;
  is32bit: boolean;
  enabled: boolean;
}

export interface ConnectionInfo {
  protocol: string;
  ipVersion: number;
  localAddr: string;
  remoteAddr: string | null;
  state: string | null;
  pid: number;
  processName: string | null;
}

export interface UserSession {
  sessionId: number;
  user: string;
  domain: string;
  state: string;
  clientName: string | null;
  processCount: number;
}

export interface InstalledApp {
  hive: string;
  keyId: string;
  name: string;
  publisher: string;
  version: string;
  installLocation: string;
  uninstallString: string;
  quietUninstallString: string;
  windowsInstaller: boolean;
  sizeBytes: number;
  installDate: string;
  iconPath: string;
  locationHint: string;
}

export interface Leftover {
  kind: string;
  path: string;
  label: string;
  sizeBytes: number;
  hive: string;
  keyPath: string;
}

export interface CleanupReport {
  removed: string[];
  failed: string[];
  freedBytes: number;
}
