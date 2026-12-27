<script lang="ts">
  import { sys } from "$lib/system.svelte";
  import { settings } from "$lib/settings.svelte";
  import { api } from "$lib/api";
  import { pct, rate } from "$lib/format";
  import { t } from "$lib/i18n.svelte";
  import Icon from "./Icon.svelte";

  let pill = $state<HTMLDivElement | null>(null);
  let snap = $derived(sys.snapshot);
  let chips = $derived(settings.taskbar.chips);
  let kind = $derived(settings.taskbar.widget);
  let tb = $derived(snap?.disks.find((d) => d.name === "_Total") ?? null);
  let netRx = $derived(snap ? snap.network.reduce((a, n) => a + n.rxBps, 0) : 0);
  let netTx = $derived(snap ? snap.network.reduce((a, n) => a + n.txBps, 0) : 0);
  let gpu = $derived(snap?.gpus[0] ?? null);
  let anyChip = $derived(
    chips.cpu || chips.memory || chips.net || chips.disk || (chips.gpu && !!snap?.gpuAvailable),
  );

  let lastW = 0;
  function reportWidth() {
    if (!pill) return;
    const w = Math.ceil(pill.getBoundingClientRect().width) + 2;
    if (w > 40 && Math.abs(w - lastW) >= 2) {
      lastW = w;
      void api.taskbarWidgetSize(w).catch(() => {});
    }
  }

  $effect(() => {
    // Re-measure whenever the displayed widget kind changes.
    void kind;
    if (!pill) return;
    requestAnimationFrame(() => reportWidth());
  });

  $effect(() => {
    if (!pill) return;
    const ro = new ResizeObserver(() => reportWidth());
    ro.observe(pill);
    reportWidth();
    return () => ro.disconnect();
  });
</script>

<div class="tb-wrap">
  <div class="tb-pill" bind:this={pill}>
    {#if kind === "cpu"}
      <span class="tb-chip">
        <Icon name="cpu" size={13} />
        <span class="tb-label">{t("taskbar.label.cpu")}</span>
        <b class="num" style="color: var(--c-cpu)">{snap ? pct(snap.cpu.totalPct) : "…"}</b>
      </span>
    {:else if kind === "memory"}
      <span class="tb-chip">
        <Icon name="memory" size={13} />
        <span class="tb-label">{t("taskbar.label.memory")}</span>
        <b class="num" style="color: var(--c-mem)">{snap ? pct(snap.memory.usedPct) : "…"}</b>
      </span>
    {:else if kind === "net"}
      <span class="tb-chip">
        <Icon name="network" size={13} />
        <span class="tb-label">{t("taskbar.label.net")}</span>
        <span class="tb-net num">
          <em class="ok-text">↓ {rate(netRx)}</em>
          <em class="warn-text">↑ {rate(netTx)}</em>
        </span>
      </span>
    {:else if kind === "disk"}
      <span class="tb-chip">
        <Icon name="disk" size={13} />
        <span class="tb-label">{t("taskbar.label.disk")}</span>
        <b class="num" style="color: var(--c-disk)">{pct(tb?.activePct ?? 0, 0)}</b>
      </span>
    {:else if kind === "gpu"}
      <span class="tb-chip">
        <Icon name="gpu" size={13} />
        <span class="tb-label">{t("taskbar.label.gpu")}</span>
        <b class="num" style="color: var(--c-gpu)">{snap?.gpuAvailable ? pct(gpu?.utilizationPct ?? 0, 0) : "—"}</b>
      </span>
    {:else}
      {#if chips.cpu}
        <span class="tb-chip">
          <Icon name="cpu" size={13} />
          <b class="num" style="color: var(--c-cpu)">{snap ? pct(snap.cpu.totalPct) : "…"}</b>
        </span>
      {/if}
      {#if chips.memory}
        <span class="tb-chip">
          <Icon name="memory" size={13} />
          <b class="num" style="color: var(--c-mem)">{snap ? pct(snap.memory.usedPct) : "…"}</b>
        </span>
      {/if}
      {#if chips.net}
        <span class="tb-chip">
          <Icon name="network" size={13} />
          <span class="tb-net num">
            <em class="ok-text">↓ {rate(netRx)}</em>
            <em class="warn-text">↑ {rate(netTx)}</em>
          </span>
        </span>
      {/if}
      {#if chips.disk}
        <span class="tb-chip">
          <Icon name="disk" size={13} />
          <b class="num" style="color: var(--c-disk)">{pct(tb?.activePct ?? 0, 0)}</b>
        </span>
      {/if}
      {#if chips.gpu && snap?.gpuAvailable}
        <span class="tb-chip">
          <Icon name="gpu" size={13} />
          <b class="num" style="color: var(--c-gpu)">{pct(gpu?.utilizationPct ?? 0, 0)}</b>
        </span>
      {/if}
      {#if !anyChip}
        <span class="tb-chip tb-brand">TaskPilot</span>
      {/if}
    {/if}
  </div>
</div>

<style>
  .tb-wrap {
    width: 100vw;
    height: 100vh;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0 1px;
    background: transparent;
    user-select: none;
  }
  .tb-pill {
    display: inline-flex;
    align-items: center;
    gap: 11px;
    height: 28px;
    padding: 0 12px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--bg-soft) 84%, transparent);
    border: 1px solid var(--border-strong);
    box-shadow:
      0 4px 14px -6px rgba(0, 0, 0, 0.55),
      inset 0 1px 0 rgba(255, 255, 255, 0.06);
    backdrop-filter: blur(12px);
    font-size: 12px;
    line-height: 1;
    white-space: nowrap;
  }
  .tb-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--text-dim);
  }
  .tb-chip :global(svg) {
    opacity: 0.85;
  }
  .tb-chip b {
    font-weight: 650;
    font-size: 12px;
  }
  .tb-label {
    font-size: 11px;
    font-weight: 550;
    color: var(--text-faint);
    letter-spacing: 0.02em;
  }
  .tb-net {
    display: inline-flex;
    gap: 7px;
    font-size: 11.5px;
    font-weight: 600;
  }
  .tb-net em {
    font-style: normal;
  }
  .tb-brand {
    color: var(--text-dim);
    font-weight: 600;
    letter-spacing: 0.02em;
  }
</style>
