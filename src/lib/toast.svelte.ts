import { error as logError } from "@tauri-apps/plugin-log";
import { errInfo } from "./api";

export type ToastKind = "ok" | "err" | "info";

export interface Toast {
  id: number;
  kind: ToastKind;
  text: string;
}

let nextId = 1;

export const toasts = $state<Toast[]>([]);

export function dismiss(id: number) {
  const i = toasts.findIndex((t) => t.id === id);
  if (i >= 0) toasts.splice(i, 1);
}

export function toast(kind: ToastKind, text: string, ms = 4500) {
  const id = nextId++;
  toasts.push({ id, kind, text });
  if (toasts.length > 5) toasts.shift();
  setTimeout(() => dismiss(id), ms);
}

function logUiError(text: string) {
  try {
    void logError(`[ui] ${text}`).catch(() => {});
  } catch {
    /* logging unavailable */
  }
}

export function toastError(e: unknown) {
  const info = errInfo(e);
  logUiError(`(${info.code}) ${info.message}`);
  toast("err", info.message);
}
