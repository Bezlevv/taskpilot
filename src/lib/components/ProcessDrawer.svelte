<script lang="ts">
  import { untrack } from "svelte";
  import { fade, fly } from "svelte/transition";
  import { api, errText } from "$lib/api";
  import { sys } from "$lib/system.svelte";
  import type { ProcessDetails, ProcessInfo } from "$lib/types";
  import { bytes, cpuTime, dateTime, int, PRIORITY_LABELS, pct } from "$lib/format";
  import { toast, toastError } from "$lib/toast.svelte";
  import Icon from "./Icon.svelte";
  import Monogram from "./Monogram.svelte";

  let {
    pid,
    proc = null,
    onclose,
    onrequestkill,
  }: {
    pid: number | null;
    proc?: ProcessInfo | null;
    onclose: () => void;
    onrequestkill: (pid: number, name: string, tree: boolean) => void;
  } = $props();

  let details = $state<ProcessDetails | null>(null);
  let error = $state("");
  let loading = $state(false);
  let gone = $state(false);
  let priority = $state("");
  let suspending = $state(false);
  let reqId = 0;

  let live = $derived(proc && pid !== null && proc.pid === pid ? proc : null);
  let name = $derived(live?.name ?? details?.name ?? "Процесс");
  let iconPath = $derived(live?.path ?? details?.path ?? null);
  let suspended = $derived(live?.suspended ?? false);

  $effect(() => {
    const cur = pid;
    const stamp = sys.snapshot?.timestampMs ?? 0;
    void stamp;
    untrack(() => {
      if (cur === null) {
        reqId++;
        details = null;
        error = "";
        gone = false;
        loading = false;
        priority = "";
        return;
      }
      if (gone && details?.pid === cur) return;
      void load(cur);
    });
  });

  async function load(p: number) {
    const id = ++reqId;
    if (!details || details.pid !== p) {
      loading = true;
      error = "";
      gone = false;
      details = null;
    }
    try {
      const d = await api.getProcessDetails(p);
      if (id !== reqId) return;
      details = d;
      priority = d.priority;
      error = "";
      gone = false;
    } catch (e) {
      if (id !== reqId) return;
      error = errText(e);
      if (/не найден/i.test(error)) gone = true;
    } finally {
      if (id === reqId) loading = false;
    }
  }

  async function changePriority(v: string) {
    if (pid === null) return;
    try {
      await api.setPriority(pid, v);
      priority = v;
      toast("ok", `Приоритет изменён: ${PRIORITY_LABELS[v] ?? v}`);
    } catch (e) {
      toastError(e);
      priority = details?.priority ?? priority;
    }
  }

  async function toggleSuspend() {
    if (pid === null) return;
    suspending = true;
    const want = !suspended;
    try {
      await api.suspendProcess(pid, want);
      toast("ok", want ? "Процесс приостановлен." : "Процесс возобновлён.");
    } catch (e) {
      toastError(e);
    } finally {
      suspending = false;
    }
  }

  async function openLocation() {
    const p = details?.path ?? live?.path;
    if (!p) return;
    try {
      await api.openFileLocation(p);
    } catch (e) {
      toastError(e);
    }
  }

  async function copyCmd() {
    const text = details?.cmdline ?? details?.path ?? "";
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      toast("ok", "Скопировано в буфер обмена.");
    } catch {
      toast("err", "Не удалось скопировать.");
    }
  }
</script>

{#if pid !== null}
  <div class="drawer-backdrop" transition:fade={{ duration: 150 }} onclick={onclose} role="presentation"></div>
  <aside class="drawer" transition:fly={{ x: 48, duration: 220 }} aria-label="Свойства процесса">
    <div class="drawer-head">
      <Monogram name={name} path={iconPath} size={40} />
      <div style="min-width: 0; flex: 1">
        <div class="drawer-name ellipsis" title={name}>{name}</div>
        <div class="faint mono">PID {pid}{details ? ` · ${details.arch}` : ""}</div>
      </div>
      <button class="btn btn-ghost btn-icon" onclick={onclose} aria-label="Закрыть">
        <Icon name="x" size={16} />
      </button>
    </div>

    <div class="drawer-actions">
      <button
        class="btn btn-danger-ghost btn-sm"
        disabled={gone}
        onclick={() => onrequestkill(pid, name, false)}
      >
        <Icon name="stop" size={13} /> Завершить
      </button>
      <button class="btn btn-sm" disabled={gone || suspending} onclick={toggleSuspend}>
        <Icon name={suspended ? "play" : "pause"} size={13} />
        {suspended ? "Возобновить" : "Приостановить"}
      </button>
      <button class="btn btn-sm" disabled={!iconPath} onclick={openLocation}>
        <Icon name="folder" size={13} /> Папка
      </button>
    </div>

    {#if error}
      <div class="banner {gone ? 'banner-warn' : 'banner-err'}" style="margin: 0 0 10px">
        <Icon name="alert" size={15} />
        <span>{gone ? "Процесс завершён — данные ниже устарели." : error}</span>
      </div>
    {/if}

    {#if loading && !details}
      <div class="empty"><div class="spinner spinner-lg"></div><div class="empty-sub">Загрузка сведений…</div></div>
    {:else if details}
      <div class="drawer-body" class:stale={gone}>
        <section>
          <div class="sec-title">Основное</div>
          <div class="kv"><span>Пользователь</span><b class="ellipsis" title={details.user ?? ""}>{details.user ?? "—"}</b></div>
          <div class="kv">
            <span>Права</span>
            <b>
              {#if details.elevated === true}
                <span class="chip chip-warn"><Icon name="shield" size={11} /> Администратор</span>
              {:else if details.elevated === false}
                <span class="chip">Обычные</span>
              {:else}
                —
              {/if}
            </b>
          </div>
          <div class="kv">
            <span>Приоритет</span>
            <b>
              <select class="tp-select" bind:value={priority} onchange={(e) => changePriority(e.currentTarget.value)} disabled={pid === 0 || pid === 4}>
                {#each Object.entries(PRIORITY_LABELS) as [k, label] (k)}
                  <option value={k}>{label}</option>
                {/each}
              </select>
            </b>
          </div>
          <div class="kv"><span>Запущен</span><b class="num">{dateTime(details.startTimeMs)}</b></div>
          <div class="kv"><span>Время ЦП</span><b class="num">{cpuTime(details.cpuTimeMs)}</b></div>
          <div class="kv"><span>Потоков / дескрипторов</span><b class="num">{int(details.threads)} / {int(details.handles)}</b></div>
          <div class="kv"><span>Сеанс / родительский PID</span><b class="num">{details.sessionId} / {details.parentPid}</b></div>
          <div class="kv"><span>Загрузка ЦП / GPU</span><b class="num">{pct(live?.cpuPct ?? 0)} / {pct(details.gpuPct)}</b></div>
        </section>

        <section>
          <div class="sec-title">Память</div>
          <div class="kv"><span>Рабочий набор</span><b class="num">{bytes(details.workingSet)}</b></div>
          <div class="kv"><span>Приватные байты</span><b class="num">{bytes(details.privateBytes)}</b></div>
          <div class="kv"><span>Пиковый рабочий набор</span><b class="num">{bytes(details.peakWorkingSet)}</b></div>
          <div class="kv"><span>Виртуальный размер</span><b class="num">{bytes(details.virtualSize)}</b></div>
          <div class="kv"><span>Ошибок страниц</span><b class="num">{int(details.pageFaults)}</b></div>
        </section>

        <section>
          <div class="sec-title">Ввод-вывод</div>
          <div class="kv"><span>Прочитано</span><b class="num">{bytes(details.readBytes)}</b></div>
          <div class="kv"><span>Записано</span><b class="num">{bytes(details.writeBytes)}</b></div>
          <div class="kv"><span>Прочие операции</span><b class="num">{bytes(details.otherBytes)}</b></div>
        </section>

        <section>
          <div class="sec-title">Расположение</div>
          <div class="path mono" title={details.path ?? ""}>{details.path ?? "Путь недоступен (нет прав или системный процесс)"}</div>
          {#if details.cmdline}
            <div class="sec-title" style="margin-top: 10px">Командная строка</div>
            <div class="path mono">{details.cmdline}</div>
            <button class="btn btn-sm" style="margin-top: 8px" onclick={copyCmd}>
              <Icon name="check" size={13} /> Копировать командную строку
            </button>
          {/if}
        </section>
      </div>
    {/if}
  </aside>
{/if}

<style>
  .drawer-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(4, 6, 12, 0.4);
    z-index: 60;
    backdrop-filter: blur(2px);
  }
  .drawer {
    position: fixed;
    top: 0;
    right: 0;
    bottom: 0;
    width: min(430px, 92vw);
    z-index: 61;
    background: var(--bg-soft);
    border-left: 1px solid var(--border-strong);
    box-shadow: -24px 0 60px -20px rgba(0, 0, 0, 0.65);
    display: flex;
    flex-direction: column;
    padding: 16px 16px 10px;
  }
  .drawer-head {
    display: flex;
    align-items: center;
    gap: 11px;
    margin-bottom: 12px;
  }
  .drawer-name {
    font-family: var(--font-display);
    font-weight: 650;
    font-size: 16px;
    letter-spacing: -0.01em;
  }
  .drawer-actions {
    display: flex;
    gap: 7px;
    flex-wrap: wrap;
    margin-bottom: 12px;
  }
  .drawer-body {
    overflow-y: auto;
    flex: 1;
    min-height: 0;
    font-size: 12.5px;
    padding-right: 4px;
  }
  .drawer-body.stale {
    opacity: 0.6;
  }
  .sec-title {
    font-size: 11px;
    font-weight: 650;
    letter-spacing: 0.07em;
    text-transform: uppercase;
    color: var(--text-faint);
    margin: 0 0 6px;
  }
  .drawer-body section {
    margin-top: 16px;
  }
  .drawer-body section:first-child {
    margin-top: 0;
  }
  .kv {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 5px 0;
    border-bottom: 1px solid var(--border);
    color: var(--text-dim);
  }
  .kv:last-child {
    border-bottom: 0;
  }
  .kv b {
    color: var(--text);
    font-weight: 550;
    text-align: right;
    min-width: 0;
  }
  .kv b :global(.tp-select) {
    max-width: 190px;
  }
  .path {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 9px;
    padding: 8px 10px;
    word-break: break-all;
    color: var(--text-dim);
    line-height: 1.5;
    user-select: text;
  }
</style>
