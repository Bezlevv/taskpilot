export type Theme = "dark" | "light";
export type Density = "comfortable" | "compact";
export type Language = "ru" | "en";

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

export interface SettingsShape {
  theme: Theme;
  density: Density;
  language: Language;
  intervalMs: number;
  confirmKill: boolean;
  widgets: WidgetFlags;
}

const KEY = "taskpilot.settings.v1";

const defaults: SettingsShape = {
  theme: "dark",
  density: "comfortable",
  language: "ru",
  intervalMs: 1000,
  confirmKill: true,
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
};

function load(): SettingsShape {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return clone(defaults);
    const p = JSON.parse(raw) as Partial<SettingsShape>;
    return {
      ...clone(defaults),
      ...p,
      language: p.language === "en" ? "en" : "ru",
      widgets: { ...defaults.widgets, ...(p.widgets ?? {}) },
    };
  } catch {
    return clone(defaults);
  }
}

function clone<T>(v: T): T {
  return JSON.parse(JSON.stringify(v)) as T;
}

export const settings = $state<SettingsShape>(load());

export function saveSettings() {
  try {
    localStorage.setItem(KEY, JSON.stringify($state.snapshot(settings)));
  } catch {
    /* storage unavailable */
  }
}

export function resetSettings() {
  const d = clone(defaults);
  settings.theme = d.theme;
  settings.density = d.density;
  settings.language = d.language;
  settings.intervalMs = d.intervalMs;
  settings.confirmKill = d.confirmKill;
  settings.widgets = d.widgets;
  saveSettings();
}
