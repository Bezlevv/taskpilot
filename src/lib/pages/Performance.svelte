<script lang="ts">
  import { sys } from "$lib/system.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Sparkline from "$lib/components/Sparkline.svelte";
  import Donut from "$lib/components/Donut.svelte";
  import { bytes, int, pct, rate, uptime } from "$lib/format";

  let snap = $derived(sys.snapshot);
  let h = $derived(sys.history);

  let cpu = $derived(snap?.cpu.totalPct ?? 0);
  let mem = $derived(snap?.memory);
  let diskTotal = $derived(snap?.disks.find((d) => d.name === "_Total") ?? null);
  let disks = $derived(snap?.disks.filter((d) => d.name !== "_Total") ?? []);
  let netRx = $derived(snap ? snap.network.reduce((a, n) => a + n.rxBps, 0) : 0);
  let netTx = $derived(snap ? snap.network.reduce((a, n) => a + n.txBps, 0) : 0);
  let commitPct = $derived(mem && mem.commitTotal > 0 ? (mem.commitUsed / mem.commitTotal) * 100 : 0);
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1 class="page-title">Производительность</h1>
      <div class="page-sub">
        {#if snap}
          <span>Наблюдение в реальном времени</span>
          <span class="faint">·</span>
          <span class="num">{snap.system.logicalCores} логических ядер</span>
          <span class="faint">·</span>
          <span>работает {uptime(snap.uptimeSecs)}</span>
        {:else}
          <span>Ожидание данных…</span>
        {/if}
      </div>
    </div>
    <div class="head-actions">
      <button class="btn btn-sm" class:btn-primary={sys.paused} onclick={() => (sys.paused = !sys.paused)}>
        <Icon name={sys.paused ? "play" : "pause"} size={13} />
        {sys.paused ? "Продолжить" : "Пауза"}
      </button>
    </div>
  </div>

  {#if !snap}
    <div class="card empty">
      <div class="spinner spinner-lg"></div>
      <div class="empty-title">Собираем данные…</div>
    </div>
  {:else}
    <!-- CPU -->
    <section class="card card-pad" style="margin-bottom: var(--gap)">
      <div class="row" style="align-items: flex-start; margin-bottom: 6px">
        <div>
          <div class="card-title"><span class="icon-dot" style="background: var(--c-cpu)"></span>Процессор</div>
          <div class="big-num num" style="color: var(--c-cpu)">{pct(cpu)}</div>
          <div class="muted ellipsis" style="max-width: 640px" title={snap.system.cpuName}>{snap.system.cpuName}</div>
        </div>
        <span class="spacer"></span>
        <div class="row" style="gap: 16px; align-items: flex-start; flex-wrap: wrap">
          <div class="mini-stat">
            <span class="faint">Ядра</span>
            <b class="num">{snap.system.physicalCores} / {snap.system.logicalCores}</b>
            <span class="faint" style="font-size: 11px">физ. / лог.</span>
          </div>
          <div class="mini-stat">
            <span class="faint">Потоки ОС</span>
            <b class="num">{int(mem?.threadCount ?? 0)}</b>
            <span class="faint" style="font-size: 11px">в системе</span>
          </div>
          <div class="mini-stat">
            <span class="faint">Дескрипторы</span>
            <b class="num">{int(mem?.handleCount ?? 0)}</b>
            <span class="faint" style="font-size: 11px">открыто</span>
          </div>
        </div>
      </div>
      <Sparkline data={h.cpu} color="var(--c-cpu)" height={120} max={100} floorMax={10} grid />
      <div class="cores" style="margin-top: 14px">
        {#each snap.cpu.perCore as v, i (i)}
          <div class="core">
            <div class="core-top">
              <span class="faint">Ядро {i}</span>
              <span class="num core-val">{pct(v, 0)}</span>
            </div>
            <Sparkline data={h.perCore[i] ?? []} color="var(--c-cpu)" height={36} max={100} floorMax={8} fill={false} strokeWidth={1.7} />
          </div>
        {/each}
      </div>
    </section>

    <!-- Memory + Disks -->
    <div class="grid grid-2" style="margin-bottom: var(--gap)">
      <section class="card card-pad">
        <div class="card-title" style="margin-bottom: 10px"><span class="icon-dot" style="background: var(--c-mem)"></span>Память</div>
        <div class="mem-row">
          <Donut value={mem?.usedPct ?? 0} size={142} stroke={12} color="var(--c-mem)">
            <div class="donut-big num">{pct(mem?.usedPct ?? 0, 0)}</div>
            <div class="faint" style="font-size: 11px">занято</div>
          </Donut>
          <div class="kv-list">
            <div class="kv"><span>Используется</span><b class="num">{bytes(mem?.used ?? 0)}</b></div>
            <div class="kv"><span>Доступно</span><b class="num">{bytes(mem?.available ?? 0)}</b></div>
            <div class="kv"><span>Всего ОЗУ</span><b class="num">{bytes(mem?.total ?? 0)}</b></div>
            <div class="kv"><span>Кэш</span><b class="num">{bytes(mem?.cache ?? 0)}</b></div>
            <div class="kv">
              <span>Ядро: paged / nonpaged</span>
              <b class="num">{bytes(mem?.kernelPaged ?? 0)} / {bytes(mem?.kernelNonpaged ?? 0)}</b>
            </div>
          </div>
        </div>
        <div style="margin-top: 12px">
          <div class="row" style="font-size: 12px; margin-bottom: 5px">
            <span class="muted">Выделено (коммит)</span>
            <span class="spacer"></span>
            <span class="num muted">{bytes(mem?.commitUsed ?? 0)} из {bytes(mem?.commitTotal ?? 0)}</span>
          </div>
          <div class="bar bar-mem"><i style="width: {Math.min(100, commitPct)}%"></i></div>
        </div>
        <div style="margin-top: 12px">
          <Sparkline data={h.memPct} color="var(--c-mem)" height={54} max={100} floorMax={20} grid />
        </div>
      </section>

      <section class="card card-pad">
        <div class="card-title" style="margin-bottom: 10px"><span class="icon-dot" style="background: var(--c-disk)"></span>Диски</div>
        {#if diskTotal}
          <div class="row" style="align-items: baseline; gap: 12px">
            <div class="big-num num" style="color: var(--c-disk); font-size: 28px">{pct(diskTotal.activePct, 0)}</div>
            <span class="muted" style="font-size: 12px">активность · чтение {rate(diskTotal.readBps)} · запись {rate(diskTotal.writeBps)}</span>
          </div>
          <Sparkline data={h.diskActive} color="var(--c-disk)" height={54} max={100} floorMax={10} grid />
          <div class="disk-list">
            {#each disks as d (d.name)}
              <div class="disk-row">
                <span class="ellipsis disk-name" title={d.name}>{d.name}</span>
                <span class="num disk-pct">{pct(d.activePct, 0)}</span>
                <span class="num faint" style="min-width: 88px; text-align: right">Ч {rate(d.readBps)}</span>
                <span class="num faint" style="min-width: 88px; text-align: right">З {rate(d.writeBps)}</span>
                <div class="bar bar-disk disk-bar"><i style="width: {Math.min(100, d.activePct)}%"></i></div>
              </div>
            {:else}
              <div class="empty-sub" style="padding: 12px 0">Нет данных по отдельным дискам</div>
            {/each}
          </div>
        {:else}
          <div class="empty">
            <Icon name="disk" size={22} />
            <div class="empty-sub">Счётчики дисков недоступны (PDH не вернул данные)</div>
          </div>
        {/if}
      </section>
    </div>

    <!-- Network + GPU -->
    <div class="grid grid-2">
      <section class="card card-pad">
        <div class="card-title" style="margin-bottom: 10px"><span class="icon-dot" style="background: var(--c-net)"></span>Сеть</div>
        <div class="row" style="gap: 18px; flex-wrap: wrap; margin-bottom: 6px">
          <div>
            <div class="muted" style="font-size: 11.5px">Получение</div>
            <div class="net-val num ok-text">{rate(netRx)}</div>
          </div>
          <div>
            <div class="muted" style="font-size: 11.5px">Отдача</div>
            <div class="net-val num warn-text">{rate(netTx)}</div>
          </div>
        </div>
        <Sparkline data={h.netRx} color="var(--c-net)" height={52} floorMax={1024} grid />
        <Sparkline data={h.netTx} color="var(--c-disk)" height={34} floorMax={1024} />
        <div class="adapter-list">
          {#each snap.network as a (a.name)}
            <div class="adapter-row">
              <span class="ellipsis adapter-name" title={a.name}>{a.name}</span>
              {#if a.linkMbps > 0}<span class="chip">{a.linkMbps} Мбит/с</span>{/if}
              <span class="spacer"></span>
              <span class="num ok-text" style="font-size: 12px">↓ {rate(a.rxBps)}</span>
              <span class="num warn-text" style="font-size: 12px">↑ {rate(a.txBps)}</span>
            </div>
          {:else}
            <div class="empty-sub" style="padding: 10px 0">Активные сетевые адаптеры не найдены</div>
          {/each}
        </div>
      </section>

      <section class="card card-pad">
        <div class="card-title" style="margin-bottom: 10px"><span class="icon-dot" style="background: var(--c-gpu)"></span>Графический процессор</div>
        {#if snap.gpus.length > 0}
          {#each snap.gpus as g, gi (g.luid)}
            <div class={gi > 0 ? "gpu-block" : ""}>
              <div class="row" style="margin-bottom: 4px">
                <span class="ellipsis" style="font-weight: 600" title={g.name}>{g.name}</span>
                <span class="spacer"></span>
                <span class="big-num num" style="color: var(--c-gpu); font-size: 26px">{pct(g.utilizationPct, 0)}</span>
              </div>
              {#if gi === 0}
                <Sparkline data={h.gpuUtil} color="var(--c-gpu)" height={52} max={100} floorMax={10} grid />
              {/if}
              <div class="kv" style="margin-top: 8px">
                <span>Выделенная видеопамять</span>
                <b class="num">
                  {bytes(g.dedicatedUsed)}{#if g.dedicatedTotal > 0} / {bytes(g.dedicatedTotal)}{/if}
                </b>
              </div>
              {#if g.dedicatedTotal > 0}
                <div class="bar bar-gpu" style="margin: 4px 0 8px">
                  <i style="width: {Math.min(100, (g.dedicatedUsed / g.dedicatedTotal) * 100)}%"></i>
                </div>
              {/if}
              <div class="kv">
                <span>Разделяемая память</span>
                <b class="num">{bytes(g.sharedUsed)}</b>
              </div>
            </div>
          {/each}
        {:else}
          <div class="empty">
            <Icon name="gpu" size={22} />
            <div class="empty-sub">Счётчики GPU недоступны на этом устройстве или драйвер не публикует производительность</div>
          </div>
        {/if}
      </section>
    </div>
  {/if}
</div>

<style>
  .big-num {
    font-family: var(--font-display);
    font-size: 36px;
    font-weight: 650;
    letter-spacing: -0.02em;
    line-height: 1.1;
    margin: 3px 0 2px;
  }
  .mini-stat {
    display: flex;
    flex-direction: column;
    font-size: 12px;
    gap: 1px;
  }
  .mini-stat b {
    font-size: 15px;
    font-weight: 650;
  }
  .cores {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(118px, 1fr));
    gap: 8px;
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
  .mem-row {
    display: flex;
    align-items: center;
    gap: 18px;
    flex-wrap: wrap;
  }
  .donut-big {
    font-family: var(--font-display);
    font-size: 25px;
    font-weight: 650;
    letter-spacing: -0.02em;
    line-height: 1.1;
  }
  .kv-list {
    flex: 1;
    min-width: 190px;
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
  .disk-list {
    margin-top: 10px;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .disk-row {
    display: grid;
    grid-template-columns: minmax(70px, 1fr) 44px 92px 92px;
    gap: 8px;
    align-items: center;
    font-size: 12px;
  }
  .disk-name {
    font-weight: 550;
  }
  .disk-pct {
    font-weight: 650;
    text-align: right;
  }
  .disk-bar {
    grid-column: 1 / -1;
    height: 4px;
    margin-top: -2px;
  }
  .net-val {
    font-family: var(--font-display);
    font-size: 22px;
    font-weight: 650;
    letter-spacing: -0.01em;
  }
  .adapter-list {
    margin-top: 10px;
    padding-top: 8px;
    border-top: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .adapter-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
  }
  .adapter-name {
    max-width: 230px;
    font-weight: 550;
  }
  .gpu-block {
    margin-top: 14px;
    padding-top: 12px;
    border-top: 1px solid var(--border);
  }
</style>
