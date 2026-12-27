<script lang="ts">
  import type { Snippet } from "svelte";
  import { t } from "$lib/i18n.svelte";
  import Icon from "./Icon.svelte";

  let {
    open = false,
    title = "",
    size = "md",
    onclose,
    children,
    footer,
  }: {
    open?: boolean;
    title?: string;
    size?: "md" | "lg" | "xl";
    onclose?: () => void;
    children?: Snippet;
    footer?: Snippet;
  } = $props();

  function keydown(e: KeyboardEvent) {
    if (open && e.key === "Escape") {
      e.stopPropagation();
      onclose?.();
    }
  }
</script>

<svelte:window onkeydown={keydown} />

{#if open}
  <div
    class="backdrop"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) onclose?.();
    }}
  >
    <div
      class="modal {size === 'lg' ? 'modal-lg' : size === 'xl' ? 'modal-xl' : ''}"
      role="dialog"
      aria-modal="true"
      aria-label={title}
    >
      <div class="modal-head">
        <h3 class="modal-title">{title}</h3>
        <button class="btn btn-ghost btn-icon" onclick={() => onclose?.()} aria-label={t("common.close")}>
          <Icon name="x" size={16} />
        </button>
      </div>
      <div class="modal-body">{@render children?.()}</div>
      {#if footer}
        <div class="modal-foot">{@render footer()}</div>
      {/if}
    </div>
  </div>
{/if}
