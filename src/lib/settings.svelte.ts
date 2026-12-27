export type Theme = "dark" | "light";
export type Density = "comfortable" | "compact";
export type Language = "ru" | "en";
export type ProcessView = "list" | "tree" | "groups";

export interface WidgetFlags {
  cpu: boolean;
  memory: boolean;
  disk: boolean;
  network: boolean;
  gpu: boolean;
  top: boolean;
  system: boolean;
  cores: boolean;
}

export type TaskbarWidgetKind = "summary" | "cpu" | "memory" | "net" | "disk" | "gpu";

export interface TaskbarSettings {
  enabled: boolean;
  widget: TaskbarWidgetKind;
  chips: {
    cpu: boolean;
    memory: boolean;
    net: boolean;
    disk: boolean;
    gpu: boolean;
  };
  align: "left" | "center" | "right";
  overlay: boolean;
}

export interface SettingsShape {
  theme: Theme;
  density: Density;
  language: Language;
  intervalMs: number;
  confirmKill: boolean;
  processView: ProcessView;
  widgets: WidgetFlags;
  taskbar: TaskbarSettings;
}

const KEY = "taskpilot.settings.v1";

const defaults: SettingsShape = {
  theme: "dark",
  density: "comfortable",
  language: "ru",
  intervalMs: 1000,
  confirmKill: true,
  processView: "list",
  widgets: {
    cpu: true,
    memory: true,
    disk: true,
    network: true,
    gpu: true,
    top: true,
    system: true,
    cores: true,
  },
  taskbar: {
    enabled: false,
    widget: "summary",
    chips: { cpu: true, memory: true, net: true, disk: true, gpu: true },
    align: "center",
    overlay: true,
  },
};

const TASKBAR_WIDGETS: TaskbarWidgetKind[] = ["summary", "cpu", "memory", "net", "disk", "gpu"];
const PROCESS_VIEWS: ProcessView[] = ["list", "tree", "groups"];

function clone<T>(v: T): T {
  return JSON.parse(JSON.stringify(v)) as T;
}

function parseSettings(raw: unknown): SettingsShape {
  const p = (raw && typeof raw === "object" ? raw : {}) as Partial<SettingsShape>;
  const base = clone(defaults);
  return {
    ...base,
    ...p,
    language: p.language === "en" ? "en" : "ru",
    processView: PROCESS_VIEWS.includes(p.processView as ProcessView)
      ? (p.processView as ProcessView)
      : "list",
    widgets: { ...base.widgets, ...(p.widgets ?? {}) },
    taskbar: {
      ...base.taskbar,
      ...(p.taskbar ?? {}),
      widget: TASKBAR_WIDGETS.includes(p.taskbar?.widget as TaskbarWidgetKind)
        ? (p.taskbar!.widget as TaskbarWidgetKind)
        : "summary",
      align:
        p.taskbar?.align === "left" || p.taskbar?.align === "right"
          ? p.taskbar.align
          : "center",
      chips: { ...base.taskbar.chips, ...(p.taskbar?.chips ?? {}) },
    },
  };
}

function load(): SettingsShape {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return clone(defaults);
    return parseSettings(JSON.parse(raw));
  } catch {
    return clone(defaults);
  }
}

export const settings = $state<SettingsShape>(load());

export function saveSettings() {
  try {
    localStorage.setItem(KEY, JSON.stringify($state.snapshot(settings)));
  } catch {
    /* storage unavailable */
  }
}

/** Applies settings from localStorage into the reactive store (used by secondary windows). */
export function reloadSettingsFromStorage() {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return;
    const next = parseSettings(JSON.parse(raw));
    settings.theme = next.theme;
    settings.density = next.density;
    settings.language = next.language;
    settings.intervalMs = next.intervalMs;
    settings.confirmKill = next.confirmKill;
    settings.processView = next.processView;
    settings.widgets = next.widgets;
    settings.taskbar = next.taskbar;
  } catch {
    /* ignore */
  }
}

export function resetSettings() {
  const d = clone(defaults);
  settings.theme = d.theme;
  settings.density = d.density;
  settings.language = d.language;
  settings.intervalMs = d.intervalMs;
  settings.confirmKill = d.confirmKill;
  settings.processView = d.processView;
  settings.widgets = d.widgets;
  settings.taskbar = d.taskbar;
  saveSettings();
}
