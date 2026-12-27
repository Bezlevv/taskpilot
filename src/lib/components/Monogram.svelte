<script lang="ts">
  import { sys } from "$lib/system.svelte";

  let { name, path = null, size = 24 }: { name: string; path?: string | null; size?: number } = $props();

  let icon = $derived(path ? sys.icons[path] : undefined);

  let text = $derived.by(() => {
    const base = name.replace(/\.(exe|com|bat|cmd|msi|dll|scr)$/i, "");
    const parts = base.split(/[\s_\-\.]+/).filter(Boolean);
    if (parts.length >= 2) return (parts[0][0] + parts[1][0]).toUpperCase();
    return base.slice(0, 2).toUpperCase() || "?";
  });

  let hue = $derived.by(() => {
    let h = 0;
    for (const ch of name) h = (h * 31 + ch.codePointAt(0)!) % 360;
    return h;
  });
</script>

{#if icon}
  <img src={icon} alt="" class="mi-img" style="width:{size}px;height:{size}px" draggable="false" />
{:else}
  <span
    class="mi-mono"
    style="width:{size}px;height:{size}px;font-size:{Math.max(9, Math.round(size * 0.42))}px;background:linear-gradient(135deg, hsl({hue} 60% 46%), hsl({(hue + 42) % 360} 60% 36%))"
    >{text}</span
  >
{/if}

<style>
  .mi-img {
    border-radius: 5px;
    object-fit: contain;
    flex: none;
    display: block;
  }
  .mi-mono {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 6px;
    color: #fff;
    font-weight: 700;
    letter-spacing: 0.02em;
    flex: none;
    line-height: 1;
    user-select: none;
  }
</style>
