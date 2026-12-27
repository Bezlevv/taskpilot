<script lang="ts">
  import { api, errText } from "$lib/api";
  import type { StartupItem } from "$lib/types";
  import { toast, toastError } from "$lib/toast.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Toggle from "$lib/components/Toggle.svelte";

  let items = $state<StartupItem[]>([]);
  let loading = $state(true);
  let error = $state("");
  let query = $state("");
  let busy = $state<Record<string, boolean>>({});

  function keyOf(it: StartupItem) {
    return `${it.hive}|${it.location}|${it.is32bit ? 1 : 0}|${it.name}`;
  }

  async function load() {
    loading = true;
    try {
      items = await api.getStartup();
      error = "";
    } catch (e) {
      error = errText(e);
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    void load();
  });

  let rows = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items;
    return items.filter(
      (it) =>
        it.name.toLowerCase().includes(q) ||
        it.command.toLowerCase().includes(q) ||
        it.sourceLabel.toLowerCase().includes(q),
    );
  });

  let enabledCount = $derived(items.filter((i) => i.enabled).length);

  async function toggle(it: StartupItem, value: boolean) {
    const k = keyOf(it);
    busy[k] = true;
    try {
      await api.setStartup(it, value);
      const idx = items.findIndex((x) => keyOf(x) === k);
      if (idx >= 0) items[idx] = { ...items[idx], enabled: value };
      toast("ok", value ? `Автозагрузка включена: ${it.name}` : `Автозагрузка отключена: ${it.name}`);
    } catch (e) {
      toastError(e);
    } finally {
      delete busy[k];
      busy = { ...busy };
    }
  }

  function displayName(it: StartupItem): string {
    if (it.location === "StartupFolder" && it.name.toLowerCase().endsWith(".lnk")) {
      return it.name.slice(0, -4);
    }
    return it.name;
  }

  function sourceChipClass(it: StartupItem): string {
    if (it.location === "StartupFolder") return "chip-net";
    if (it.hive === "HKCU") return "chip-accent";
    return "chip-warn";
  }
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1 class="page-title">Автозагрузка</h1>
      <div class="page-sub">
        <span>Программы, запускаемые при входе в систему</span>
        <span class="faint">·</span>
        <span>включено <b class="num" style="color: var(--text)">{enabledCount}</b> из <b class="num" style="color: var(--text)">{items.length}</b></span>
      </div>
    </div>
    <div class="head-actions">
      <button class="btn btn-sm" onclick={load} disabled={loading}>
        <Icon name="refresh" size={13} /> Обновить
      </button>
    </div>
  </div>

  {#if error}
    <div class="banner banner-err"><Icon name="alert" size={15} /><span>{error}</span></div>
  {/if}

  <div class="toolbar">
    <div class="input" style="flex: 1; max-width: 380px">
      <Icon name="search" size={15} />
      <input bind:value={query} placeholder="Поиск по названию или команде…" aria-label="Поиск в автозагрузке" />
      {#if query}
        <button class="clear-btn" onclick={() => (query = "")} aria-label="Очистить"><Icon name="x" size={13} /></button>
      {/if}
    </div>
    <span class="faint" style="font-size: 12px">
      Выключение не удаляет запись — Windows просто пропускает её при входе (как в диспетчере задач)
    </span>
  </div>

  <div class="card" style="overflow: hidden">
    <div class="table-wrap">
      <table class="tp-table tbl-fixed">
        <thead>
          <tr>
            <th style="width: 54px" class="num">Вкл</th>
            <th style="width: 222px">Название</th>
            <th>Команда запуска</th>
            <th style="width: 196px">Источник</th>
          </tr>
        </thead>
        <tbody>
          {#each rows as it (keyOf(it))}
            <tr class:disabled-row={!it.enabled}>
              <td class="num">
                <Toggle checked={it.enabled} disabled={!!busy[keyOf(it)]} label={`Автозагрузка: ${it.name}`} onchange={(v) => toggle(it, v)} />
              </td>
              <td>
                <span class="cell-ellipsis" style="font-weight: 550" title={it.name}>{displayName(it)}</span>
              </td>
              <td>
                <span class="mono cell-ellipsis" style="color: var(--text-dim)" title={it.command}>{it.command}</span>
              </td>
              <td>
                <span class="chip {sourceChipClass(it)}">{it.sourceLabel}</span>
              </td>
            </tr>
          {:else}
            <tr>
              <td colspan="4">
                <div class="empty">
                  {#if loading}
                    <div class="spinner spinner-lg"></div>
                    <div class="empty-title">Читаем реестр и папки автозагрузки…</div>
                  {:else}
                    <Icon name="startup" size={22} />
                    <div class="empty-title">Записи автозагрузки не найдены</div>
                    <div class="empty-sub">Нет программ, запускаемых при входе в систему</div>
                  {/if}
                </div>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>
</div>

<style>
  .disabled-row td:not(:first-child) {
    opacity: 0.55;
  }
</style>
