<script lang="ts">
  import { api, errText } from "$lib/api";
  import { sys } from "$lib/system.svelte";
  import type { ServiceInfo } from "$lib/types";
  import { startTypeLabel, serviceStateLabel } from "$lib/format";
  import { t } from "$lib/i18n.svelte";
  import { toast, toastError } from "$lib/toast.svelte";
  import Icon from "$lib/components/Icon.svelte";

  let services = $state<ServiceInfo[]>([]);
  let loading = $state(true);
  let error = $state("");
  let query = $state("");
  let filter = $state<"all" | "running" | "stopped">("all");
  let busy = $state<Record<string, boolean>>({});
  let fetchBusy = false;

  async function load() {
    if (fetchBusy) return;
    fetchBusy = true;
    try {
      services = await api.getServices();
      error = "";
    } catch (e) {
      error = errText(e);
    } finally {
      loading = false;
      fetchBusy = false;
    }
  }

  $effect(() => {
    void load();
    const id = setInterval(() => {
      if (!sys.paused) void load();
    }, 4000);
    return () => clearInterval(id);
  });

  let rows = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return services.filter((s) => {
      if (filter === "running" && s.state !== "running") return false;
      if (filter === "stopped" && s.state !== "stopped") return false;
      if (!q) return true;
      return s.displayName.toLowerCase().includes(q) || s.name.toLowerCase().includes(q) || (q === String(s.pid) && s.pid > 0);
    });
  });

  let runningCount = $derived(services.filter((s) => s.state === "running").length);

  async function act(s: ServiceInfo, action: "start" | "stop" | "restart") {
    busy[s.name] = true;
    busy = { ...busy };
    try {
      const msg = await api.serviceAction(s.name, action);
      toast("ok", msg);
      await load();
    } catch (e) {
      toastError(e);
    } finally {
      delete busy[s.name];
      busy = { ...busy };
    }
  }

  async function changeStartType(s: ServiceInfo, v: string) {
    const st = Number(v);
    busy[s.name] = true;
    busy = { ...busy };
    try {
      const msg = await api.serviceAction(s.name, "set_start_type", st);
      toast("ok", msg);
      await load();
    } catch (e) {
      toastError(e);
      await load();
    } finally {
      delete busy[s.name];
      busy = { ...busy };
    }
  }

  function stateClass(state: string): string {
    if (state === "running") return "dot-ok dot-pulse";
    if (state === "stopped") return "";
    return "dot-warn";
  }

  function startTypeValue(s: ServiceInfo): string {
    if (s.startType === "auto" || s.startType === "auto_delayed") return "2";
    if (s.startType === "manual") return "3";
    if (s.startType === "disabled") return "4";
    return "";
  }
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1 class="page-title">{t("services.title")}</h1>
      <div class="page-sub">
        <span>{t("services.sub", { n: services.length })}</span>
        <span class="faint">·</span>
        <span>{t("services.running_n", { n: runningCount })}</span>
        <span class="faint">·</span>
        <span>{t("services.shown", { n: rows.length })}</span>
      </div>
    </div>
    <div class="head-actions">
      <button class="btn btn-sm" onclick={load} disabled={loading}><Icon name="refresh" size={13} /> {t("common.refresh")}</button>
    </div>
  </div>

  {#if error}
    <div class="banner banner-err"><Icon name="alert" size={15} /><span>{error}</span></div>
  {/if}
  {#if sys.snapshot && !sys.snapshot.elevated}
    <div class="banner">
      <Icon name="shield" size={15} />
      <span>{t("services.admin_banner")}</span>
    </div>
  {/if}

  <div class="toolbar">
    <div class="input" style="flex: 1; max-width: 380px">
      <Icon name="search" size={15} />
      <input bind:value={query} placeholder={t("services.search_ph")} aria-label={t("services.search_aria")} />
      {#if query}
        <button class="clear-btn" onclick={() => (query = "")} aria-label={t("common.clear")}><Icon name="x" size={13} /></button>
      {/if}
    </div>
    <div class="seg">
      <button class:active={filter === "all"} onclick={() => (filter = "all")}>{t("services.filter.all")}</button>
      <button class:active={filter === "running"} onclick={() => (filter = "running")}>{t("services.filter.running")}</button>
      <button class:active={filter === "stopped"} onclick={() => (filter = "stopped")}>{t("services.filter.stopped")}</button>
    </div>
  </div>

  <div class="card" style="overflow: hidden">
    <div class="table-wrap">
      <table class="tp-table tbl-fixed">
        <thead>
          <tr>
            <th>{t("services.col.service")}</th>
            <th style="width: 138px">{t("services.col.state")}</th>
            <th style="width: 150px">{t("services.col.start")}</th>
            <th class="num" style="width: 64px">PID</th>
            <th style="width: 132px">{t("services.col.control")}</th>
          </tr>
        </thead>
        <tbody>
          {#each rows as s (s.name)}
            <tr class:stopped-row={s.state !== "running"}>
              <td>
                <div style="min-width: 0">
                  <div class="cell-ellipsis" style="font-weight: 550" title={s.displayName}>{s.displayName}</div>
                  <div class="mono faint cell-ellipsis" title={s.name}>{s.name}</div>
                </div>
              </td>
              <td>
                <span class="chip" class:chip-ok={s.state === "running"} class:chip-warn={s.state !== "running" && s.state !== "stopped"}>
                  <span class="dot {stateClass(s.state)}"></span>{serviceStateLabel(s.state)}
                </span>
              </td>
              <td>
                <select
                  class="tp-select"
                  value={startTypeValue(s)}
                  disabled={!!busy[s.name] || !startTypeValue(s)}
                  onchange={(e) => changeStartType(s, e.currentTarget.value)}
                  aria-label={t("services.start_aria", { name: s.displayName })}
                >
                  {#if !startTypeValue(s)}
                    <option value="">{startTypeLabel(s.startType)}</option>
                  {/if}
                  <option value="2">{startTypeLabel("auto")}</option>
                  <option value="3">{startTypeLabel("manual")}</option>
                  <option value="4">{startTypeLabel("disabled")}</option>
                </select>
              </td>
              <td class="num">{s.pid > 0 ? s.pid : "—"}</td>
              <td>
                <div class="row" style="gap: 5px">
                  {#if busy[s.name]}
                    <span class="spinner" style="width: 14px; height: 14px"></span>
                  {:else if s.state === "running"}
                    <button class="btn btn-sm btn-ghost" title={t("services.btn.stop_title")} onclick={() => act(s, "stop")}><Icon name="stop" size={13} /> {t("services.btn.stop")}</button>
                    <button class="btn btn-sm btn-ghost" title={t("services.btn.restart_title")} onclick={() => act(s, "restart")}><Icon name="restart" size={13} /></button>
                  {:else if s.state === "stopped"}
                    <button class="btn btn-sm btn-ghost" title={t("services.btn.start_title")} onclick={() => act(s, "start")}><Icon name="play" size={13} /> {t("services.btn.start")}</button>
                  {:else}
                    <span class="faint">…</span>
                  {/if}
                </div>
              </td>
            </tr>
          {:else}
            <tr>
              <td colspan="5">
                <div class="empty">
                  {#if loading}
                    <div class="spinner spinner-lg"></div>
                    <div class="empty-title">{t("services.loading")}</div>
                  {:else}
                    <Icon name="services" size={22} />
                    <div class="empty-title">{t("services.empty")}</div>
                    <div class="empty-sub">{t("services.empty_sub")}</div>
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

<style>
  .stopped-row td:first-child {
    opacity: 0.72;
  }
</style>
