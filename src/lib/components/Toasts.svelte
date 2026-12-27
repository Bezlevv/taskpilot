<script lang="ts">
  import { toasts, dismiss } from "$lib/toast.svelte";
  import Icon from "./Icon.svelte";
</script>

<div class="toasts" aria-live="polite">
  {#each toasts as t (t.id)}
    <div class="toast toast-{t.kind}">
      <Icon name={t.kind === "ok" ? "check" : t.kind === "err" ? "alert" : "info"} size={16} />
      <div class="toast-text">{t.text}</div>
      <button onclick={() => dismiss(t.id)} aria-label="Скрыть">
        <Icon name="x" size={14} />
      </button>
    </div>
  {/each}
</div>

<style>
  .toast-text {
    flex: 1;
    word-break: break-word;
    line-height: 1.4;
  }
</style>
