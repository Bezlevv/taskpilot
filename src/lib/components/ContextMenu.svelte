<script lang="ts">
  import Icon from "./Icon.svelte";

  export interface CtxItem {
    label?: string;
    icon?: string;
    danger?: boolean;
    disabled?: boolean;
    sep?: boolean;
    header?: string;
    action?: () => void;
  }

  let { x = 0, y = 0, items = [], onclose }: { x?: number; y?: number; items: CtxItem[]; onclose: () => void } = $props();

  let el = $state<HTMLDivElement | null>(null);
  let pos = $state({ x, y });

  $effect(() => {
    const wantX = x;
    const wantY = y;
    if (!el) return;
    const r = el.getBoundingClientRect();
    const px = Math.max(8, Math.min(wantX, window.innerWidth - r.width - 8));
    const py = Math.max(8, Math.min(wantY, window.innerHeight - r.height - 8));
    pos = { x: px, y: py };
  });

  function keydown(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
  }
</script>

<svelte:window onclick={() => onclose()} onkeydown={keydown} />

<div
  class="ctx-menu"
  bind:this={el}
  style="left:{pos.x}px; top:{pos.y}px; visibility: {el ? 'visible' : 'hidden'}"
  onclick={(e) => e.stopPropagation()}
  oncontextmenu={(e) => e.preventDefault()}
  role="menu"
>
  {#each items as it}
    {#if it.sep}
      <div class="ctx-sep"></div>
    {:else if it.header}
      <div class="ctx-label">{it.header}</div>
    {:else}
      <button
        class="ctx-item"
        class:danger={it.danger}
        disabled={it.disabled}
        role="menuitem"
        onclick={() => {
          onclose();
          it.action?.();
        }}
      >
        {#if it.icon}<Icon name={it.icon} size={15} />{/if}
        <span>{it.label}</span>
      </button>
    {/if}
  {/each}
</div>
