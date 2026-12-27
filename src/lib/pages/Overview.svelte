<script lang="ts">
  import { sys } from "$lib/system.svelte";
  import { settings } from "$lib/settings.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Sparkline from "$lib/components/Sparkline.svelte";
  import Donut from "$lib/components/Donut.svelte";
  import Monogram from "$lib/components/Monogram.svelte";
  import { bytes, pct, rate, uptime, int } from "$lib/format";
  import { t } from "$lib/i18n.svelte";

  let { onnavigate }: { onnavigate: (tab: string) => void } = $props();

  let snap = $derived(sys.snapshot);
  let h = $derived(sys.history);
  let w = $derived(settings.widgets);

  let cpu = $derived(snap?.cpu.totalPct ?? 0);
  let mem = $derived(snap?.memory);
  let diskTotal = $derived(snap?.disks.find((d) => d.name === "_Total") ?? null);
  let netRx = $derived(snap ? snap.network.reduce((a, n) => a + n.rxBps, 0) : 0);
  let netTx = $derived(snap ? snap.network.reduce((a, n) => a + n.txBps, 0) : 0);
  let gpu = $derived(snap?.gpus[0] ?? null);
  let topProcs = $derived(
    snap
      ? [...snap.processes]
          .sort((a, b) => b.cpuPct - a.cpuPct || b.memory - a.memory)
          .slice(0, 6)
      : [],
  );
  let maxProcCpu = $derived(Math.max(1, ...topProcs.map((p) => p.cpuPct)));

  let anyWidget = $derived(
    w.cpu || w.memory || w.disk || w.network || w.gpu || w.top || w.system || w.cores,
  );
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1 class="page-title">{t("overview.title")}</h1>
      <div class="page-sub">
        {#if snap}
          <span>{snap.system.hostname}</span>
          <span class="faint">·</span>
          <span>{snap.system.osName}</span>
          <span class="faint">·</span>
          <span class="num">{t("overview.uptime", { u: uptime(snap.uptimeSecs) })}</span>
        {:else}
          <span>{t("overview.loading")}</span>
        {/if}
      </div>
    </div>
    <div class="head-actions">
      <button class="btn btn-sm" onclick={() => onnavigate("settings")}>
        <Icon name="settings" size={14} /> {t("overview.widgets_btn")}
      </button>
      <button class="btn btn-sm" onclick={() => onnavigate("processes")}>
        <Icon name="processes" size={14} /> {t("overview.all_processes")}
      </button>
    </div>
  </div>

  {#if !snap}
    <div class="card empty">
      <div class="spinner spinner-lg"></div>
      <div class="empty-title">{t("overview.loading_title")}</div>
      <div class="empty-sub">{t("overview.loading_sub")}</div>
    </div>
  {:else if !anyWidget}
    <div class="card empty">
      <Icon name="overview" size={26} />
      <div class="empty-title">{t("overview.hidden_title")}</div>
      <div class="empty-sub">{t("overview.hidden_sub")}</div>
      <button class="btn btn-primary" onclick={() => onnavigate("settings")}>{t("overview.open_settings")}</button>
    </div>
  {:else}
    <!-- Row 1: stat widgets -->
    <div class="grid grid-4" style="margin-bottom: var(--gap)">
      {#if w.cpu}
        <button class="card card-pad stat" onclick={() => onnavigate("performance")}>
          <div class="stat-head">
            <span class="stat-ic" style="--ic: var(--c-cpu)"><Icon name="cpu" size={15} /></span>
            <span class="stat-name">{t("common.cpu")}</span>
            <span class="spacer"></span>
            <span class="stat-sub num">{t("overview.threads", { n: snap.system.logicalCores })}</span>
          </div>
          <div class="stat-val num">{pct(cpu)}</div>
          <Sparkline data={h.cpu} color="var(--c-cpu)" height={42} max={100} floorMax={20} />
        </button>
      {/if}
      {#if w.memory}
        <button class="card card-pad stat" onclick={() => onnavigate("performance")}>
          <div class="stat-head">
            <span class="stat-ic" style="--ic: var(--c-mem)"><Icon name="memory" size={15} /></span>
            <span class="stat-name">{t("common.memory")}</span>
            <span class="spacer"></span>
            <span class="stat-sub num">{bytes(mem?.used ?? 0)} / {bytes(mem?.total ?? 0, 0)}</span>
          </div>
          <div class="stat-val num">{pct(mem?.usedPct ?? 0)}</div>
          <Sparkline data={h.memPct} color="var(--c-mem)" height={42} max={100} floorMax={20} />
        </button>
      {/if}
      {#if w.disk}
        <button class="card card-pad stat" onclick={() => onnavigate("performance")}>
          <div class="stat-head">
            <span class="stat-ic" style="--ic: var(--c-disk)"><Icon name="disk" size={15} /></span>
            <span class="stat-name">{t("common.disk")}</span>
            <span class="spacer"></span>
            <span class="stat-sub num">{t("overview.active")}</span>
          </div>
          <div class="stat-val num">{pct(diskTotal?.activePct ?? 0, 0)}</div>
          <div class="stat-io num">
            <span class="ok-text">{t("overview.read", { r: rate(diskTotal?.readBps ?? 0) })}</span>
            <span class="warn-text">{t("overview.write", { w: rate(diskTotal?.writeBps ?? 0) })}</span>
          </div>
        </button>
      {/if}
      {#if w.network}
        <button class="card card-pad stat" onclick={() => onnavigate("performance")}>
          <div class="stat-head">
            <span class="stat-ic" style="--ic: var(--c-net)"><Icon name="network" size={15} /></span>
            <span class="stat-name">{t("common.network")}</span>
            <span class="spacer"></span>
            <span class="stat-sub num">{snap.network.length === 1 ? t("overview.adapters_one") : t("overview.adapters", { n: snap.network.length })}</span>
          </div>
          <div class="stat-val num stat-val-sm">{rate(netRx)}</div>
          <div class="stat-io num">
            <span class="ok-text">{t("overview.receive")}</span>
            <span class="warn-text">{t("overview.send", { r: rate(netTx) })}</span>
          </div>
        </button>
      {/if}
    </div>

    <!-- Row 2: CPU chart + cores / Memory -->
    <div class="grid" style="grid-template-columns: minmax(0, 1.55fr) minmax(0, 1fr); margin-bottom: var(--gap)">
      {#if w.cpu}
        <section class="card card-pad">
          <div class="row" style="margin-bottom: 8px">
            <div class="card-title"><span class="icon-dot" style="background: var(--c-cpu)"></span>{t("overview.cpu_chart")}</div>
            <span class="spacer"></span>
            <span class="mono faint ellipsis" style="max-width: 56%" title={snap.system.cpuName}>{snap.system.cpuName}</span>
          </div>
          <div class="cpu-big num">{pct(cpu)}</div>
          <Sparkline data={h.cpu} color="var(--c-cpu)" height={92} max={100} floorMax={10} grid />
          {#if w.cores}
            <div class="cores">
              {#each h.perCore as core, i (i)}
                <div class="core">
                  <div class="core-top">
                    <span class="faint">{t("overview.core", { i })}</span>
                    <span class="num core-val">{pct(snap.cpu.perCore[i] ?? 0, 0)}</span>
                  </div>
                  <Sparkline data={core} color="var(--c-cpu)" height={26} max={100} floorMax={8} fill={false} strokeWidth={1.6} />
                </div>
              {/each}
            </div>
          {/if}
        </section>
      {:else if w.memory}
        <div class="card empty"><div class="empty-sub">{t("overview.cpu_hidden")}</div></div>
      {/if}

      {#if w.memory}
        <section class="card card-pad mem-card">
          <div class="row" style="margin-bottom: 10px">
            <div class="card-title"><span class="icon-dot" style="background: var(--c-mem)"></span>{t("overview.mem_title")}</div>
            <span class="spacer"></span>
            <button class="btn btn-ghost btn-sm" onclick={() => onnavigate("performance")}>{t("overview.more")}</button>
          </div>
          <div class="mem-top">
            <Donut value={mem?.usedPct ?? 0} size={148} stroke={12} color="var(--c-mem)">
              <div class="donut-big num">{pct(mem?.usedPct ?? 0, 0)}</div>
              <div class="faint" style="font-size: 11px">{t("overview.used")}</div>
            </Donut>
            <div class="mem-list">
              <div class="kv"><span>{t("overview.kv.used")}</span><b class="num">{bytes(mem?.used ?? 0)}</b></div>
              <div class="kv"><span>{t("overview.kv.avail")}</span><b class="num">{bytes(mem?.available ?? 0)}</b></div>
              <div class="kv"><span>{t("overview.kv.total")}</span><b class="num">{bytes(mem?.total ?? 0)}</b></div>
              <div class="kv"><span>{t("overview.kv.cache")}</span><b class="num">{bytes(mem?.cache ?? 0)}</b></div>
              <div class="kv">
                <span>{t("overview.kv.commit")}</span>
                <b class="num">{bytes(mem?.commitUsed ?? 0)} / {bytes(mem?.commitTotal ?? 0, 0)}</b>
              </div>
            </div>
          </div>
          <Sparkline data={h.memPct} color="var(--c-mem)" height={48} max={100} floorMax={20} grid />
        </section>
      {:else}
        <div class="card empty"><div class="empty-sub">{t("overview.mem_hidden")}</div></div>
      {/if}
    </div>

    <!-- Row 3: GPU + System -->
    {#if w.gpu || w.system}
      <div class="grid grid-2" style="margin-bottom: var(--gap)">
        {#if w.gpu}
          <section class="card card-pad">
            <div class="row" style="margin-bottom: 8px">
              <div class="card-title"><span class="icon-dot" style="background: var(--c-gpu)"></span>{t("overview.gpu_title")}</div>
              <span class="spacer"></span>
              {#if gpu}<span class="chip chip-gpu">{gpu.name}</span>{/if}
            </div>
            {#if gpu}
              <div class="row" style="align-items: baseline; gap: 10px">
                <div class="cpu-big num" style="color: var(--c-gpu)">{pct(gpu.utilizationPct, 0)}</div>
                <div class="muted" style="font-size: 12px">
                  {#if gpu.dedicatedTotal > 0}
                    {t("overview.gpu_vram", { used: bytes(gpu.dedicatedUsed), total: bytes(gpu.dedicatedTotal) })}
                  {:else}
                    {t("overview.gpu_vram_used", { used: bytes(gpu.dedicatedUsed) })}
                  {/if}
                </div>
              </div>
              <Sparkline data={h.gpuUtil} color="var(--c-gpu)" height={54} max={100} floorMax={10} />
              {#if gpu.dedicatedTotal > 0}
                <div class="bar bar-gpu" style="margin-top: 10px">
                  <i style="width: {Math.min(100, (gpu.dedicatedUsed / gpu.dedicatedTotal) * 100)}%"></i>
                </div>
                <div class="row muted" style="font-size: 11.5px; margin-top: 6px">
                  <span>{t("overview.gpu_dedicated")}</span><span class="spacer"></span>
                  <span class="num">{bytes(gpu.dedicatedUsed)} / {bytes(gpu.dedicatedTotal)}</span>
                </div>
              {/if}
              {#if snap.gpus.length > 1}
                <div class="gpu-list">
                  {#each snap.gpus.slice(1) as g (g.luid)}
                    <div class="kv">
                      <span class="ellipsis" title={g.name}>{g.name}</span>
                      <b class="num">{pct(g.utilizationPct, 0)}{#if g.dedicatedTotal > 0} · {bytes(g.dedicatedUsed)} / {bytes(g.dedicatedTotal)} {/if}</b>
                    </div>
                  {/each}
                </div>
              {/if}
            {:else}
              <div class="empty" style="padding: 24px 10px">
                <Icon name="gpu" size={22} />
                <div class="empty-sub">{t("overview.gpu_unavail")}</div>
              </div>
            {/if}
          </section>
        {/if}
        {#if w.system}
          <section class="card card-pad">
            <div class="row" style="margin-bottom: 10px">
              <div class="card-title"><span class="icon-dot" style="background: var(--accent)"></span>{t("overview.sys_title")}</div>
            </div>
            <div class="sys-grid">
              <div class="sys-item">
                <span class="faint">{t("overview.sys.computer")}</span>
                <b class="ellipsis">{snap.system.hostname || "—"}</b>
              </div>
              <div class="sys-item">
                <span class="faint">{t("overview.sys.os")}</span>
                <b class="ellipsis">{snap.system.osName} {snap.system.osVersion}<span class="faint"> · {t("overview.sys.build", { b: snap.system.osBuild })}</span></b>
              </div>
              <div class="sys-item sys-wide">
                <span class="faint">{t("overview.sys.cpu")}</span>
                <b class="ellipsis" title={snap.system.cpuName}>{snap.system.cpuName}</b>
              </div>
              <div class="sys-item">
                <span class="faint">{t("overview.sys.cores")}</span>
                <b class="num">{t("overview.sys.cores_val", { p: snap.system.physicalCores, l: snap.system.logicalCores })}</b>
              </div>
              <div class="sys-item">
                <span class="faint">{t("overview.sys.uptime")}</span>
                <b class="num">{uptime(snap.uptimeSecs)}</b>
              </div>
              <div class="sys-item">
                <span class="faint">{t("overview.sys.mem")}</span>
                <b class="num">{bytes(snap.system.totalMemory)}</b>
              </div>
              <div class="sys-item">
                <span class="faint">{t("overview.sys.procs")}</span>
                <b class="num">{int(mem?.processCount ?? 0)} / {int(mem?.threadCount ?? 0)}</b>
              </div>
            </div>
          </section>
        {/if}
      </div>
    {/if}

    <!-- Row 4: top processes -->
    {#if w.top}
      <section class="card card-pad">
        <div class="row" style="margin-bottom: 10px">
          <div class="card-title"><span class="icon-dot" style="background: var(--c-disk)"></span>{t("overview.top_title")}</div>
          <span class="spacer"></span>
          <button class="link-btn" onclick={() => onnavigate("processes")}>{t("overview.top_all")}</button>
        </div>
        <table class="tp-table top-table">
          <thead>
            <tr>
              <th>{t("processes.col.process")}</th>
              <th class="num" style="width: 14%">{t("common.cpu")}</th>
              <th class="num" style="width: 16%">{t("common.memory")}</th>
            </tr>
          </thead>
          <tbody>
            {#each topProcs as p (p.pid)}
              <tr class="clickable" onclick={() => onnavigate("processes")}>
                <td>
                  <div class="row" style="gap: 9px">
                    <Monogram name={p.name} path={p.path} size={22} />
                    <span class="ellipsis" style="font-weight: 550; max-width: 320px">{p.name}</span>
                    <span class="faint mono">PID {p.pid}</span>
                  </div>
                </td>
                <td class="num">
                  <div class="heat-wrap" style="background: rgba(139,92,246,{(p.cpuPct / maxProcCpu) * 0.22})">
                    {pct(p.cpuPct)}
                  </div>
                </td>
                <td class="num">{bytes(p.memory)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </section>
    {/if}
  {/if}
</div>

<style>
  .stat {
    display: flex;
    flex-direction: column;
    gap: 4px;
    text-align: left;
    cursor: pointer;
    color: inherit;
    font: inherit;
    transition:
      transform var(--t-fast),
      border-color var(--t-fast),
      background var(--t-fast);
    padding: 14px 15px 10px;
  }
  .stat:hover {
    border-color: var(--border-strong);
    background: var(--surface-2);
    transform: translateY(-1px);
  }
  .stat-head {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .stat-ic {
    width: 26px;
    height: 26px;
    border-radius: 8px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--ic);
    background: color-mix(in srgb, var(--ic) 15%, transparent);
    border: 1px solid color-mix(in srgb, var(--ic) 26%, transparent);
  }
  .stat-name {
    font-size: 12px;
    font-weight: 650;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--text-dim);
  }
  .stat-sub {
    font-size: 11.5px;
    color: var(--text-faint);
  }
  .stat-val {
    font-family: var(--font-display);
    font-size: 30px;
    font-weight: 650;
    letter-spacing: -0.02em;
    line-height: 1.15;
    margin-top: 4px;
  }
  .stat-val-sm {
    font-size: 22px;
    line-height: 1.55;
  }
  .stat-io {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-size: 11.5px;
    margin: 4px 0 2px;
    flex-wrap: wrap;
  }
  .cpu-big {
    font-family: var(--font-display);
    font-size: 34px;
    font-weight: 650;
    letter-spacing: -0.02em;
    line-height: 1.1;
    margin-bottom: 6px;
    color: var(--c-cpu);
  }
  .cores {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(112px, 1fr));
    gap: 8px;
    margin-top: 12px;
  }
  .core {
    border: 1px solid var(--border);
    background: var(--surface);
    border-radius: 10px;
    padding: 7px 9px 5px;
  }
  .core-top {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
    margin-bottom: 2px;
  }
  .core-val {
    font-weight: 650;
    color: var(--text);
  }
  .mem-card {
    display: flex;
    flex-direction: column;
  }
  .mem-top {
    display: flex;
    align-items: center;
    gap: 18px;
    margin: 4px 0 12px;
    flex-wrap: wrap;
  }
  .donut-big {
    font-family: var(--font-display);
    font-size: 25px;
    font-weight: 650;
    letter-spacing: -0.02em;
    line-height: 1.1;
  }
  .mem-list {
    flex: 1;
    min-width: 170px;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .kv {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 12px;
    font-size: 12.5px;
    color: var(--text-dim);
  }
  .kv b {
    color: var(--text);
    font-weight: 600;
    white-space: nowrap;
  }
  .sys-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px 16px;
  }
  .sys-item {
    display: flex;
    flex-direction: column;
    gap: 1px;
    font-size: 12.5px;
    min-width: 0;
  }
  .sys-item .faint {
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    font-weight: 600;
  }
  .sys-item b {
    font-weight: 550;
  }
  .sys-wide {
    grid-column: 1 / -1;
  }
  .gpu-list {
    margin-top: 10px;
    padding-top: 8px;
    border-top: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .top-table th {
    position: static;
    background: transparent;
    backdrop-filter: none;
    padding-left: 8px;
  }
  .top-table td {
    padding: 7px 8px;
  }
  .heat-wrap {
    display: inline-block;
    padding: 2px 8px;
    border-radius: 6px;
    min-width: 58px;
    text-align: right;
    font-weight: 550;
  }
</style>
