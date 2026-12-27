<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    value = 0,
    size = 132,
    stroke = 11,
    color = "var(--c-mem)",
    track = "var(--track)",
    children,
  }: {
    value?: number;
    size?: number;
    stroke?: number;
    color?: string;
    track?: string;
    children?: Snippet;
  } = $props();

  let r = $derived((size - stroke) / 2);
  let c = $derived(2 * Math.PI * r);
  let v = $derived(Math.max(0, Math.min(100, value)));
  let dash = $derived(`${((c * v) / 100).toFixed(2)} ${c.toFixed(2)}`);
</script>

<div class="donut" style="width:{size}px;height:{size}px">
  <svg width={size} height={size} aria-hidden="true">
    <circle cx={size / 2} cy={size / 2} r={r} fill="none" stroke={track} stroke-width={stroke} />
    <circle
      class="donut-val"
      cx={size / 2}
      cy={size / 2}
      r={r}
      fill="none"
      stroke={color}
      stroke-width={stroke}
      stroke-dasharray={dash}
      stroke-linecap="round"
      transform="rotate(-90 {size / 2} {size / 2})"
    />
  </svg>
  <div class="donut-center">{@render children?.()}</div>
</div>

<style>
  .donut {
    position: relative;
    flex: none;
  }
  .donut svg {
    display: block;
  }
  .donut-val {
    transition: stroke-dasharray 0.5s cubic-bezier(0.4, 0, 0.2, 1);
  }
  .donut-center {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
  }
</style>
