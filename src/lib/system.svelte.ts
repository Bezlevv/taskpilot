import { api, errText } from "./api";
import type { Snapshot } from "./types";

export const MAX_POINTS = 90;

export interface History {
  cpu: number[];
  perCore: number[][];
  memPct: number[];
  diskRead: number[];
  diskWrite: number[];
  diskActive: number[];
  netRx: number[];
  netTx: number[];
  gpuUtil: number[];
  gpuDedicated: number[];
}

function emptyHistory(): History {
  return {
    cpu: [],
    perCore: [],
    memPct: [],
    diskRead: [],
    diskWrite: [],
    diskActive: [],
    netRx: [],
    netTx: [],
    gpuUtil: [],
    gpuDedicated: [],
  };
}

export const sys = $state({
  snapshot: null as Snapshot | null,
  history: emptyHistory(),
  connected: false,
  error: "",
  paused: false,
  firstLoad: true,
  icons: {} as Record<string, string>,
});

function push(list: number[], v: number): number[] {
  const out = list.length >= MAX_POINTS ? list.slice(list.length - MAX_POINTS + 1) : list.slice();
  out.push(v);
  return out;
}

let busy = false;
const pendingIcons = new Set<string>();

export async function tick() {
  if (busy) return;
  busy = true;
  try {
    const snap = await api.getSnapshot();
    sys.snapshot = snap;
    sys.connected = true;
    sys.error = "";
    sys.firstLoad = false;
    const h = sys.history;
    const cores = snap.cpu.perCore.length;
    let perCore = h.perCore;
    if (perCore.length !== cores) {
      perCore = Array.from({ length: cores }, (_, i) => perCore[i] ?? []);
    }
    const diskTotal = snap.disks.find((d) => d.name === "_Total");
    const gpu0 = snap.gpus[0];
    const netRx = snap.network.reduce((a, n) => a + n.rxBps, 0);
    const netTx = snap.network.reduce((a, n) => a + n.txBps, 0);
    sys.history = {
      cpu: push(h.cpu, snap.cpu.totalPct),
      perCore: perCore.map((arr, i) => push(arr, snap.cpu.perCore[i] ?? 0)),
      memPct: push(h.memPct, snap.memory.usedPct),
      diskRead: push(h.diskRead, diskTotal?.readBps ?? 0),
      diskWrite: push(h.diskWrite, diskTotal?.writeBps ?? 0),
      diskActive: push(h.diskActive, diskTotal?.activePct ?? 0),
      netRx: push(h.netRx, netRx),
      netTx: push(h.netTx, netTx),
      gpuUtil: push(h.gpuUtil, gpu0 ? gpu0.utilizationPct : 0),
      gpuDedicated: push(h.gpuDedicated, gpu0 ? gpu0.dedicatedUsed : 0),
    };
    void loadIcons(snap.processes.map((p) => p.path).filter((x): x is string => !!x));
  } catch (e) {
    sys.connected = false;
    sys.error = errText(e);
  } finally {
    busy = false;
  }
}

async function loadIcons(paths: string[]) {
  const batch: string[] = [];
  for (const p of paths) {
    if (sys.icons[p] === undefined && !pendingIcons.has(p)) {
      pendingIcons.add(p);
      batch.push(p);
      if (batch.length >= 60) break;
    }
  }
  if (batch.length === 0) return;
  try {
    const map = await api.getIcons(batch);
    for (const p of batch) sys.icons[p] = map[p] ?? "";
  } catch {
    for (const p of batch) sys.icons[p] = "";
  } finally {
    for (const p of batch) pendingIcons.delete(p);
  }
}
