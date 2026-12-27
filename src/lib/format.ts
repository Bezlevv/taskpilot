const nf1 = new Intl.NumberFormat("ru-RU", { maximumFractionDigits: 1 });
const nf0 = new Intl.NumberFormat("ru-RU", { maximumFractionDigits: 0 });

const UNITS = ["Б", "КБ", "МБ", "ГБ", "ТБ"];

export function bytesParts(v: number, digits = 1): { value: string; unit: string } {
  if (!isFinite(v) || v <= 0) return { value: "0", unit: "Б" };
  let i = 0;
  let x = v;
  while (x >= 1024 && i < UNITS.length - 1) {
    x /= 1024;
    i++;
  }
  if (x >= 100 || i === 0) {
    return { value: nf0.format(x), unit: UNITS[i] };
  }
  return { value: (digits === 0 ? nf0 : nf1).format(x), unit: UNITS[i] };
}

export function bytes(v: number, digits = 1): string {
  const p = bytesParts(v, digits);
  return `${p.value} ${p.unit}`;
}

export function rate(v: number): string {
  return `${bytes(v)}/с`;
}

export function pct(v: number, digits = 1): string {
  if (!isFinite(v) || v < 0) return "—";
  return `${(digits === 0 ? nf0 : nf1).format(v)}%`;
}

export function int(v: number): string {
  return nf0.format(v);
}

export function uptime(secs: number): string {
  if (!isFinite(secs) || secs <= 0) return "—";
  const d = Math.floor(secs / 86400);
  const h = Math.floor((secs % 86400) / 3600);
  const m = Math.floor((secs % 3600) / 60);
  const s = Math.floor(secs % 60);
  const hms = `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  return d > 0 ? `${d} д ${hms}` : hms;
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
    return new Date(ms).toLocaleString("ru-RU");
  } catch {
    return "—";
  }
}

export function dateFromYmd(ymd: string): string {
  if (!/^\d{8}$/.test(ymd)) return ymd || "—";
  return `${ymd.slice(6, 8)}.${ymd.slice(4, 6)}.${ymd.slice(0, 4)}`;
}

export const PRIORITY_LABELS: Record<string, string> = {
  idle: "Низкий (простой)",
  below_normal: "Ниже среднего",
  normal: "Обычный",
  above_normal: "Выше среднего",
  high: "Высокий",
  realtime: "Реального времени",
};

export const SERVICE_STATE_LABELS: Record<string, string> = {
  running: "Работает",
  stopped: "Остановлена",
  start_pending: "Запускается…",
  stop_pending: "Останавливается…",
  continue_pending: "Возобновляется…",
  pause_pending: "Приостанавливается…",
  paused: "Приостановлена",
  unknown: "Неизвестно",
};

export const START_TYPE_LABELS: Record<string, string> = {
  auto: "Авто",
  auto_delayed: "Авто (отложенный)",
  manual: "Вручную",
  disabled: "Отключена",
  boot: "Загрузка",
  system: "Система",
  unknown: "—",
};

export const TCP_STATE_LABELS: Record<string, string> = {
  listen: "Слушает",
  established: "Установлено",
  syn_sent: "SYN_SENT",
  syn_rcvd: "SYN_RCVD",
  fin_wait1: "FIN_WAIT1",
  fin_wait2: "FIN_WAIT2",
  close_wait: "CLOSE_WAIT",
  closing: "CLOSING",
  last_ack: "LAST_ACK",
  time_wait: "TIME_WAIT",
  closed: "Закрыто",
  delete_tcb: "Удаляется",
  unknown: "—",
};

export const USER_STATE_LABELS: Record<string, string> = {
  active: "Активен",
  connected: "Подключён",
  connect_query: "Запрос подключения",
  shadow: "Теневой сеанс",
  disconnected: "Отключён",
  idle: "Простой",
  listen: "Ожидание",
  reset: "Сброс",
  shadow_unknown: "—",
  down: "Недоступен",
  init: "Инициализация",
  unknown: "Неизвестно",
};

export function heatStyle(pct: number, rgb: string, scale = 0.34): string {
  const k = Math.max(0, Math.min(1, pct / 100));
  if (k <= 0.005) return "";
  return `background: rgba(${rgb}, ${(k * scale).toFixed(3)})`;
}
