<script lang="ts">
  import { settings, resetSettings } from "$lib/settings.svelte";
  import { sys } from "$lib/system.svelte";
  import { api } from "$lib/api";
  import { toast, toastError } from "$lib/toast.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Toggle from "$lib/components/Toggle.svelte";

  const widgetList: { key: "cpu" | "memory" | "disk" | "network" | "gpu" | "cores" | "top" | "system"; label: string; desc: string; icon: string }[] = [
    { key: "cpu", label: "Процессор", desc: "График загрузки ЦП и плитка в верхнем ряду", icon: "cpu" },
    { key: "memory", label: "Память", desc: "Кольцевая диаграмма и распределение ОЗУ", icon: "memory" },
    { key: "disk", label: "Диск", desc: "Активность, чтение и запись", icon: "disk" },
    { key: "network", label: "Сеть", desc: "Скорость получения и отдачи по адаптерам", icon: "network" },
    { key: "gpu", label: "Графический процессор", desc: "Загрузка GPU и видеопамять", icon: "gpu" },
    { key: "cores", label: "Графики ядер", desc: "Мини-графики по каждому логическому ядру", icon: "performance" },
    { key: "top", label: "Топ процессов", desc: "Самые ресурсоёмкие процессы", icon: "processes" },
    { key: "system", label: "О системе", desc: "Компьютер, ОС, процессор, время работы", icon: "info" },
  ];

  const intervals = [
    { ms: 500, label: "0,5 с" },
    { ms: 1000, label: "1 с" },
    { ms: 2000, label: "2 с" },
    { ms: 5000, label: "5 с" },
  ];

  let elevating = $state(false);

  async function elevate() {
    elevating = true;
    try {
      await api.relaunchElevated();
    } catch (e) {
      toastError(e);
      elevating = false;
    }
  }

  function reset() {
    resetSettings();
    toast("ok", "Настройки сброшены к значениям по умолчанию.");
  }
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1 class="page-title">Настройки</h1>
      <div class="page-sub"><span>Оформление, обновление данных, виджеты и права доступа</span></div>
    </div>
    <div class="head-actions">
      <button class="btn btn-sm btn-ghost" onclick={reset}><Icon name="restart" size={13} /> Сбросить настройки</button>
    </div>
  </div>

  <div class="grid grid-2" style="align-items: start">
    <!-- Appearance -->
    <section class="card card-pad">
      <div class="card-title" style="margin-bottom: 12px"><span class="icon-dot" style="background: var(--accent)"></span>Оформление</div>

      <div class="set-label">Тема</div>
      <div class="theme-grid">
        <button class="theme-card dark" class:active={settings.theme === "dark"} onclick={() => (settings.theme = "dark")}>
          <div class="theme-preview tp-dark">
            <span class="tp-side"></span>
            <span class="tp-main"><i></i><i></i><i></i></span>
          </div>
          <span class="row" style="gap: 6px"><Icon name="check" size={14} /> Тёмная</span>
        </button>
        <button class="theme-card light" class:active={settings.theme === "light"} onclick={() => (settings.theme = "light")}>
          <div class="theme-preview tp-light">
            <span class="tp-side"></span>
            <span class="tp-main"><i></i><i></i><i></i></span>
          </div>
          <span class="row" style="gap: 6px"><Icon name="check" size={14} /> Светлая</span>
        </button>
      </div>

      <div class="set-label" style="margin-top: 14px">Плотность интерфейса</div>
      <div class="seg">
        <button class:active={settings.density === "comfortable"} onclick={() => (settings.density = "comfortable")}>Комфортная</button>
        <button class:active={settings.density === "compact"} onclick={() => (settings.density = "compact")}>Компактная</button>
      </div>
      <div class="faint hint">Компактный режим уменьшает высоту строк таблиц и отступы — на экран помещается больше процессов.</div>

      <div class="set-label" style="margin-top: 14px">Частота обновления</div>
      <div class="seg">
        {#each intervals as it (it.ms)}
          <button class:active={settings.intervalMs === it.ms} onclick={() => (settings.intervalMs = it.ms)}>{it.label}</button>
        {/each}
      </div>
      <div class="faint hint">Как часто TaskPilot опрашивает процессы, счётчики ЦП/памяти/дисков и GPU. Опрос 1 раз в секунду практически не нагружает систему.</div>

      <div class="switch-row" style="margin-top: 14px">
        <div>
          <div style="font-weight: 550; color: var(--text)">Подтверждать завершение процессов</div>
          <div class="faint" style="font-size: 12px">Показывать диалог перед завершением задачи или дерева процессов</div>
        </div>
        <Toggle bind:checked={settings.confirmKill} label="Подтверждать завершение процессов" />
      </div>
    </section>

    <!-- Widgets -->
    <section class="card card-pad">
      <div class="row" style="margin-bottom: 4px">
        <div class="card-title"><span class="icon-dot" style="background: var(--c-cpu)"></span>Виджеты обзора</div>
        <span class="spacer"></span>
        <span class="faint" style="font-size: 12px">включено {widgetList.filter((w) => settings.widgets[w.key]).length} из {widgetList.length}</span>
      </div>
      <div class="faint hint" style="margin-bottom: 8px">Выберите, какие карточки показывать на вкладке «Обзор». Настройки сохраняются автоматически.</div>
      <div class="widget-list">
        {#each widgetList as w (w.key)}
          <div class="switch-row">
            <div class="row" style="gap: 10px; min-width: 0">
              <span class="w-ic"><Icon name={w.icon} size={15} /></span>
              <div style="min-width: 0">
                <div style="font-weight: 550; color: var(--text)">{w.label}</div>
                <div class="faint ellipsis" style="font-size: 12px">{w.desc}</div>
              </div>
            </div>
            <Toggle bind:checked={settings.widgets[w.key]} label={`Виджет: ${w.label}`} />
          </div>
        {/each}
      </div>
    </section>

    <!-- Admin -->
    <section class="card card-pad">
      <div class="card-title" style="margin-bottom: 10px"><span class="icon-dot" style="background: var(--c-warn)"></span>Права доступа</div>
      {#if sys.snapshot?.elevated}
        <div class="row" style="gap: 10px">
          <span class="chip chip-ok"><Icon name="shield" size={12} /> Права администратора</span>
          <span class="muted" style="font-size: 12.5px">Доступны все действия: службы, записи HKLM, завершение системных процессов.</span>
        </div>
      {:else}
        <div class="row" style="gap: 10px; flex-wrap: wrap">
          <span class="chip"><Icon name="shield" size={12} /> Ограниченные права</span>
          <span class="muted" style="font-size: 12.5px">
            Просмотр работает полностью, но запуск/остановка служб, изменение автозагрузки HKLM и завершение защищённых процессов потребуют повышения прав.
          </span>
        </div>
        <button class="btn btn-primary" style="margin-top: 12px" onclick={elevate} disabled={elevating}>
          {#if elevating}<span class="spinner" style="width: 13px; height: 13px"></span>{/if}
          <Icon name="shield" size={14} /> Перезапустить от имени администратора
        </button>
        <div class="faint hint">Windows покажет запрос UAC. Текущее окно закроется, откроется новое с повышенными правами.</div>
      {/if}
    </section>

    <!-- About -->
    <section class="card card-pad">
      <div class="card-title" style="margin-bottom: 10px"><span class="icon-dot" style="background: var(--c-mem)"></span>О программе</div>
      <div class="row" style="gap: 12px; margin-bottom: 12px">
        <div class="about-logo"><Icon name="bolt" size={22} stroke={2} /></div>
        <div>
          <div style="font-family: var(--font-display); font-weight: 700; font-size: 17px">TaskPilot</div>
          <div class="faint" style="font-size: 12px">Версия 0.1.0 · замена диспетчера задач Windows</div>
        </div>
      </div>
      <div class="row row-wrap" style="gap: 6px; margin-bottom: 12px">
        <span class="chip chip-accent">Rust 1.101</span>
        <span class="chip chip-accent">Tauri 2</span>
        <span class="chip chip-accent">Svelte 5</span>
        <span class="chip chip-accent">TypeScript</span>
        <span class="chip">WebView2</span>
      </div>
      <div class="src-list">
        <div class="src-row"><span class="faint">Процессы</span><span>NtQuerySystemInformation + Win32 API</span></div>
        <div class="src-row"><span class="faint">ЦП и ядра</span><span>SystemProcessorPerformanceInformation</span></div>
        <div class="src-row"><span class="faint">Память</span><span>GlobalMemoryStatusEx + GetPerformanceInfo</span></div>
        <div class="src-row"><span class="faint">Диски и GPU</span><span>PDH-счётчики Windows (PdhAddEnglishCounter)</span></div>
        <div class="src-row"><span class="faint">Видеоадаптеры</span><span>DXGI EnumAdapters1</span></div>
        <div class="src-row"><span class="faint">Сеть</span><span>GetIfTable2 (IP Helper API), GetExtendedTcpTable</span></div>
        <div class="src-row"><span class="faint">Службы</span><span>SCM API (OpenSCManager / EnumServicesStatusEx)</span></div>
        <div class="src-row"><span class="faint">Пользователи</span><span>WTS API (WTSEnumerateSessions)</span></div>
      </div>
    </section>
  </div>
</div>

<style>
  .set-label {
    font-size: 11.5px;
    font-weight: 650;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-dim);
    margin-bottom: 7px;
  }
  .hint {
    font-size: 12px;
    margin-top: 6px;
    line-height: 1.5;
  }
  .theme-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .theme-card {
    border: 1.5px solid var(--border);
    background: var(--surface);
    border-radius: 12px;
    padding: 8px;
    cursor: pointer;
    color: var(--text-dim);
    font: inherit;
    font-size: 12.5px;
    font-weight: 600;
    display: flex;
    flex-direction: column;
    gap: 7px;
    align-items: flex-start;
    transition:
      border-color var(--t-fast),
      background var(--t-fast);
  }
  .theme-card:hover {
    border-color: var(--border-strong);
  }
  .theme-card.active {
    border-color: var(--accent);
    color: var(--text);
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }
  .theme-card :global(svg) {
    opacity: 0;
    color: var(--accent);
  }
  .theme-card.active :global(svg) {
    opacity: 1;
  }
  .theme-preview {
    width: 100%;
    height: 62px;
    border-radius: 8px;
    display: flex;
    overflow: hidden;
    border: 1px solid rgba(127, 127, 127, 0.25);
  }
  .tp-dark {
    background: #0c0f17;
  }
  .tp-light {
    background: #eef1f8;
  }
  .theme-preview .tp-side {
    width: 26%;
    height: 100%;
  }
  .tp-dark .tp-side {
    background: #131826;
  }
  .tp-light .tp-side {
    background: #ffffff;
  }
  .theme-preview .tp-main {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 8px 9px;
  }
  .theme-preview .tp-main i {
    height: 8px;
    border-radius: 4px;
    display: block;
  }
  .tp-dark .tp-main i {
    background: #232a3d;
  }
  .tp-dark .tp-main i:first-child {
    background: linear-gradient(90deg, #7c5cff, #22d3ee);
    width: 55%;
  }
  .tp-light .tp-main i {
    background: #dfe4f0;
  }
  .tp-light .tp-main i:first-child {
    background: linear-gradient(90deg, #7c5cff, #22d3ee);
    width: 55%;
  }
  .switch-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    padding: 8px 0;
    border-bottom: 1px solid var(--border);
  }
  .switch-row:last-child {
    border-bottom: 0;
    padding-bottom: 0;
  }
  .widget-list {
    display: flex;
    flex-direction: column;
  }
  .widget-list .switch-row:first-child {
    border-top: 0;
  }
  .widget-list .switch-row:last-child {
    padding-bottom: 0;
  }
  .w-ic {
    width: 28px;
    height: 28px;
    border-radius: 8px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--surface-2);
    border: 1px solid var(--border);
    color: var(--text-dim);
    flex: none;
  }
  .about-logo {
    width: 44px;
    height: 44px;
    border-radius: 13px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: #fff;
    background: linear-gradient(135deg, #7c5cff, #4f7dfb 55%, #22d3ee);
    box-shadow: 0 8px 20px -8px rgba(124, 92, 255, 0.8);
    flex: none;
  }
  .src-list {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 12px;
  }
  .src-row {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 4px 0;
    border-bottom: 1px dashed var(--border);
  }
  .src-row:last-child {
    border-bottom: 0;
  }
  .src-row span:last-child {
    text-align: right;
    color: var(--text-dim);
  }
</style>
