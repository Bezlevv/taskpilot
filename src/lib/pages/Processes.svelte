<script lang="ts">
  import { sys } from "$lib/system.svelte";
  import { settings } from "$lib/settings.svelte";
  import type { ProcessView } from "$lib/settings.svelte";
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

  interface GroupAgg {
    key: string;
    name: string;
    members: ProcessInfo[];
    cpuPct: number;
    memory: number;
    diskBps: number;
    gpuPct: number;
    user: string;
    suspended: boolean;
  }

  type FlatRow =
    | { kind: "group"; key: string; group: GroupAgg; expanded: boolean }
    | {
        kind: "proc";
        key: string;
        proc: ProcessInfo;
        depth: number;
        hasChildren: boolean;
        expanded: boolean;
        inGroup: boolean;
      };

  type CtxState = { x: number; y: number; proc?: ProcessInfo; group?: GroupAgg };

  let query = $state("");
  let sortKey = $state<SortKey>("cpuPct");
  let sortDir = $state<1 | -1>(-1);
  let view = $state<ProcessView>(settings.processView);
  let selectedPid = $state<number | null>(null);
  let drawerPid = $state<number | null>(null);
  let ctx = $state<CtxState | null>(null);
  let collapsed = $state<Record<number, boolean>>({});
  let expandedGroups = $state<Record<string, boolean>>({});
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
  let q = $derived(query.trim().toLowerCase());

  let byPid = $derived.by(() => {
    const m = new Map<number, ProcessInfo>();
    for (const p of all) m.set(p.pid, p);
    return m;
  });

  function matchesProc(p: ProcessInfo, qq: string): boolean {
    if (!qq) return true;
    return (
      p.name.toLowerCase().includes(qq) ||
      String(p.pid).includes(qq) ||
      (p.user ?? "").toLowerCase().includes(qq)
    );
  }

  function setView(v: ProcessView) {
    view = v;
    settings.processView = v;
    ctx = null;
  }

  function compareProcs(a: ProcessInfo, b: ProcessInfo): number {
    const dir = sortDir;
    const k = sortKey;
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
  }

  function compareSiblings(a: ProcessInfo, b: ProcessInfo): number {
    const c = a.name.localeCompare(b.name, "ru", { sensitivity: "base" });
    return c || a.pid - b.pid;
  }

  let groups = $derived.by<GroupAgg[]>(() => {
    const qq = q;
    type Agg = GroupAgg & { users: Set<string> };
    const map = new Map<string, Agg>();
    for (const p of all) {
      if (!matchesProc(p, qq)) continue;
      const key = p.name.toLowerCase();
      let g = map.get(key);
      if (!g) {
        g = {
          key,
          name: p.name,
          members: [],
          cpuPct: 0,
          memory: 0,
          diskBps: 0,
          gpuPct: 0,
          user: "",
          suspended: true,
          users: new Set<string>(),
        };
        map.set(key, g);
      }
      g.members.push(p);
      g.cpuPct += p.cpuPct;
      g.memory += p.memory;
      g.diskBps += p.diskBps;
      g.gpuPct += p.gpuPct;
      if (p.user) g.users.add(p.user);
      if (!p.suspended) g.suspended = false;
    }
    const arr: GroupAgg[] = [];
    for (const g of map.values()) {
      g.cpuPct = Math.min(100, g.cpuPct);
      g.gpuPct = Math.min(100, g.gpuPct);
      g.user = g.users.size === 1 ? [...g.users][0] : "";
      g.members.sort((a, b) => b.cpuPct - a.cpuPct || b.memory - a.memory || a.pid - b.pid);
      arr.push(g);
    }
    const dir = sortDir;
    const k = sortKey;
    arr.sort((a, b) => {
      let cmp = 0;
      if (k === "cpuPct") cmp = a.cpuPct - b.cpuPct;
      else if (k === "memory") cmp = a.memory - b.memory;
      else if (k === "diskBps") cmp = a.diskBps - b.diskBps;
      else if (k === "gpuPct") cmp = a.gpuPct - b.gpuPct;
      else if (k === "user") cmp = a.user.localeCompare(b.user);
      else cmp = a.name.localeCompare(b.name, "ru", { sensitivity: "base" });
      if (cmp === 0) cmp = a.name.localeCompare(b.name);
      return cmp * dir;
    });
    return arr;
  });

  let flatRows = $derived.by<FlatRow[]>(() => {
    if (view === "groups") {
      const out: FlatRow[] = [];
      for (const g of groups) {
        const ex = !!expandedGroups[g.key];
        out.push({ kind: "group", key: `g:${g.key}`, group: g, expanded: ex });
        if (ex) {
          for (const m of g.members) {
            out.push({
              kind: "proc",
              key: `p:${m.pid}`,
              proc: m,
              depth: 1,
              hasChildren: false,
              expanded: false,
              inGroup: true,
            });
          }
        }
      }
      return out;
    }

    if (view === "list") {
      const filtered = q ? all.filter((p) => matchesProc(p, q)) : all;
      return [...filtered]
        .sort(compareProcs)
        .map((p) => ({
          kind: "proc",
          key: `p:${p.pid}`,
          proc: p,
          depth: 0,
          hasChildren: false,
          expanded: false,
          inGroup: false,
        }));
    }

    // Tree view: parent-child hierarchy with stable sibling ordering by name.
    const children = new Map<number, ProcessInfo[]>();
    const roots: ProcessInfo[] = [];
    const pidSet = new Set(all.map((p) => p.pid));
    for (const p of all) {
      const par = p.parentPid;
      if (par === p.pid || par === 0 || !pidSet.has(par)) {
        roots.push(p);
        continue;
      }
      // Break cycles so PID reuse can never produce an infinite hierarchy.
      let cur = par;
      let cyclic = false;
      const seen = new Set<number>([p.pid]);
      for (let steps = 0; steps < 512; steps++) {
        if (seen.has(cur)) {
          cyclic = true;
          break;
        }
        seen.add(cur);
        const pp = byPid.get(cur);
        if (!pp) break;
        if (pp.parentPid === 0 || pp.parentPid === pp.pid || !pidSet.has(pp.parentPid)) break;
        cur = pp.parentPid;
      }
      if (cyclic) {
        roots.push(p);
        continue;
      }
      let arr = children.get(par);
      if (!arr) {
        arr = [];
        children.set(par, arr);
      }
      arr.push(p);
    }
    for (const arr of children.values()) arr.sort(compareSiblings);
    roots.sort(compareSiblings);

    let keep: Set<number> | null = null;
    if (q) {
      const kept = new Set<number>();
      const mark = (p: ProcessInfo): boolean => {
        let any = matchesProc(p, q);
        const kids = children.get(p.pid);
        if (kids) {
          for (const k of kids) {
            if (mark(k)) any = true;
          }
        }
        if (any) kept.add(p.pid);
        return any;
      };
      for (const r of roots) mark(r);
      keep = kept;
    }

    const out: FlatRow[] = [];
    const walk = (p: ProcessInfo, depth: number) => {
      if (keep && !keep.has(p.pid)) return;
      const kids = (children.get(p.pid) ?? []).filter((k) => !keep || keep.has(k.pid));
      const hasChildren = kids.length > 0;
      const expanded = keep ? true : !collapsed[p.pid];
      out.push({
        kind: "proc",
        key: `p:${p.pid}`,
        proc: p,
        depth,
        hasChildren,
        expanded,
        inGroup: false,
      });
      if (hasChildren && expanded) {
        for (const k of kids) walk(k, depth + 1);
      }
    };
    for (const r of roots) walk(r, 0);
    return out;
  });

  let shownCount = $derived(view === "groups" ? groups.length : flatRows.length);
  let selectedProc = $derived(selectedPid === null ? null : (all.find((p) => p.pid === selectedPid) ?? null));
  let drawerProc = $derived(drawerPid === null ? null : (all.find((p) => p.pid === drawerPid) ?? null));

  function setSort(k: SortKey) {
    if (sortKey === k) {
      sortDir = sortDir === 1 ? -1 : 1;
    } else {
      sortKey = k;
      sortDir = k === "name" || k === "user" || k === "priority" ? 1 : -1;
    }
  }

  function toggleCollapse(pid: number) {
    collapsed = { ...collapsed, [pid]: !collapsed[pid] };
  }

  function toggleGroup(key: string) {
    expandedGroups = { ...expandedGroups, [key]: !expandedGroups[key] };
  }

  function expandAll() {
    collapsed = {};
  }

  function collapseAll() {
    const parents: Record<number, boolean> = {};
    const pidSet = new Set(all.map((p) => p.pid));
    for (const p of all) {
      if (p.parentPid !== p.pid && p.parentPid !== 0 && pidSet.has(p.parentPid)) {
        parents[p.parentPid] = true;
      }
    }
    collapsed = parents;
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
    const text = tree ? t("confirm.kill_tree_text", { name, pid }) : t("confirm.kill_text", { name, pid });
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

  async function killGroupNow(g: GroupAgg) {
    let killed = 0;
    let firstErr: unknown = null;
    for (const m of g.members) {
      try {
        await api.killProcess(m.pid, false);
        killed++;
      } catch (e) {
        if (!firstErr) firstErr = e;
      }
    }
    if (killed > 0) {
      toast("ok", t("toast.group_kill_done", { n: killed }));
      if (selectedPid !== null && g.members.some((m) => m.pid === selectedPid)) selectedPid = null;
      if (drawerPid !== null && g.members.some((m) => m.pid === drawerPid)) drawerPid = null;
    }
    if (firstErr) toastError(firstErr);
  }

  function requestKillGroup(g: GroupAgg) {
    const text = t("confirm.group_kill_text", { name: g.name, n: g.members.length });
    if (!settings.confirmKill) {
      void killGroupNow(g);
      return;
    }
    confirmState = {
      title: t("confirm.group_kill_title"),
      text,
      okLabel: t("confirm.kill_group_ok"),
      danger: true,
      action: () => killGroupNow(g),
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
    const p = ctx?.proc;
    if (!p) return [];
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

  let groupCtxItems = $derived.by((): CtxItem[] => {
    if (!ctx?.group) return [];
    const g = ctx.group;
    return [
      {
        label: t("ctx.kill_group", { n: g.members.length }),
        icon: "trash",
        danger: true,
        action: () => requestKillGroup(g),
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
        <span>{t("processes.shown")} <b class="num" style="color: var(--text)">{shownCount}</b></span>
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
    <div class="input" style="flex: 1 1 220px; max-width: 330px; min-width: 200px">
      <Icon name="search" size={15} />
      <input bind:this={searchEl} bind:value={query} placeholder={t("processes.search_ph")} aria-label={t("processes.search_aria")} />
      {#if query}
        <button class="clear-btn" onclick={() => (query = "")} aria-label={t("common.clear")}>
          <Icon name="x" size={13} />
        </button>
      {/if}
    </div>
    <div class="seg" role="group" aria-label={t("processes.view")}>
      <button class:active={view === "list"} onclick={() => setView("list")}>{t("view.list")}</button>
      <button class:active={view === "tree"} onclick={() => setView("tree")}>{t("view.tree")}</button>
      <button class:active={view === "groups"} onclick={() => setView("groups")}>{t("view.groups")}</button>
    </div>
    {#if view === "tree"}
      <button class="btn btn-sm btn-ghost" onclick={expandAll}>{t("tree.expand_all")}</button>
      <button class="btn btn-sm btn-ghost" onclick={collapseAll}>{t("tree.collapse_all")}</button>
    {/if}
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
      <table class="tp-table tbl-fixed proc-table">
        <thead>
          <tr>
            <th class="sortable" onclick={() => setSort("name")}>
              {t("processes.col.process")}
              {#if sortKey === "name"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable num" style="width: 72px" onclick={() => setSort("cpuPct")}>
              {t("common.cpu")}
              {#if sortKey === "cpuPct"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable num" style="width: 88px" onclick={() => setSort("memory")}>
              {t("common.memory")}
              {#if sortKey === "memory"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable num" style="width: 84px" onclick={() => setSort("diskBps")}>
              {t("processes.col.disk")}
              {#if sortKey === "diskBps"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable num" style="width: 54px" onclick={() => setSort("gpuPct")}>
              GPU
              {#if sortKey === "gpuPct"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable" style="width: 112px" onclick={() => setSort("user")}>
              {t("processes.col.user")}
              {#if sortKey === "user"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable" style="width: 112px" onclick={() => setSort("priority")}>
              {t("processes.col.state")}
              {#if sortKey === "priority"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
          </tr>
        </thead>
        <tbody>
          {#each flatRows as row (row.key)}
            {#if row.kind === "group"}
              <tr
                class="group-row"
                onclick={() => toggleGroup(row.group.key)}
                oncontextmenu={(e) => {
                  e.preventDefault();
                  ctx = { x: e.clientX, y: e.clientY, group: row.group };
                }}
              >
                <td>
                  <div class="row" style="gap: 8px">
                    <button
                      class="tgl"
                      onclick={(e) => {
                        e.stopPropagation();
                        toggleGroup(row.group.key);
                      }}
                      aria-label={t("tree.toggle")}
                    >
                      <Icon name={row.expanded ? "chevron-down" : "chevron-right"} size={13} />
                    </button>
                    <Monogram name={row.group.name} path={row.group.members[0]?.path ?? null} size={22} />
                    <span class="p-name ellipsis" title={row.group.name}>{row.group.name}</span>
                    <span class="chip">×{row.group.members.length}</span>
                  </div>
                </td>
                <td class="num" style={heatStyle(row.group.cpuPct, "139,92,246", 0.42)}>
                  <span class="cell-val">{pct(row.group.cpuPct)}</span>
                </td>
                <td class="num" style={heatStyle((row.group.memory / totalMem) * 100 * 2.2, "34,211,238", 0.42)}>
                  <span class="cell-val">{bytes(row.group.memory)}</span>
                </td>
                <td class="num" class:ok-text={row.group.diskBps >= 1024}>
                  {row.group.diskBps >= 1024 ? rate(row.group.diskBps) : "—"}
                </td>
                <td class="num" class:ok-text={row.group.gpuPct >= 0.05}>
                  {row.group.gpuPct >= 0.05 ? `${row.group.gpuPct.toFixed(0)}%` : "—"}
                </td>
                <td>
                  <span class="ellipsis user-cell" title={row.group.user}>{row.group.user || "—"}</span>
                </td>
                <td>
                  {#if row.group.suspended}
                    <span class="chip chip-warn">{t("processes.suspended")}</span>
                  {:else}
                    <span class="chip"><span class="dot dot-ok"></span>{t("processes.running")}</span>
                  {/if}
                </td>
              </tr>
            {:else}
              <tr
                class="clickable"
                class:selected={selectedPid === row.proc.pid}
                class:member-row={row.inGroup}
                onclick={() => (selectedPid = row.proc.pid)}
                ondblclick={() => {
                  selectedPid = row.proc.pid;
                  drawerPid = row.proc.pid;
                }}
                oncontextmenu={(e) => {
                  e.preventDefault();
                  selectedPid = row.proc.pid;
                  ctx = { x: e.clientX, y: e.clientY, proc: row.proc };
                }}
              >
                <td>
                  <div class="row" style="gap: 8px; padding-left: {row.depth * 16}px">
                    {#if row.hasChildren}
                      <button
                        class="tgl"
                        onclick={(e) => {
                          e.stopPropagation();
                          toggleCollapse(row.proc.pid);
                        }}
                        aria-label={t("tree.toggle")}
                      >
                        <Icon name={row.expanded ? "chevron-down" : "chevron-right"} size={13} />
                      </button>
                    {:else}
                      <span class="tgl-sp"></span>
                    {/if}
                    <Monogram name={row.proc.name} path={row.proc.path} size={22} />
                    <span class="p-name ellipsis" title={row.proc.path ?? row.proc.name}>{row.proc.name}</span>
                    {#if row.proc.elevated}
                      <span class="faint" title={t("processes.elevated_title")}><Icon name="shield" size={13} /></span>
                    {/if}
                    <span class="faint mono p-pid">PID {row.proc.pid}</span>
                  </div>
                </td>
                <td class="num" style={heatStyle(row.proc.cpuPct, "139,92,246", 0.42)}>
                  <span class="cell-val">{pct(row.proc.cpuPct)}</span>
                </td>
                <td class="num" style={heatStyle((row.proc.memory / totalMem) * 100 * 2.2, "34,211,238", 0.42)}>
                  <span class="cell-val">{bytes(row.proc.memory)}</span>
                </td>
                <td class="num" class:ok-text={row.proc.diskBps >= 1024}>
                  {row.proc.diskBps >= 1024 ? rate(row.proc.diskBps) : "—"}
                </td>
                <td class="num" class:ok-text={row.proc.gpuPct >= 0.05}>
                  {row.proc.gpuPct >= 0.05 ? `${row.proc.gpuPct.toFixed(0)}%` : "—"}
                </td>
                <td>
                  <span class="ellipsis user-cell" title={row.proc.user ?? ""}>{row.proc.user ?? "—"}</span>
                </td>
                <td>
                  {#if row.proc.suspended}
                    <span class="chip chip-warn">{t("processes.suspended")}</span>
                  {:else}
                    <span class="chip"><span class="dot dot-ok"></span>{t("processes.running")}</span>
                  {/if}
                </td>
              </tr>
            {/if}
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
  <ContextMenu x={ctx.x} y={ctx.y} items={ctx.group ? groupCtxItems : ctxItems} onclose={() => (ctx = null)} />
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
    flex: 0 1 auto;
  }
  .p-pid {
    flex: none;
    font-size: 11px;
  }
  .proc-table th,
  .proc-table td {
    padding-left: 8px;
    padding-right: 8px;
  }
  .proc-table td {
    overflow: hidden;
  }
  .proc-table td > .row {
    min-width: 0;
  }
  .group-row .chip {
    flex: none;
  }
  .user-cell {
    display: block;
    width: 100%;
    vertical-align: middle;
    font-size: 12.5px;
    color: var(--text-dim);
  }
  .cell-val {
    font-weight: 550;
    padding: 2px 4px;
  }
  .tgl {
    width: 22px;
    height: 22px;
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
    padding: 0;
    transition:
      background var(--t-fast),
      color var(--t-fast);
  }
  .tgl:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .tgl-sp {
    width: 22px;
    flex: none;
  }
  .group-row {
    background: color-mix(in srgb, var(--accent) 5%, transparent);
    cursor: pointer;
  }
  .group-row:hover {
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }
  .member-row td {
    background: color-mix(in srgb, var(--bg-soft) 45%, transparent);
  }
</style>
