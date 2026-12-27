<script lang="ts">
  import { sys } from "$lib/system.svelte";
  import { settings } from "$lib/settings.svelte";
  import { api, errText } from "$lib/api";
  import type { ProcessInfo } from "$lib/types";
  import { bytes, dateTime, heatStyle, pct, PRIORITY_LABELS } from "$lib/format";
  import { toast, toastError } from "$lib/toast.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Monogram from "$lib/components/Monogram.svelte";
  import ContextMenu, { type CtxItem } from "$lib/components/ContextMenu.svelte";
  import Modal from "$lib/components/Modal.svelte";
  import ProcessDrawer from "$lib/components/ProcessDrawer.svelte";

  type SortKey = "name" | "cpuPct" | "memory" | "gpuPct" | "user" | "priority" | "startTimeMs" | "pid";

  let query = $state("");
  let sortKey = $state<SortKey>("cpuPct");
  let sortDir = $state<1 | -1>(-1);
  let selectedPid = $state<number | null>(null);
  let drawerPid = $state<number | null>(null);
  let ctx = $state<{ x: number; y: number; proc: ProcessInfo } | null>(null);
  let searchEl = $state<HTMLInputElement | null>(null);
  let confirmState = $state<{
    title: string;
    text: string;
    okLabel: string;
    danger: boolean;
    action: () => Promise<void>;
  } | null>(null);
  let confirmBusy = $state(false);

  let snap = $derived(sys.snapshot);
  let all = $derived(snap?.processes ?? []);
  let totalMem = $derived(snap?.memory.total ?? 1);

  let rows = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const filtered = q
      ? all.filter(
          (p) =>
            p.name.toLowerCase().includes(q) ||
            String(p.pid).includes(q) ||
            (p.user ?? "").toLowerCase().includes(q),
        )
      : all;
    const dir = sortDir;
    const k = sortKey;
    return [...filtered].sort((a, b) => {
      let cmp = 0;
      switch (k) {
        case "name":
          cmp = a.name.localeCompare(b.name, "ru", { sensitivity: "base" });
          break;
        case "user":
          cmp = (a.user ?? "").localeCompare(b.user ?? "");
          break;
        case "priority":
          cmp = a.priority.localeCompare(b.priority);
          break;
        case "startTimeMs":
          cmp = a.startTimeMs - b.startTimeMs;
          break;
        default:
          cmp = (a[k] as number) - (b[k] as number);
      }
      if (cmp === 0) cmp = a.name.localeCompare(b.name) || a.pid - b.pid;
      return cmp * dir;
    });
  });

  let selectedProc = $derived(selectedPid === null ? null : all.find((p) => p.pid === selectedPid) ?? null);
  let drawerProc = $derived(drawerPid === null ? null : all.find((p) => p.pid === drawerPid) ?? null);

  function setSort(k: SortKey) {
    if (sortKey === k) {
      sortDir = sortDir === 1 ? -1 : 1;
    } else {
      sortKey = k;
      sortDir = k === "name" || k === "user" || k === "priority" ? 1 : -1;
    }
  }

  function keydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
      e.preventDefault();
      searchEl?.focus();
      searchEl?.select();
    }
  }

  async function killNow(pid: number, tree: boolean) {
    try {
      const msg = await api.killProcess(pid, tree);
      toast("ok", msg);
      if (selectedPid === pid) selectedPid = null;
      if (drawerPid === pid) drawerPid = null;
    } catch (e) {
      toastError(e);
    }
  }

  function requestKill(pid: number, name: string, tree: boolean) {
    const text = tree
      ? `Будут завершены процесс «${name}» (PID ${pid}) и все его дочерние процессы. Несохранённые данные будут потеряны.`
      : `Процесс «${name}» (PID ${pid}) будет завершён. Несохранённые данные будут потеряны.`;
    if (!settings.confirmKill) {
      void killNow(pid, tree);
      return;
    }
    confirmState = {
      title: tree ? "Завершить дерево процессов?" : "Завершить процесс?",
      text,
      okLabel: "Завершить",
      danger: true,
      action: () => killNow(pid, tree),
    };
  }

  async function runConfirm() {
    if (!confirmState) return;
    confirmBusy = true;
    try {
      await confirmState.action();
    } finally {
      confirmBusy = false;
      confirmState = null;
    }
  }

  async function toggleSuspend(p: { pid: number; suspended: boolean }) {
    const want = !p.suspended;
    try {
      await api.suspendProcess(p.pid, want);
      toast("ok", want ? "Процесс приостановлен." : "Процесс возобновлён.");
    } catch (e) {
      toastError(e);
    }
  }

  async function openLocation(path: string | null) {
    if (!path) return;
    try {
      await api.openFileLocation(path);
    } catch (e) {
      toastError(e);
    }
  }

  let ctxItems = $derived.by((): CtxItem[] => {
    if (!ctx || !drawerSafe(ctx.proc)) return [];
    const p = ctx.proc;
    return [
      { label: "Завершить задачу", icon: "stop", danger: true, action: () => requestKill(p.pid, p.name, false) },
      {
        label: "Завершить дерево процессов",
        icon: "trash",
        danger: true,
        action: () => requestKill(p.pid, p.name, true),
      },
      { sep: true },
      {
        label: p.suspended ? "Возобновить" : "Приостановить",
        icon: p.suspended ? "play" : "pause",
        action: () => toggleSuspend(p),
      },
      { sep: true },
      {
        label: "Открыть расположение файла",
        icon: "folder",
        disabled: !p.path,
        action: () => openLocation(p.path),
      },
      {
        label: "Свойства",
        icon: "info",
        action: () => {
          selectedPid = p.pid;
          drawerPid = p.pid;
        },
      },
    ];
  });

  function drawerSafe(p: ProcessInfo | null): p is ProcessInfo {
    return p !== null;
  }
</script>

<svelte:window onkeydown={keydown} />

<div class="page">
  <div class="page-head">
    <div>
      <h1 class="page-title">Процессы</h1>
      <div class="page-sub">
        <span>Всего: <b class="num" style="color: var(--text)">{all.length}</b></span>
        <span class="faint">·</span>
        <span>Показано: <b class="num" style="color: var(--text)">{rows.length}</b></span>
        {#if snap?.elevated}
          <span class="chip chip-warn"><Icon name="shield" size={11} /> Администратор</span>
        {/if}
      </div>
    </div>
    <div class="head-actions">
      <button class="btn btn-sm" class:btn-primary={sys.paused} onclick={() => (sys.paused = !sys.paused)}>
        <Icon name={sys.paused ? "play" : "pause"} size={13} />
        {sys.paused ? "Продолжить" : "Пауза"}
      </button>
      <button
        class="btn btn-sm btn-danger-ghost"
        disabled={!selectedProc}
        onclick={() => selectedProc && requestKill(selectedProc.pid, selectedProc.name, false)}
      >
        <Icon name="stop" size={13} /> Завершить задачу
      </button>
      <button
        class="btn btn-sm"
        disabled={!selectedProc}
        onclick={() => selectedProc && (drawerPid = selectedProc.pid)}
      >
        <Icon name="info" size={13} /> Свойства
      </button>
    </div>
  </div>

  <div class="toolbar">
    <div class="input" style="flex: 1; max-width: 420px">
      <Icon name="search" size={15} />
      <input bind:this={searchEl} bind:value={query} placeholder="Поиск: имя, PID или пользователь…" aria-label="Поиск процессов" />
      {#if query}
        <button class="clear-btn" onclick={() => (query = "")} aria-label="Очистить">
          <Icon name="x" size={13} />
        </button>
      {/if}
    </div>
    <span class="faint" style="font-size: 12px">
      <span class="kbd">Ctrl</span> + <span class="kbd">F</span> — поиск
    </span>
    <span class="spacer"></span>
    {#if snap}
      <span class="faint num" style="font-size: 12px">Обновлено {new Date(snap.timestampMs).toLocaleTimeString("ru-RU")}</span>
    {/if}
  </div>

  <div class="card" style="overflow: hidden">
    <div class="table-wrap">
      <table class="tp-table">
        <thead>
          <tr>
            <th class="sortable" onclick={() => setSort("name")}>
              Процесс
              {#if sortKey === "name"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable num" style="width: 86px" onclick={() => setSort("cpuPct")}>
              ЦП
              {#if sortKey === "cpuPct"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable num" style="width: 104px" onclick={() => setSort("memory")}>
              Память
              {#if sortKey === "memory"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable num" style="width: 76px" onclick={() => setSort("gpuPct")}>
              GPU
              {#if sortKey === "gpuPct"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable" style="width: 152px" onclick={() => setSort("user")}>
              Пользователь
              {#if sortKey === "user"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable" style="width: 128px" onclick={() => setSort("priority")}>
              Состояние
              {#if sortKey === "priority"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
          </tr>
        </thead>
        <tbody>
          {#each rows as p (p.pid)}
            <tr
              class="clickable"
              class:selected={selectedPid === p.pid}
              onclick={() => (selectedPid = p.pid)}
              ondblclick={() => {
                selectedPid = p.pid;
                drawerPid = p.pid;
              }}
              oncontextmenu={(e) => {
                e.preventDefault();
                selectedPid = p.pid;
                ctx = { x: e.clientX, y: e.clientY, proc: p };
              }}
            >
              <td>
                <div class="row" style="gap: 9px">
                  <Monogram name={p.name} path={p.path} size={22} />
                  <span class="p-name ellipsis" title={p.path ?? p.name}>{p.name}</span>
                  {#if p.elevated}
                    <span class="faint" title="Запущено от имени администратора"><Icon name="shield" size={13} /></span>
                  {/if}
                  <span class="faint mono p-pid">PID {p.pid}</span>
                </div>
              </td>
              <td class="num" style={heatStyle(p.cpuPct, "139,92,246", 0.42)}>
                <span class="cell-val">{pct(p.cpuPct)}</span>
              </td>
              <td class="num" style={heatStyle((p.memory / totalMem) * 100 * 2.2, "34,211,238", 0.42)}>
                <span class="cell-val">{bytes(p.memory)}</span>
              </td>
              <td class="num" class:ok-text={p.gpuPct >= 0.05}>
                {p.gpuPct >= 0.05 ? `${p.gpuPct.toFixed(0)}%` : "—"}
              </td>
              <td>
                <span class="ellipsis user-cell" title={p.user ?? ""}>{p.user ?? "—"}</span>
              </td>
              <td>
                {#if p.suspended}
                  <span class="chip chip-warn">Приостановлен</span>
                {:else}
                  <span class="chip"><span class="dot dot-ok"></span>Работает</span>
                {/if}
              </td>
            </tr>
          {:else}
            <tr>
              <td colspan="6">
                <div class="empty">
                  <Icon name="search" size={22} />
                  <div class="empty-title">Ничего не найдено</div>
                  <div class="empty-sub">Попробуйте изменить запрос или очистите поиск</div>
                </div>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>
</div>

{#if ctx}
  <ContextMenu x={ctx.x} y={ctx.y} items={ctxItems} onclose={() => (ctx = null)} />
{/if}

<ProcessDrawer
  pid={drawerPid}
  proc={drawerProc}
  onclose={() => (drawerPid = null)}
  onrequestkill={(pid, name, tree) => requestKill(pid, name, tree)}
/>

<Modal open={confirmState !== null} title={confirmState?.title ?? ""} onclose={() => !confirmBusy && (confirmState = null)}>
  <p style="margin: 6px 0 0; line-height: 1.55">{confirmState?.text}</p>
  {#snippet footer()}
    <button class="btn" disabled={confirmBusy} onclick={() => (confirmState = null)}>Отмена</button>
    <button
      class="btn {confirmState?.danger ? 'btn-danger' : 'btn-primary'}"
      disabled={confirmBusy}
      onclick={runConfirm}
    >
      {#if confirmBusy}<span class="spinner" style="width: 13px; height: 13px"></span>{/if}
      {confirmState?.okLabel ?? "ОК"}
    </button>
  {/snippet}
</Modal>

<style>
  .p-name {
    font-weight: 550;
    max-width: 340px;
  }
  .p-pid {
    flex: none;
  }
  .user-cell {
    display: inline-block;
    max-width: 148px;
    vertical-align: middle;
    font-size: 12.5px;
    color: var(--text-dim);
  }
  .cell-val {
    font-weight: 550;
    padding: 2px 4px;
  }
  :global(:root[data-density="compact"]) .p-name {
    max-width: 420px;
  }
</style>
