<script lang="ts">
  interface Props {
    data: number[];
    color?: string;
    height?: number;
    max?: number | null;
    min?: number;
    fill?: boolean;
    strokeWidth?: number;
    grid?: boolean;
    floorMax?: number;
  }

  let {
    data,
    color = "var(--accent)",
    height = 48,
    max = null,
    min = 0,
    fill = true,
    strokeWidth = 2,
    grid = false,
    floorMax = 1,
  }: Props = $props();

  const W = 300;
  const H = 100;
  const uid = $props.id();

  let geo = $derived.by(() => {
    const n = data.length;
    if (n === 0) return { line: "", area: "" };
    const dataMax = Math.max(...data);
    const top = max ?? Math.max(floorMax, dataMax * 1.18);
    const span = Math.max(1e-9, top - min);
    const xs: number[] = [];
    const ys: number[] = [];
    for (let i = 0; i < n; i++) {
      const x = n === 1 ? W : (i / (n - 1)) * W;
      const v = Math.min(top, Math.max(min, data[i]));
      const y = H - ((v - min) / span) * (H - 6) - 3;
      xs.push(x);
      ys.push(y);
    }
    let d = `M ${xs[0].toFixed(2)} ${ys[0].toFixed(2)}`;
    for (let i = 1; i < n; i++) {
      const cx = ((xs[i - 1] + xs[i]) / 2).toFixed(2);
      d += ` C ${cx} ${ys[i - 1].toFixed(2)}, ${cx} ${ys[i].toFixed(2)}, ${xs[i].toFixed(2)} ${ys[i].toFixed(2)}`;
    }
    const area = `${d} L ${xs[n - 1].toFixed(2)} ${H} L ${xs[0].toFixed(2)} ${H} Z`;
    return { line: d, area };
  });
</script>

<svg class="spark" style="height:{height}px" viewBox="0 0 {W} {H}" preserveAspectRatio="none" aria-hidden="true">
  <defs>
    <linearGradient id="sg-{uid}" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color={color} stop-opacity="0.34" />
      <stop offset="100%" stop-color={color} stop-opacity="0" />
    </linearGradient>
  </defs>
  {#if grid}
    <line x1="0" y1={H * 0.25} x2={W} y2={H * 0.25} class="grid-line" />
    <line x1="0" y1={H * 0.5} x2={W} y2={H * 0.5} class="grid-line" />
    <line x1="0" y1={H * 0.75} x2={W} y2={H * 0.75} class="grid-line" />
  {/if}
  {#if fill && geo.area}
    <path d={geo.area} fill="url(#sg-{uid})" />
  {/if}
  {#if geo.line}
    <path
      d={geo.line}
      fill="none"
      stroke={color}
      stroke-width={strokeWidth}
      stroke-linejoin="round"
      stroke-linecap="round"
      vector-effect="non-scaling-stroke"
    />
  {/if}
</svg>

<style>
  .spark {
    width: 100%;
    display: block;
    overflow: visible;
  }
  .grid-line {
    stroke: var(--border);
    stroke-width: 1;
    vector-effect: non-scaling-stroke;
    stroke-dasharray: 3 4;
  }
</style>
