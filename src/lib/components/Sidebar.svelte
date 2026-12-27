<script lang="ts">
  import Icon from "./Icon.svelte";
  import { sys } from "$lib/system.svelte";
  import { settings } from "$lib/settings.svelte";
  import { t } from "$lib/i18n.svelte";
  import { pct } from "$lib/format";

  let { tab, onselect }: { tab: string; onselect: (t: string) => void } = $props();

  const items = [
    { id: "overview", key: "nav.overview", icon: "overview" },
    { id: "processes", key: "nav.processes", icon: "processes" },
    { id: "performance", key: "nav.performance", icon: "performance" },
    { id: "network", key: "nav.network", icon: "network" },
    { id: "speed", key: "nav.speed", icon: "speed" },
    { id: "startup", key: "nav.startup", icon: "startup" },
    { id: "services", key: "nav.services", icon: "services" },
    { id: "users", key: "nav.users", icon: "users" },
    { id: "apps", key: "nav.apps", icon: "apps" },
    { id: "settings", key: "nav.settings", icon: "settings" },
  ];

  let cpu = $derived(sys.snapshot?.cpu.totalPct ?? 0);
  let mem = $derived(sys.snapshot?.memory.usedPct ?? 0);
</script>

<aside class="sidebar">
  <div class="brand">
    <div class="brand-logo"><Icon name="bolt" size={19} stroke={2} /></div>
    <div>
      <div class="brand-name">TaskPilot</div>
      <div class="brand-sub">{t("app.subtitle")}</div>
    </div>
  </div>

  <nav class="nav" aria-label={t("nav.overview")}>
    {#each items as it (it.id)}
      <button class="nav-item" class:active={tab === it.id} onclick={() => onselect(it.id)}>
        <Icon name={it.icon} size={17} />
        <span>{t(it.key)}</span>
      </button>
    {/each}
  </nav>

  <div class="side-status card">
    <div class="ss-row">
      <span class="faint">{t("common.cpu")}</span>
      <span class="num ss-val">{pct(cpu)}</span>
    </div>
    <div class="bar bar-cpu"><i style="width:{Math.min(100, cpu)}%"></i></div>
    <div class="ss-row" style="margin-top:9px">
      <span class="faint">{t("common.memory")}</span>
      <span class="num ss-val">{pct(mem)}</span>
    </div>
    <div class="bar bar-mem"><i style="width:{Math.min(100, mem)}%"></i></div>
    <div class="ss-foot">
      <span class="row" style="gap:6px">
        <span class="dot {sys.connected ? 'dot-ok dot-pulse' : 'dot-err'}"></span>
        {sys.connected ? t("sidebar.online") : t("sidebar.offline")}
      </span>
      <span class="faint">{sys.paused ? t("sidebar.paused") : `${settings.intervalMs} ${t("common.ms")}`}</span>
    </div>
  </div>
</aside>

<style>
  .sidebar {
    width: 218px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 18px 12px 14px;
    background: var(--sidebar-bg);
    border-right: 1px solid var(--border);
    overflow: hidden;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 6px 4px;
  }
  .brand-logo {
    width: 36px;
    height: 36px;
    border-radius: 11px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: #fff;
    background: linear-gradient(135deg, #7c5cff, #4f7dfb 55%, #22d3ee);
    box-shadow: 0 8px 20px -8px rgba(124, 92, 255, 0.8);
    flex: none;
  }
  .brand-name {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 16px;
    letter-spacing: -0.01em;
    line-height: 1.15;
  }
  .brand-sub {
    font-size: 11px;
    color: var(--text-faint);
    letter-spacing: 0.02em;
  }
  .nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    margin: 0 -4px;
    padding: 0 4px;
  }
  .nav-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 11px;
    border: 0;
    border-radius: 10px;
    background: transparent;
    color: var(--text-dim);
    font-size: 13px;
    font-weight: 550;
    cursor: pointer;
    text-align: left;
    transition:
      background var(--t-fast),
      color var(--t-fast);
    position: relative;
    width: 100%;
  }
  :global(:root[data-density="compact"]) .nav-item {
    padding: 5px 11px;
  }
  .nav-item:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .nav-item.active {
    background: color-mix(in srgb, var(--accent) 15%, transparent);
    color: var(--text);
  }
  .nav-item.active::before {
    content: "";
    position: absolute;
    left: -4px;
    top: 20%;
    bottom: 20%;
    width: 3px;
    border-radius: 3px;
    background: linear-gradient(180deg, #7c5cff, #22d3ee);
  }
  .nav-item.active :global(svg) {
    color: var(--accent);
  }
  .side-status {
    padding: 11px 12px;
    font-size: 11.5px;
    flex: none;
  }
  .ss-row {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin-bottom: 5px;
  }
  .ss-val {
    font-weight: 650;
    font-size: 12px;
  }
  .ss-foot {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-top: 10px;
    font-size: 11px;
  }
</style>
