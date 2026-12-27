<script lang="ts">
  import { api, errText } from "$lib/api";
  import { sys } from "$lib/system.svelte";
  import type { ConnectionInfo } from "$lib/types";
  import { tcpStateLabel, locale } from "$lib/format";
  import { t } from "$lib/i18n.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Monogram from "$lib/components/Monogram.svelte";

  let list = $state<ConnectionInfo[]>([]);
  let loading = $state(true);
  let error = $state("");
  let updatedAt = $state(0);
  let query = $state("");
  let proto = $state<"all" | "TCP" | "UDP">("all");
  let activeOnly = $state(false);

  let busy = false;
  async function load() {
    if (busy) return;
    busy = true;
    try {
      list = await api.getConnections();
      updatedAt = Date.now();
      error = "";
    } catch (e) {
      error = errText(e);
    } finally {
      loading = false;
      busy = false;
    }
  }

  $effect(() => {
    void load();
    const id = setInterval(() => {
      if (!sys.paused) void load();
    }, 2000);
    return () => clearInterval(id);
  });

  let rows = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return list.filter((c) => {
      if (proto !== "all" && c.protocol !== proto) return false;
      if (activeOnly && c.state !== "established" && c.state !== "listen") return false;
      if (!q) return true;
      return (
        (c.processName ?? "").toLowerCase().includes(q) ||
        String(c.pid).includes(q) ||
        c.localAddr.toLowerCase().includes(q) ||
        (c.remoteAddr ?? "").toLowerCase().includes(q)
      );
    });
  });

  let tcpCount = $derived(list.filter((c) => c.protocol === "TCP").length);
  let udpCount = $derived(list.length - tcpCount);
  let listenCount = $derived(list.filter((c) => c.state === "listen").length);

  function procPath(pid: number) {
    return sys.snapshot?.processes.find((p) => p.pid === pid)?.path ?? null;
  }

  function stateChipClass(state: string | null): string {
    if (state === "established") return "chip-ok";
    if (state === "listen") return "chip-accent";
    if (state === "close_wait" || state === "syn_sent") return "chip-warn";
    return "";
  }
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1 class="page-title">{t("net.title")}</h1>
      <div class="page-sub">
        <span>{t("net.count", { n: list.length })}</span>
        <span class="faint">·</span>
        <span class="num">{t("net.summary", { t: tcpCount, u: udpCount, l: listenCount })}</span>
        {#if updatedAt}
          <span class="faint">·</span>
          <span>{t("net.updated", { t: new Date(updatedAt).toLocaleTimeString(locale()) })}</span>
        {/if}
      </div>
    </div>
    <div class="head-actions">
      <button class="btn btn-sm" onclick={load} disabled={loading}>
        <Icon name="refresh" size={13} /> {t("common.refresh")}
      </button>
    </div>
  </div>

  {#if error}
    <div class="banner banner-err"><Icon name="alert" size={15} /><span>{error}</span></div>
  {/if}

  <div class="toolbar">
    <div class="input" style="flex: 1; max-width: 380px">
      <Icon name="search" size={15} />
      <input bind:value={query} placeholder={t("net.search_ph")} aria-label={t("net.search_aria")} />
      {#if query}
        <button class="clear-btn" onclick={() => (query = "")} aria-label={t("common.clear")}><Icon name="x" size={13} /></button>
      {/if}
    </div>
    <div class="seg">
      <button class:active={proto === "all"} onclick={() => (proto = "all")}>{t("net.filter.all")}</button>
      <button class:active={proto === "TCP"} onclick={() => (proto = "TCP")}>TCP</button>
      <button class:active={proto === "UDP"} onclick={() => (proto = "UDP")}>UDP</button>
    </div>
    <button class="btn btn-sm" class:btn-primary={activeOnly} onclick={() => (activeOnly = !activeOnly)}>
      {t("net.filter.active")}
    </button>
  </div>

  <div class="card" style="overflow: hidden">
    <div class="table-wrap">
      <table class="tp-table tbl-fixed">
        <thead>
          <tr>
            <th style="width: 292px">{t("net.col.process")}</th>
            <th style="width: 92px">{t("net.col.proto")}</th>
            <th style="width: 22%">{t("net.col.local")}</th>
            <th>{t("net.col.remote")}</th>
            <th style="width: 164px">{t("net.col.state")}</th>
          </tr>
        </thead>
        <tbody>
          {#each rows as c, idx (`${c.protocol}|${c.ipVersion}|${c.localAddr}|${c.remoteAddr ?? ""}|${c.pid}|${c.state ?? ""}|${idx}`)}
            <tr>
              <td>
                <div class="row" style="gap: 8px">
                  <Monogram name={c.processName ?? `PID ${c.pid}`} path={procPath(c.pid)} size={20} />
                  <span class="ellipsis" style="font-weight: 550; flex: 1; min-width: 0" title={c.processName ?? ""}>{c.processName ?? t("net.unknown_proc")}</span>
                  <span class="faint mono" style="flex: none">PID {c.pid}</span>
                </div>
              </td>
              <td>
                <span class="chip" class:chip-accent={c.protocol === "TCP"} class:chip-net={c.protocol === "UDP"}>
                  {c.protocol}{c.ipVersion === 6 ? " · IPv6" : ""}
                </span>
              </td>
              <td>
                <span class="mono cell-ellipsis" style="color: var(--text-dim)" title={c.localAddr}>{c.localAddr}</span>
              </td>
              <td>
                <span class="mono cell-ellipsis" style="color: var(--text-dim)" title={c.remoteAddr ?? ""}>{c.remoteAddr ?? "—"}</span>
              </td>
              <td>
                {#if c.state}
                  <span class="chip {stateChipClass(c.state)}">{tcpStateLabel(c.state)}</span>
                {:else}
                  <span class="faint">—</span>
                {/if}
              </td>
            </tr>
          {:else}
            <tr>
              <td colspan="5">
                <div class="empty">
                  {#if loading}
                    <div class="spinner spinner-lg"></div>
                    <div class="empty-title">{t("net.loading")}</div>
                  {:else}
                    <Icon name="network" size={22} />
                    <div class="empty-title">{t("net.empty_title")}</div>
                    <div class="empty-sub">{t("net.empty_sub")}</div>
                  {/if}
                </div>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>
</div>
