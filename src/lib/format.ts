import { settings } from "./settings.svelte";
import { t } from "./i18n.svelte";

const cache: Record<string, { nf1: Intl.NumberFormat; nf0: Intl.NumberFormat }> = {};

function fmts() {
  const loc = locale();
  if (!cache[loc]) {
    cache[loc] = {
      nf1: new Intl.NumberFormat(loc, { maximumFractionDigits: 1 }),
      nf0: new Intl.NumberFormat(loc, { maximumFractionDigits: 0 }),
    };
  }
  return cache[loc];
}

export function locale(): string {
  return settings.language === "en" ? "en-US" : "ru-RU";
}

const UNITS_RU = ["Б", "КБ", "МБ", "ГБ", "ТБ"];
const UNITS_EN = ["B", "KB", "MB", "GB", "TB"];

export function bytesParts(v: number, digits = 1): { value: string; unit: string } {
  const units = settings.language === "en" ? UNITS_EN : UNITS_RU;
  const f = fmts();
  if (!isFinite(v) || v <= 0) return { value: "0", unit: units[0] };
  let i = 0;
  let x = v;
  while (x >= 1024 && i < units.length - 1) {
    x /= 1024;
    i++;
  }
  if (x >= 100 || i === 0) {
    return { value: f.nf0.format(x), unit: units[i] };
  }
  return { value: (digits === 0 ? f.nf0 : f.nf1).format(x), unit: units[i] };
}

export function bytes(v: number, digits = 1): string {
  const p = bytesParts(v, digits);
  return `${p.value} ${p.unit}`;
}

export function rate(v: number): string {
  return `${bytes(v)}/${t("speed.unit_per_sec")}`;
}

export function pct(v: number, digits = 1): string {
  if (!isFinite(v) || v < 0) return "—";
  const f = fmts();
  return `${(digits === 0 ? f.nf0 : f.nf1).format(v)}%`;
}

export function int(v: number): string {
  return fmts().nf0.format(v);
}

export function uptime(secs: number): string {
  if (!isFinite(secs) || secs <= 0) return "—";
  const d = Math.floor(secs / 86400);
  const h = Math.floor((secs % 86400) / 3600);
  const m = Math.floor((secs % 3600) / 60);
  const s = Math.floor(secs % 60);
  const hms = `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  return d > 0 ? `${d} ${t("common.days")} ${hms}` : hms;
}

export function cpuTime(ms: number): string {
  if (!isFinite(ms) || ms <= 0) return "0:00:00";
  const total = Math.floor(ms / 1000);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function dateTime(ms: number): string {
  if (!ms) return "—";
  try {
    return new Date(ms).toLocaleString(locale());
  } catch {
    return "—";
  }
}

export function dateFromYmd(ymd: string): string {
  if (!/^\d{8}$/.test(ymd)) return ymd || "—";
  return `${ymd.slice(6, 8)}.${ymd.slice(4, 6)}.${ymd.slice(0, 4)}`;
}

export const PRIORITY_KEYS = ["idle", "below_normal", "normal", "above_normal", "high", "realtime"] as const;

export function priorityLabel(key: string): string {
  return t(`priority.${key}`);
}

export function serviceStateLabel(key: string): string {
  return t(`service.state.${key}`);
}

export function startTypeLabel(key: string): string {
  return t(`service.start.${key}`);
}

export function tcpStateLabel(key: string): string {
  return t(`tcp.state.${key}`);
}

export function userStateLabel(key: string): string {
  return t(`user.state.${key}`);
}

export function heatStyle(pct: number, rgb: string, scale = 0.34): string {
  const k = Math.max(0, Math.min(1, pct / 100));
  if (k <= 0.005) return "";
  return `background: rgba(${rgb}, ${(k * scale).toFixed(3)})`;
}
