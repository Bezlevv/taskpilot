<script lang="ts">
  import { untrack } from "svelte";
  import { fade, fly } from "svelte/transition";
  import { api, errText } from "$lib/api";
  import { sys } from "$lib/system.svelte";
  import type { ProcessDetails, ProcessInfo } from "$lib/types";
  import { bytes, cpuTime, dateTime, int, pct, priorityLabel, PRIORITY_KEYS } from "$lib/format";
  import { t } from "$lib/i18n.svelte";
  import { toast, toastError } from "$lib/toast.svelte";
  import Icon from "./Icon.svelte";
  import Monogram from "./Monogram.svelte";
  import Toggle from "./Toggle.svelte";

  let {
    pid,
    proc = null,
    onclose,
    onrequestkill,
  }: {
    pid: number | null;
    proc?: ProcessInfo | null;
    onclose: () => void;
    onrequestkill: (pid: number, name: string, tree: boolean) => void;
  } = $props();

  let details = $state<ProcessDetails | null>(null);
  let error = $state("");
  let loading = $state(false);
  let gone = $state(false);
  let priority = $state("");
  let suspending = $state(false);
  let reqId = 0;

  let ecoBusy = $state(false);
  let ecoKey = $state(0);
  let affinitySel = $state<number[]>([]);
  let affinityBusy = $state(false);
  let logicalCores = $derived(sys.snapshot?.system.logicalCores ?? 0);

  $effect(() => {
    const a = details?.affinityCores;
    affinitySel = a ? [...a] : [];
  });

  let live = $derived(proc && pid !== null && proc.pid === pid ? proc : null);
  let name = $derived(live?.name ?? details?.name ?? t("common.process"));
  let iconPath = $derived(live?.path ?? details?.path ?? null);
  let suspended = $derived(live?.suspended ?? false);

  $effect(() => {
    const cur = pid;
    const stamp = sys.snapshot?.timestampMs ?? 0;
    void stamp;
    untrack(() => {
      if (cur === null) {
        reqId++;
        details = null;
        error = "";
        gone = false;
        loading = false;
        priority = "";
        return;
      }
      if (gone && details?.pid === cur) return;
      void load(cur);
    });
  });

  async function load(p: number) {
    const id = ++reqId;
    if (!details || details.pid !== p) {
      loading = true;
      error = "";
      gone = false;
      details = null;
    }
    try {
      const d = await api.getProcessDetails(p);
      if (id !== reqId) return;
      details = d;
      priority = d.priority;
      error = "";
      gone = false;
    } catch (e) {
      if (id !== reqId) return;
      error = errText(e);
      if (/не найден|not found/i.test(error)) gone = true;
    } finally {
      if (id === reqId) loading = false;
    }
  }

  async function changePriority(v: string) {
    if (pid === null) return;
    try {
      await api.setPriority(pid, v);
      priority = v;
      toast("ok", t("toast.priority_changed", { p: priorityLabel(v) }));
    } catch (e) {
      toastError(e);
      priority = details?.priority ?? priority;
    }
  }

  async function toggleSuspend() {
    if (pid === null) return;
    suspending = true;
    const want = !suspended;
    try {
      await api.suspendProcess(pid, want);
      toast("ok", want ? t("toast.process_suspended") : t("toast.process_resumed"));
    } catch (e) {
      toastError(e);
    } finally {
      suspending = false;
    }
  }

  async function setEco(v: boolean) {
    if (pid === null) return;
    ecoBusy = true;
    try {
      await api.setEcoqos(pid, v);
      toast("ok", v ? t("toast.ecoqos_on") : t("toast.ecoqos_off"));
      void load(pid);
    } catch (e) {
      toastError(e);
    } finally {
      ecoBusy = false;
      ecoKey++;
    }
  }

  async function applyAffinity(next: number[]) {
    if (pid === null) return;
    affinityBusy = true;
    try {
      await api.setAffinity(pid, next);
      affinitySel = [...next];
      toast("ok", t("toast.affinity_changed"));
      void load(pid);
    } catch (e) {
      toastError(e);
    } finally {
      affinityBusy = false;
    }
  }

  function toggleCore(core: number) {
    const cur = new Set(affinitySel);
    if (cur.has(core)) cur.delete(core);
    else cur.add(core);
    if (cur.size === 0) {
      toast("err", t("drawer.affinity_last"));
      return;
    }
    void applyAffinity([...cur].sort((a, b) => a - b));
  }

  function allCores() {
    if (logicalCores <= 0) return;
    void applyAffinity(Array.from({ length: logicalCores }, (_, i) => i));
  }

  async function openLocation() {
    const p = details?.path ?? live?.path;
    if (!p) return;
    try {
      await api.openFileLocation(p);
    } catch (e) {
      toastError(e);
    }
  }

  async function copyCmd() {
    const text = details?.cmdline ?? details?.path ?? "";
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      toast("ok", t("toast.copied"));
    } catch {
      toast("err", t("toast.copy_failed"));
    }
  }
</script>

{#if pid !== null}
  <div class="drawer-backdrop" transition:fade={{ duration: 150 }} onclick={onclose} role="presentation"></div>
  <aside class="drawer" transition:fly={{ x: 48, duration: 220 }} aria-label={t("drawer.aria")}>
    <div class="drawer-head">
      <Monogram name={name} path={iconPath} size={40} />
      <div style="min-width: 0; flex: 1">
        <div class="drawer-name ellipsis" title={name}>{name}</div>
        <div class="faint mono">PID {pid}{details ? ` · ${details.arch}` : ""}</div>
      </div>
      <button class="btn btn-ghost btn-icon" onclick={onclose} aria-label={t("common.close")}>
        <Icon name="x" size={16} />
      </button>
    </div>

    <div class="drawer-actions">
      <button
        class="btn btn-danger-ghost btn-sm"
        disabled={gone}
        onclick={() => onrequestkill(pid, name, false)}
      >
        <Icon name="stop" size={13} /> {t("drawer.terminate")}
      </button>
      <button class="btn btn-sm" disabled={gone || suspending} onclick={toggleSuspend}>
        <Icon name={suspended ? "play" : "pause"} size={13} />
        {suspended ? t("drawer.resume") : t("drawer.suspend")}
      </button>
      <button class="btn btn-sm" disabled={!iconPath} onclick={openLocation}>
        <Icon name="folder" size={13} /> {t("drawer.folder")}
      </button>
    </div>

    {#if error}
      <div class="banner {gone ? 'banner-warn' : 'banner-err'}" style="margin: 0 0 10px">
        <Icon name="alert" size={15} />
        <span>{gone ? t("drawer.stale") : error}</span>
      </div>
    {/if}

    {#if loading && !details}
      <div class="empty"><div class="spinner spinner-lg"></div><div class="empty-sub">{t("drawer.loading")}</div></div>
    {:else if details}
      <div class="drawer-body" class:stale={gone}>
        <section>
          <div class="sec-title">{t("drawer.sec.main")}</div>
          <div class="kv"><span>{t("drawer.user")}</span><b class="ellipsis" title={details.user ?? ""}>{details.user ?? "—"}</b></div>
          <div class="kv">
            <span>{t("drawer.rights")}</span>
            <b>
              {#if details.elevated === true}
                <span class="chip chip-warn"><Icon name="shield" size={11} /> {t("drawer.admin")}</span>
              {:else if details.elevated === false}
                <span class="chip">{t("drawer.normal")}</span>
              {:else}
                —
              {/if}
            </b>
          </div>
          <div class="kv">
            <span>{t("drawer.priority")}</span>
            <b>
              <select class="tp-select" bind:value={priority} onchange={(e) => changePriority(e.currentTarget.value)} disabled={pid === 0 || pid === 4}>
                {#each PRIORITY_KEYS as k (k)}
                  <option value={k}>{priorityLabel(k)}</option>
                {/each}
              </select>
            </b>
          </div>
          <div class="kv"><span>{t("drawer.started")}</span><b class="num">{dateTime(details.startTimeMs)}</b></div>
          <div class="kv"><span>{t("drawer.cpu_time")}</span><b class="num">{cpuTime(details.cpuTimeMs)}</b></div>
          <div class="kv"><span>{t("drawer.threads_handles")}</span><b class="num">{int(details.threads)} / {int(details.handles)}</b></div>
          <div class="kv"><span>{t("drawer.session_parent")}</span><b class="num">{details.sessionId} / {details.parentPid}</b></div>
          <div class="kv"><span>{t("drawer.load")}</span><b class="num">{pct(live?.cpuPct ?? 0)} / {pct(details.gpuPct)}</b></div>
          <div class="kv">
            <span class="row" style="gap: 5px">
              {t("drawer.ecoqos")}
              <span class="faint" title={t("drawer.ecoqos_desc")} style="display: inline-flex"><Icon name="info" size={13} /></span>
            </span>
            <b>
              {#key ecoKey}
                <Toggle
                  checked={details.ecoqosEnabled === true}
                  disabled={details.ecoqosEnabled === null || ecoBusy || gone}
                  label={t("drawer.ecoqos")}
                  onchange={setEco}
                />
              {/key}
            </b>
          </div>
        </section>

        <section>
          <div class="sec-title">{t("drawer.affinity")}</div>
          {#if details.affinityCores === null}
            <div class="faint" style="font-size: 12px">{t("drawer.affinity_unavail")}</div>
          {:else}
            <div class="aff-grid">
              {#each Array.from({ length: logicalCores }, (_, i) => i) as c (c)}
                <button
                  type="button"
                  class="aff-core"
                  class:on={affinitySel.includes(c)}
                  disabled={affinityBusy || gone}
                  aria-pressed={affinitySel.includes(c)}
                  title="CPU {c}"
                  onclick={() => toggleCore(c)}
                >
                  {c}
                </button>
              {/each}
            </div>
            <div class="row" style="margin-top: 8px; gap: 8px">
              <span class="faint" style="font-size: 11.5px">{t("drawer.affinity_hint", { n: affinitySel.length })}</span>
              <span class="spacer"></span>
              <button class="btn btn-sm btn-ghost" disabled={affinityBusy || gone} onclick={allCores}>{t("drawer.affinity_all")}</button>
            </div>
          {/if}
        </section>

        <section>
          <div class="sec-title">{t("drawer.sec.memory")}</div>
          <div class="kv"><span>{t("drawer.working_set")}</span><b class="num">{bytes(details.workingSet)}</b></div>
          <div class="kv"><span>{t("drawer.private_bytes")}</span><b class="num">{bytes(details.privateBytes)}</b></div>
          <div class="kv"><span>{t("drawer.peak_ws")}</span><b class="num">{bytes(details.peakWorkingSet)}</b></div>
          <div class="kv"><span>{t("drawer.virtual_size")}</span><b class="num">{bytes(details.virtualSize)}</b></div>
          <div class="kv"><span>{t("drawer.page_faults")}</span><b class="num">{int(details.pageFaults)}</b></div>
        </section>

        <section>
          <div class="sec-title">{t("drawer.sec.io")}</div>
          <div class="kv"><span>{t("drawer.read")}</span><b class="num">{bytes(details.readBytes)}</b></div>
          <div class="kv"><span>{t("drawer.written")}</span><b class="num">{bytes(details.writeBytes)}</b></div>
          <div class="kv"><span>{t("drawer.other_io")}</span><b class="num">{bytes(details.otherBytes)}</b></div>
        </section>

        <section>
          <div class="sec-title">{t("drawer.sec.location")}</div>
          <div class="path mono" title={details.path ?? ""}>{details.path ?? t("drawer.path_unavail")}</div>
          {#if details.cmdline}
            <div class="sec-title" style="margin-top: 10px">{t("drawer.cmdline")}</div>
            <div class="path mono">{details.cmdline}</div>
            <button class="btn btn-sm" style="margin-top: 8px" onclick={copyCmd}>
              <Icon name="check" size={13} /> {t("drawer.copy_cmd")}
            </button>
          {/if}
        </section>
      </div>
    {/if}
  </aside>
{/if}

<style>
  .drawer-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(4, 6, 12, 0.4);
    z-index: 60;
    backdrop-filter: blur(2px);
  }
  .drawer {
    position: fixed;
    top: 0;
    right: 0;
    bottom: 0;
    width: min(430px, 92vw);
    z-index: 61;
    background: var(--bg-soft);
    border-left: 1px solid var(--border-strong);
    box-shadow: -24px 0 60px -20px rgba(0, 0, 0, 0.65);
    display: flex;
    flex-direction: column;
    padding: 16px 16px 10px;
  }
  .drawer-head {
    display: flex;
    align-items: center;
    gap: 11px;
    margin-bottom: 12px;
  }
  .drawer-name {
    font-family: var(--font-display);
    font-weight: 650;
    font-size: 16px;
    letter-spacing: -0.01em;
  }
  .drawer-actions {
    display: flex;
    gap: 7px;
    flex-wrap: wrap;
    margin-bottom: 12px;
  }
  .drawer-body {
    overflow-y: auto;
    flex: 1;
    min-height: 0;
    font-size: 12.5px;
    padding-right: 4px;
  }
  .drawer-body.stale {
    opacity: 0.6;
  }
  .sec-title {
    font-size: 11px;
    font-weight: 650;
    letter-spacing: 0.07em;
    text-transform: uppercase;
    color: var(--text-faint);
    margin: 0 0 6px;
  }
  .drawer-body section {
    margin-top: 16px;
  }
  .drawer-body section:first-child {
    margin-top: 0;
  }
  .kv {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 5px 0;
    border-bottom: 1px solid var(--border);
    color: var(--text-dim);
  }
  .kv:last-child {
    border-bottom: 0;
  }
  .kv b {
    color: var(--text);
    font-weight: 550;
    text-align: right;
    min-width: 0;
  }
  .kv b :global(.tp-select) {
    max-width: 190px;
  }
  .path {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 9px;
    padding: 8px 10px;
    word-break: break-all;
    color: var(--text-dim);
    line-height: 1.5;
    user-select: text;
  }
  .aff-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(38px, 1fr));
    gap: 6px;
  }
  .aff-core {
    height: 30px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text-dim);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition:
      border-color var(--t-fast),
      background var(--t-fast),
      color var(--t-fast);
  }
  .aff-core:hover {
    border-color: var(--border-strong);
    color: var(--text);
  }
  .aff-core.on {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    color: var(--text);
  }
  .aff-core:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
