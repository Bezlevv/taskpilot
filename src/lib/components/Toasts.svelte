<script lang="ts">
  import { toasts, dismiss } from "$lib/toast.svelte";
  import { t } from "$lib/i18n.svelte";
  import Icon from "./Icon.svelte";
</script>

<div class="toasts" aria-live="polite">
  {#each toasts as t2 (t2.id)}
    <div class="toast toast-{t2.kind}">
      <Icon name={t2.kind === "ok" ? "check" : t2.kind === "err" ? "alert" : "info"} size={16} />
      <div class="toast-text">{t2.text}</div>
      <button onclick={() => dismiss(t2.id)} aria-label={t("common.dismiss")}>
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
