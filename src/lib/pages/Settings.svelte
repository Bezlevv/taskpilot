<script lang="ts">
  import { settings, resetSettings } from "$lib/settings.svelte";
  import type { TaskbarWidgetKind } from "$lib/settings.svelte";
  import { sys } from "$lib/system.svelte";
  import { api, errInfo } from "$lib/api";
  import { check as checkForUpdate, type Update } from "@tauri-apps/plugin-updater";
  import { relaunch } from "@tauri-apps/plugin-process";
  import { t } from "$lib/i18n.svelte";
  import { toast, toastError } from "$lib/toast.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Toggle from "$lib/components/Toggle.svelte";

  const widgetList: {
    key: "cpu" | "memory" | "disk" | "network" | "gpu" | "cores" | "top" | "system";
    labelKey: string;
    descKey: string;
    icon: string;
  }[] = [
    { key: "cpu", labelKey: "widget.cpu", descKey: "widget.cpu_desc", icon: "cpu" },
    { key: "memory", labelKey: "widget.memory", descKey: "widget.memory_desc", icon: "memory" },
    { key: "disk", labelKey: "widget.disk", descKey: "widget.disk_desc", icon: "disk" },
    { key: "network", labelKey: "widget.network", descKey: "widget.network_desc", icon: "network" },
    { key: "gpu", labelKey: "widget.gpu", descKey: "widget.gpu_desc", icon: "gpu" },
    { key: "cores", labelKey: "widget.cores", descKey: "widget.cores_desc", icon: "performance" },
    { key: "top", labelKey: "widget.top", descKey: "widget.top_desc", icon: "processes" },
    { key: "system", labelKey: "widget.system", descKey: "widget.system_desc", icon: "info" },
  ];

  const intervals = [
    { ms: 500, key: "settings.sec_0_5" },
    { ms: 1000, key: "settings.sec_1" },
    { ms: 2000, key: "settings.sec_2" },
    { ms: 5000, key: "settings.sec_5" },
  ];

  const taskbarChips: { field: "cpu" | "memory" | "net" | "disk" | "gpu"; labelKey: string }[] = [
    { field: "cpu", labelKey: "settings.taskbar_chip.cpu" },
    { field: "memory", labelKey: "settings.taskbar_chip.memory" },
    { field: "net", labelKey: "settings.taskbar_chip.net" },
    { field: "disk", labelKey: "settings.taskbar_chip.disk" },
    { field: "gpu", labelKey: "settings.taskbar_chip.gpu" },
  ];

  const taskbarWidgets: { kind: TaskbarWidgetKind; labelKey: string; icon: string }[] = [
    { kind: "summary", labelKey: "settings.taskbar_widget.summary", icon: "panel" },
    { kind: "cpu", labelKey: "settings.taskbar_widget.cpu", icon: "cpu" },
    { kind: "memory", labelKey: "settings.taskbar_widget.memory", icon: "memory" },
    { kind: "net", labelKey: "settings.taskbar_widget.net", icon: "network" },
    { kind: "disk", labelKey: "settings.taskbar_widget.disk", icon: "disk" },
    { kind: "gpu", labelKey: "settings.taskbar_widget.gpu", icon: "gpu" },
  ];

  let elevating = $state(false);

  type UpdateState = "idle" | "checking" | "uptodate" | "available" | "downloading" | "ready" | "error";
  let updateState = $state<UpdateState>("idle");
  let updateVersion = $state("");
  let updateError = $state("");
  let updateProgress = $state<number | null>(null);
  let pendingUpdate: Update | null = null;

  async function checkUpdates() {
    updateState = "checking";
    updateError = "";
    try {
      const upd = await checkForUpdate();
      if (upd) {
        pendingUpdate = upd;
        updateVersion = upd.version;
        updateState = "available";
      } else {
        updateState = "uptodate";
      }
    } catch (e) {
      updateState = "error";
      updateError = errInfo(e).message;
    }
  }

  async function installUpdate() {
    if (!pendingUpdate) return;
    updateState = "downloading";
    updateProgress = 0;
    try {
      let total = 0;
      let got = 0;
      await pendingUpdate.downloadAndInstall((ev) => {
        if (ev.event === "Started") total = ev.data.contentLength ?? 0;
        else if (ev.event === "Progress") {
          got += ev.data.chunkLength;
          updateProgress = total > 0 ? Math.min(99, Math.round((got / total) * 100)) : null;
        } else if (ev.event === "Finished") updateProgress = 100;
      });
      updateState = "ready";
      await relaunch();
    } catch (e) {
      updateState = "error";
      updateError = errInfo(e).message;
    }
  }

  let replacing = $state(false);
  let taskmgrReplaced = $state(false);
  let taskmgrLoaded = $state(false);
  let taskmgrKey = $state(0);

  async function loadTaskmgrState() {
    try {
      taskmgrReplaced = await api.getTaskmgrReplacement();
    } catch {
      /* ignore */
    }
    taskmgrLoaded = true;
  }

  async function toggleTaskmgr(v: boolean) {
    replacing = true;
    try {
      const state = await api.setTaskmgrReplacement(v);
      taskmgrReplaced = state;
      toast("ok", state ? t("toast.taskmgr_replaced") : t("toast.taskmgr_restored"));
    } catch (e) {
      toastError(e);
    } finally {
      replacing = false;
      taskmgrKey++;
    }
  }

  async function openLogs() {
    try {
      await api.openLogsFolder();
    } catch (e) {
      toastError(e);
    }
  }

  $effect(() => {
    void loadTaskmgrState();
  });

  async function elevate() {
    elevating = true;
    try {
      await api.relaunchElevated();
    } catch (e) {
      toastError(e);
      elevating = false;
    }
  }

  function reset() {
    resetSettings();
    toast("ok", t("settings.reset_done"));
  }
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1 class="page-title">{t("settings.title")}</h1>
      <div class="page-sub"><span>{t("settings.sub")}</span></div>
    </div>
    <div class="head-actions">
      <button class="btn btn-sm btn-ghost" onclick={reset}><Icon name="restart" size={13} /> {t("settings.reset")}</button>
    </div>
  </div>

  <div class="grid grid-2" style="align-items: start">
    <!-- Appearance -->
    <section class="card card-pad">
      <div class="card-title" style="margin-bottom: 12px"><span class="icon-dot" style="background: var(--accent)"></span>{t("settings.appearance")}</div>

      <div class="set-label">{t("settings.language_label")}</div>
      <div class="seg" role="group" aria-label={t("settings.language_label")}>
        <button class:active={settings.language === "ru"} onclick={() => (settings.language = "ru")}>{t("settings.lang_ru")}</button>
        <button class:active={settings.language === "en"} onclick={() => (settings.language = "en")}>{t("settings.lang_en")}</button>
      </div>

      <div class="set-label" style="margin-top: 14px">{t("settings.theme")}</div>
      <div class="theme-grid">
        <button class="theme-card dark" class:active={settings.theme === "dark"} onclick={() => (settings.theme = "dark")}>
          <div class="theme-preview tp-dark">
            <span class="tp-side"></span>
            <span class="tp-main"><i></i><i></i><i></i></span>
          </div>
          <span class="row" style="gap: 6px"><Icon name="check" size={14} /> {t("settings.theme.dark")}</span>
        </button>
        <button class="theme-card light" class:active={settings.theme === "light"} onclick={() => (settings.theme = "light")}>
          <div class="theme-preview tp-light">
            <span class="tp-side"></span>
            <span class="tp-main"><i></i><i></i><i></i></span>
          </div>
          <span class="row" style="gap: 6px"><Icon name="check" size={14} /> {t("settings.theme.light")}</span>
        </button>
      </div>

      <div class="set-label" style="margin-top: 14px">{t("settings.density")}</div>
      <div class="seg">
        <button class:active={settings.density === "comfortable"} onclick={() => (settings.density = "comfortable")}>{t("settings.density.comfortable")}</button>
        <button class:active={settings.density === "compact"} onclick={() => (settings.density = "compact")}>{t("settings.density.compact")}</button>
      </div>
      <div class="faint hint">{t("settings.density_hint")}</div>

      <div class="set-label" style="margin-top: 14px">{t("settings.interval")}</div>
      <div class="seg">
        {#each intervals as it (it.ms)}
          <button class:active={settings.intervalMs === it.ms} onclick={() => (settings.intervalMs = it.ms)}>{t(it.key)}</button>
        {/each}
      </div>
      <div class="faint hint">{t("settings.interval_hint")}</div>

      <div class="switch-row" style="margin-top: 14px">
        <div>
          <div style="font-weight: 550; color: var(--text)">{t("settings.confirm_kill")}</div>
          <div class="faint" style="font-size: 12px">{t("settings.confirm_kill_desc")}</div>
        </div>
        <Toggle bind:checked={settings.confirmKill} label={t("settings.confirm_kill")} />
      </div>
    </section>

    <!-- Widgets -->
    <section class="card card-pad">
      <div class="row" style="margin-bottom: 4px">
        <div class="card-title"><span class="icon-dot" style="background: var(--c-cpu)"></span>{t("settings.widgets")}</div>
        <span class="spacer"></span>
        <span class="faint" style="font-size: 12px">{t("settings.widgets_count", { x: widgetList.filter((w) => settings.widgets[w.key]).length, n: widgetList.length })}</span>
      </div>
      <div class="faint hint" style="margin-bottom: 8px">{t("settings.widgets_hint")}</div>
      <div class="widget-list">
        {#each widgetList as w (w.key)}
          <div class="switch-row">
            <div class="row" style="gap: 10px; min-width: 0">
              <span class="w-ic"><Icon name={w.icon} size={15} /></span>
              <div style="min-width: 0">
                <div style="font-weight: 550; color: var(--text)">{t(w.labelKey)}</div>
                <div class="faint ellipsis" style="font-size: 12px">{t(w.descKey)}</div>
              </div>
            </div>
            <Toggle bind:checked={settings.widgets[w.key]} label={t("settings.widget_aria", { name: t(w.labelKey) })} />
          </div>
        {/each}
      </div>
    </section>

    <!-- Taskbar widget -->
    <section class="card card-pad">
      <div class="row" style="margin-bottom: 4px">
        <div class="card-title"><span class="icon-dot" style="background: var(--c-net)"></span>{t("settings.taskbar")}</div>
        <span class="spacer"></span>
        <Toggle bind:checked={settings.taskbar.enabled} label={t("settings.taskbar")} />
      </div>
      <div class="faint hint" style="margin-bottom: 10px">{t("settings.taskbar_desc")}</div>
      {#if settings.taskbar.enabled}
        <div class="set-label">{t("settings.taskbar_widget")}</div>
        <div class="tb-widgets" role="radiogroup" aria-label={t("settings.taskbar_widget")}>
          {#each taskbarWidgets as w (w.kind)}
            <button
              class="tb-wcard"
              class:active={settings.taskbar.widget === w.kind}
              role="radio"
              aria-checked={settings.taskbar.widget === w.kind}
              onclick={() => (settings.taskbar.widget = w.kind)}
            >
              <Icon name={w.icon} size={15} />
              <span>{t(w.labelKey)}</span>
            </button>
          {/each}
        </div>
        {#if settings.taskbar.widget === "summary"}
          <div class="set-label" style="margin-top: 12px">{t("settings.taskbar_chips")}</div>
          <div class="tb-chips">
            {#each taskbarChips as c (c.field)}
              <label class="tb-opt">
                <Toggle bind:checked={settings.taskbar.chips[c.field]} label={t(c.labelKey)} />
                <span>{t(c.labelKey)}</span>
              </label>
            {/each}
          </div>
        {/if}
        <div class="set-label" style="margin-top: 12px">{t("settings.taskbar_align")}</div>
        <div class="seg">
          {#each ["left", "center", "right"] as a (a)}
            <button
              class:active={settings.taskbar.align === a}
              onclick={() => (settings.taskbar.align = a as "left" | "center" | "right")}>{t(`settings.taskbar_align.${a}`)}</button
            >
          {/each}
        </div>
        <div class="set-label" style="margin-top: 12px">{t("settings.taskbar_place")}</div>
        <div class="seg">
          <button class:active={settings.taskbar.overlay} onclick={() => (settings.taskbar.overlay = true)}>{t("settings.taskbar_place.overlay")}</button>
          <button class:active={!settings.taskbar.overlay} onclick={() => (settings.taskbar.overlay = false)}>{t("settings.taskbar_place.above")}</button>
        </div>
      {/if}
      <div class="faint hint">{t("settings.taskbar_hint")}</div>
    </section>

    <!-- System integration -->
    <section class="card card-pad">
      <div class="card-title" style="margin-bottom: 10px"><span class="icon-dot" style="background: var(--c-cpu)"></span>{t("settings.integration")}</div>
      <div class="switch-row" style="border-top: 0; padding-top: 0">
        <div style="min-width: 0">
          <div style="font-weight: 550; color: var(--text)">{t("settings.replace_taskmgr")}</div>
          <div class="faint" style="font-size: 12px; line-height: 1.5">{t("settings.replace_taskmgr_desc")}</div>
        </div>
        {#key taskmgrKey}
          <Toggle
            checked={taskmgrReplaced}
            disabled={replacing || !taskmgrLoaded}
            label={t("settings.replace_taskmgr")}
            onchange={toggleTaskmgr}
          />
        {/key}
      </div>
    </section>

    <!-- Admin -->
    <section class="card card-pad">
      <div class="card-title" style="margin-bottom: 10px"><span class="icon-dot" style="background: var(--c-warn)"></span>{t("settings.admin")}</div>
      {#if sys.snapshot?.elevated}
        <div class="row" style="gap: 10px">
          <span class="chip chip-ok"><Icon name="shield" size={12} /> {t("settings.admin_ok")}</span>
          <span class="muted" style="font-size: 12.5px">{t("settings.admin_ok_desc")}</span>
        </div>
      {:else}
        <div class="row" style="gap: 10px; flex-wrap: wrap">
          <span class="chip"><Icon name="shield" size={12} /> {t("settings.admin_limited")}</span>
          <span class="muted" style="font-size: 12.5px">
            {t("settings.admin_limited_desc")}
          </span>
        </div>
        <button class="btn btn-primary" style="margin-top: 12px" onclick={elevate} disabled={elevating}>
          {#if elevating}<span class="spinner" style="width: 13px; height: 13px"></span>{/if}
          <Icon name="shield" size={14} /> {t("settings.elevate")}
        </button>
        <div class="faint hint">{t("settings.elevate_hint")}</div>
      {/if}
    </section>

    <!-- About -->
    <section class="card card-pad">
      <div class="card-title" style="margin-bottom: 10px"><span class="icon-dot" style="background: var(--c-mem)"></span>{t("settings.about")}</div>
      <div class="row" style="gap: 12px; margin-bottom: 12px">
        <div class="about-logo"><Icon name="bolt" size={22} stroke={2} /></div>
        <div>
          <div style="font-family: var(--font-display); font-weight: 700; font-size: 17px">TaskPilot</div>
          <div class="faint" style="font-size: 12px">{t("settings.version")}</div>
        </div>
      </div>
      <div class="row row-wrap" style="gap: 6px; margin-bottom: 12px">
        <span class="chip chip-accent">Rust 1.101</span>
        <span class="chip chip-accent">Tauri 2</span>
        <span class="chip chip-accent">Svelte 5</span>
        <span class="chip chip-accent">TypeScript</span>
        <span class="chip">WebView2</span>
      </div>
      <div class="src-list">
        <div class="src-row"><span class="faint">{t("settings.src.processes")}</span><span>NtQuerySystemInformation + Win32 API</span></div>
        <div class="src-row"><span class="faint">{t("settings.src.cores")}</span><span>SystemProcessorPerformanceInformation</span></div>
        <div class="src-row"><span class="faint">{t("settings.src.mem")}</span><span>GlobalMemoryStatusEx + GetPerformanceInfo</span></div>
        <div class="src-row"><span class="faint">{t("settings.src.disks_gpu")}</span><span>{t("settings.src.pdh")}</span></div>
        <div class="src-row"><span class="faint">{t("settings.src.adapters")}</span><span>DXGI EnumAdapters1</span></div>
        <div class="src-row"><span class="faint">{t("settings.src.network")}</span><span>GetIfTable2 (IP Helper API), GetExtendedTcpTable</span></div>
        <div class="src-row"><span class="faint">{t("settings.src.services")}</span><span>SCM API (OpenSCManager / EnumServicesStatusEx)</span></div>
        <div class="src-row"><span class="faint">{t("settings.src.users")}</span><span>WTS API (WTSEnumerateSessions)</span></div>
      </div>

      <div class="upd-row">
        <div class="row" style="gap: 8px; flex-wrap: wrap">
          <button
            class="btn btn-sm"
            onclick={checkUpdates}
            disabled={updateState === "checking" || updateState === "downloading" || updateState === "ready"}
          >
            {#if updateState === "checking"}<span class="spinner" style="width: 13px; height: 13px"></span>{/if}
            <Icon name="refresh" size={13} />
            {updateState === "checking" ? t("updates.checking") : t("updates.check")}
          </button>
          <button class="btn btn-sm btn-ghost" onclick={openLogs}>
            <Icon name="folder" size={13} /> {t("settings.logs")}
          </button>
        </div>
        {#if updateState === "uptodate"}
          <div class="upd-msg ok-text"><Icon name="check" size={14} /> {t("updates.uptodate")}</div>
        {:else if updateState === "available"}
          <div class="upd-msg">
            <Icon name="bolt" size={14} />
            <span>{t("updates.available", { v: updateVersion })}</span>
            <button class="btn btn-sm btn-primary" onclick={installUpdate}>
              <Icon name="download" size={13} /> {t("updates.install")}
            </button>
          </div>
        {:else if updateState === "downloading"}
          <div class="upd-msg">
            <span class="spinner" style="width: 13px; height: 13px"></span>
            <span>{t("updates.downloading", { p: updateProgress ?? "…" })}</span>
          </div>
          <div class="bar bar-net" style="margin-top: 6px; width: 100%">
            <i style="width: {updateProgress ?? 15}%"></i>
          </div>
        {:else if updateState === "ready"}
          <div class="upd-msg ok-text">{t("updates.ready")}</div>
        {:else if updateState === "error"}
          <div class="upd-msg err-text"><Icon name="alert" size={14} /> {t("updates.error", { e: updateError })}</div>
        {/if}
        <div class="faint hint">{t("updates.note")}</div>
        <div class="faint hint">{t("settings.logs_hint")}</div>
      </div>
    </section>
  </div>
</div>

<style>
  .set-label {
    font-size: 11.5px;
    font-weight: 650;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-dim);
    margin-bottom: 7px;
  }
  .hint {
    font-size: 12px;
    margin-top: 6px;
    line-height: 1.5;
  }
  .tb-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 14px;
  }
  .tb-widgets {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
  }
  .tb-wcard {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding: 8px 6px;
    border-radius: 10px;
    border: 1.5px solid var(--border);
    background: var(--surface);
    color: var(--text-dim);
    font: inherit;
    font-size: 12.5px;
    font-weight: 550;
    cursor: pointer;
    transition:
      border-color var(--t-fast),
      background var(--t-fast),
      color var(--t-fast);
  }
  .tb-wcard:hover {
    border-color: var(--border-strong);
    color: var(--text);
  }
  .tb-wcard.active {
    border-color: var(--accent);
    color: var(--text);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }
  .tb-wcard.active :global(svg) {
    color: var(--accent);
  }
  .tb-opt {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    color: var(--text);
    cursor: pointer;
  }
  .theme-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .theme-card {
    border: 1.5px solid var(--border);
    background: var(--surface);
    border-radius: 12px;
    padding: 8px;
    cursor: pointer;
    color: var(--text-dim);
    font: inherit;
    font-size: 12.5px;
    font-weight: 600;
    display: flex;
    flex-direction: column;
    gap: 7px;
    align-items: flex-start;
    transition:
      border-color var(--t-fast),
      background var(--t-fast);
  }
  .theme-card:hover {
    border-color: var(--border-strong);
  }
  .theme-card.active {
    border-color: var(--accent);
    color: var(--text);
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }
  .theme-card :global(svg) {
    opacity: 0;
    color: var(--accent);
  }
  .theme-card.active :global(svg) {
    opacity: 1;
  }
  .theme-preview {
    width: 100%;
    height: 62px;
    border-radius: 8px;
    display: flex;
    overflow: hidden;
    border: 1px solid rgba(127, 127, 127, 0.25);
  }
  .tp-dark {
    background: #0c0f17;
  }
  .tp-light {
    background: #eef1f8;
  }
  .theme-preview .tp-side {
    width: 26%;
    height: 100%;
  }
  .tp-dark .tp-side {
    background: #131826;
  }
  .tp-light .tp-side {
    background: #ffffff;
  }
  .theme-preview .tp-main {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 8px 9px;
  }
  .theme-preview .tp-main i {
    height: 8px;
    border-radius: 4px;
    display: block;
  }
  .tp-dark .tp-main i {
    background: #232a3d;
  }
  .tp-dark .tp-main i:first-child {
    background: linear-gradient(90deg, #7c5cff, #22d3ee);
    width: 55%;
  }
  .tp-light .tp-main i {
    background: #dfe4f0;
  }
  .tp-light .tp-main i:first-child {
    background: linear-gradient(90deg, #7c5cff, #22d3ee);
    width: 55%;
  }
  .switch-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    padding: 8px 0;
    border-bottom: 1px solid var(--border);
  }
  .switch-row:last-child {
    border-bottom: 0;
    padding-bottom: 0;
  }
  .widget-list {
    display: flex;
    flex-direction: column;
  }
  .widget-list .switch-row:first-child {
    border-top: 0;
  }
  .widget-list .switch-row:last-child {
    padding-bottom: 0;
  }
  .w-ic {
    width: 28px;
    height: 28px;
    border-radius: 8px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--surface-2);
    border: 1px solid var(--border);
    color: var(--text-dim);
    flex: none;
  }
  .about-logo {
    width: 44px;
    height: 44px;
    border-radius: 13px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: #fff;
    background: linear-gradient(135deg, #7c5cff, #4f7dfb 55%, #22d3ee);
    box-shadow: 0 8px 20px -8px rgba(124, 92, 255, 0.8);
    flex: none;
  }
  .src-list {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 12px;
  }
  .src-row {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 4px 0;
    border-bottom: 1px dashed var(--border);
  }
  .src-row:last-child {
    border-bottom: 0;
  }
  .src-row span:last-child {
    text-align: right;
    color: var(--text-dim);
  }
  .upd-row {
    margin-top: 14px;
    padding-top: 12px;
    border-top: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: flex-start;
  }
  .upd-msg {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    flex-wrap: wrap;
  }
</style>
