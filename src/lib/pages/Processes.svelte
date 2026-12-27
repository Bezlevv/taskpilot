<script lang="ts">
  import { sys } from "$lib/system.svelte";
  import { settings } from "$lib/settings.svelte";
  import { api, errText } from "$lib/api";
  import type { ProcessInfo } from "$lib/types";
  import { bytes, dateTime, heatStyle, locale, pct, rate } from "$lib/format";
  import { t } from "$lib/i18n.svelte";
  import { toast, toastError } from "$lib/toast.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Monogram from "$lib/components/Monogram.svelte";
  import ContextMenu, { type CtxItem } from "$lib/components/ContextMenu.svelte";
  import Modal from "$lib/components/Modal.svelte";
  import ProcessDrawer from "$lib/components/ProcessDrawer.svelte";

  type SortKey = "name" | "cpuPct" | "memory" | "diskBps" | "gpuPct" | "user" | "priority" | "startTimeMs" | "pid";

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
      ? t("confirm.kill_tree_text", { name, pid })
      : t("confirm.kill_text", { name, pid });
    if (!settings.confirmKill) {
      void killNow(pid, tree);
      return;
    }
    confirmState = {
      title: tree ? t("confirm.kill_tree_title") : t("confirm.kill_title"),
      text,
      okLabel: t("confirm.terminate"),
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
      toast("ok", want ? t("toast.process_suspended") : t("toast.process_resumed"));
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
      { label: t("ctx.kill"), icon: "stop", danger: true, action: () => requestKill(p.pid, p.name, false) },
      {
        label: t("ctx.kill_tree"),
        icon: "trash",
        danger: true,
        action: () => requestKill(p.pid, p.name, true),
      },
      { sep: true },
      {
        label: p.suspended ? t("ctx.resume") : t("ctx.suspend"),
        icon: p.suspended ? "play" : "pause",
        action: () => toggleSuspend(p),
      },
      { sep: true },
      {
        label: t("ctx.open_location"),
        icon: "folder",
        disabled: !p.path,
        action: () => openLocation(p.path),
      },
      {
        label: t("ctx.properties"),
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
      <h1 class="page-title">{t("processes.title")}</h1>
      <div class="page-sub">
        <span>{t("processes.total")} <b class="num" style="color: var(--text)">{all.length}</b></span>
        <span class="faint">·</span>
        <span>{t("processes.shown")} <b class="num" style="color: var(--text)">{rows.length}</b></span>
        {#if snap?.elevated}
          <span class="chip chip-warn"><Icon name="shield" size={11} /> {t("processes.admin")}</span>
        {/if}
      </div>
    </div>
    <div class="head-actions">
      <button class="btn btn-sm" class:btn-primary={sys.paused} onclick={() => (sys.paused = !sys.paused)}>
        <Icon name={sys.paused ? "play" : "pause"} size={13} />
        {sys.paused ? t("common.resume") : t("common.pause")}
      </button>
      <button
        class="btn btn-sm btn-danger-ghost"
        disabled={!selectedProc}
        onclick={() => selectedProc && requestKill(selectedProc.pid, selectedProc.name, false)}
      >
        <Icon name="stop" size={13} /> {t("processes.kill")}
      </button>
      <button
        class="btn btn-sm"
        disabled={!selectedProc}
        onclick={() => selectedProc && (drawerPid = selectedProc.pid)}
      >
        <Icon name="info" size={13} /> {t("processes.props")}
      </button>
    </div>
  </div>

  <div class="toolbar">
    <div class="input" style="flex: 1; max-width: 420px">
      <Icon name="search" size={15} />
      <input bind:this={searchEl} bind:value={query} placeholder={t("processes.search_ph")} aria-label={t("processes.search_aria")} />
      {#if query}
        <button class="clear-btn" onclick={() => (query = "")} aria-label={t("common.clear")}>
          <Icon name="x" size={13} />
        </button>
      {/if}
    </div>
    <span class="faint" style="font-size: 12px">
      <span class="kbd">Ctrl</span> + <span class="kbd">F</span> — {t("processes.hint_f")}
    </span>
    <span class="spacer"></span>
    {#if snap}
      <span class="faint num" style="font-size: 12px">{t("processes.updated", { time: new Date(snap.timestampMs).toLocaleTimeString(locale()) })}</span>
    {/if}
  </div>

  <div class="card" style="overflow: hidden">
    <div class="table-wrap">
      <table class="tp-table">
        <thead>
          <tr>
            <th class="sortable" onclick={() => setSort("name")}>
              {t("processes.col.process")}
              {#if sortKey === "name"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable num" style="width: 86px" onclick={() => setSort("cpuPct")}>
              {t("common.cpu")}
              {#if sortKey === "cpuPct"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable num" style="width: 104px" onclick={() => setSort("memory")}>
              {t("common.memory")}
              {#if sortKey === "memory"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable num" style="width: 98px" onclick={() => setSort("diskBps")}>
              {t("processes.col.disk")}
              {#if sortKey === "diskBps"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable num" style="width: 76px" onclick={() => setSort("gpuPct")}>
              GPU
              {#if sortKey === "gpuPct"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable" style="width: 152px" onclick={() => setSort("user")}>
              {t("processes.col.user")}
              {#if sortKey === "user"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable" style="width: 128px" onclick={() => setSort("priority")}>
              {t("processes.col.state")}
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
                    <span class="faint" title={t("processes.elevated_title")}><Icon name="shield" size={13} /></span>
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
              <td class="num" class:ok-text={p.diskBps >= 1024}>
                {p.diskBps >= 1024 ? rate(p.diskBps) : "—"}
              </td>
              <td class="num" class:ok-text={p.gpuPct >= 0.05}>
                {p.gpuPct >= 0.05 ? `${p.gpuPct.toFixed(0)}%` : "—"}
              </td>
              <td>
                <span class="ellipsis user-cell" title={p.user ?? ""}>{p.user ?? "—"}</span>
              </td>
              <td>
                {#if p.suspended}
                  <span class="chip chip-warn">{t("processes.suspended")}</span>
                {:else}
                  <span class="chip"><span class="dot dot-ok"></span>{t("processes.running")}</span>
                {/if}
              </td>
            </tr>
          {:else}
            <tr>
              <td colspan="7">
                <div class="empty">
                  <Icon name="search" size={22} />
                  <div class="empty-title">{t("processes.empty_title")}</div>
                  <div class="empty-sub">{t("processes.empty_sub")}</div>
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
    <button class="btn" disabled={confirmBusy} onclick={() => (confirmState = null)}>{t("common.cancel")}</button>
    <button
      class="btn {confirmState?.danger ? 'btn-danger' : 'btn-primary'}"
      disabled={confirmBusy}
      onclick={runConfirm}
    >
      {#if confirmBusy}<span class="spinner" style="width: 13px; height: 13px"></span>{/if}
      {confirmState?.okLabel ?? "OK"}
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
