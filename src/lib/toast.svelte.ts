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

export function toastError(e: unknown) {
  const text = typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
  toast("err", text);
}
