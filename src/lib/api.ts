import { invoke } from "@tauri-apps/api/core";
import type {
  AppError,
  CleanupReport,
  ConnectionInfo,
  InstalledApp,
  Leftover,
  ProcessDetails,
  ServiceInfo,
  Snapshot,
  StartupItem,
  UserSession,
} from "./types";

export const api = {
  getSnapshot: () => invoke<Snapshot>("get_snapshot"),
  setLanguage: (lang: string) => invoke<void>("set_language", { lang }),
  syncTaskbarWidget: (config: { enabled: boolean; align: string; overlay: boolean }) =>
    invoke<void>("sync_taskbar_widget", { config }),
  taskbarWidgetSize: (width: number) => invoke<void>("taskbar_widget_size", { width }),
  killProcess: (pid: number, tree: boolean) => invoke<string>("kill_process", { pid, tree }),
  suspendProcess: (pid: number, suspend: boolean) =>
    invoke<void>("suspend_process", { pid, suspend }),
  setPriority: (pid: number, priority: string) => invoke<void>("set_priority", { pid, priority }),
  setEcoqos: (pid: number, enabled: boolean) => invoke<void>("set_ecoqos", { pid, enabled }),
  setAffinity: (pid: number, cores: number[]) => invoke<void>("set_affinity", { pid, cores }),
  getProcessDetails: (pid: number) => invoke<ProcessDetails>("get_process_details", { pid }),
  openFileLocation: (path: string) => invoke<void>("open_file_location", { path }),
  openLogsFolder: () => invoke<void>("open_logs_folder"),
  getTaskmgrReplacement: () => invoke<boolean>("get_taskmgr_replacement"),
  setTaskmgrReplacement: (enable: boolean) =>
    invoke<boolean>("set_taskmgr_replacement", { enable }),
  getIcons: (paths: string[]) => invoke<Record<string, string>>("get_icons", { paths }),
  getServices: () => invoke<ServiceInfo[]>("get_services"),
  serviceAction: (name: string, action: string, startType?: number | null) =>
    invoke<string>("service_action", { name, action, startType: startType ?? null }),
  getStartup: () => invoke<StartupItem[]>("get_startup"),
  setStartup: (item: StartupItem, enabled: boolean) =>
    invoke<void>("set_startup", {
      hive: item.hive,
      location: item.location,
      name: item.name,
      is32bit: item.is32bit,
      enabled,
    }),
  getConnections: () => invoke<ConnectionInfo[]>("get_connections"),
  getUsers: () => invoke<UserSession[]>("get_users"),
  getApps: () => invoke<InstalledApp[]>("get_apps"),
  launchUninstaller: (hive: string, keyId: string, quiet: boolean) =>
    invoke<string>("launch_uninstaller", { hive, keyId, quiet }),
  scanAppLeftovers: (app: InstalledApp) =>
    invoke<Leftover[]>("scan_app_leftovers", {
      hive: app.hive,
      keyId: app.keyId,
      name: app.name,
      publisher: app.publisher,
      installLocation: app.installLocation,
      uninstallString: app.uninstallString,
    }),
  cleanupLeftovers: (items: Leftover[]) => invoke<CleanupReport>("cleanup_leftovers", { items }),
  relaunchElevated: () => invoke<void>("relaunch_elevated"),
};

export function errInfo(e: unknown): AppError {
  if (typeof e === "string") return { code: "generic", message: e };
  if (e && typeof e === "object") {
    const obj = e as { code?: unknown; message?: unknown };
    if (typeof obj.message === "string") {
      return { code: typeof obj.code === "string" ? obj.code : "generic", message: obj.message };
    }
  }
  return { code: "generic", message: String(e) };
}

export function errText(e: unknown): string {
  return errInfo(e).message;
}
