<script lang="ts">
  import { api, errText } from "$lib/api";
  import type { CleanupReport, InstalledApp, Leftover } from "$lib/types";
  import { bytes, dateFromYmd, int } from "$lib/format";
  import { toast, toastError } from "$lib/toast.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Monogram from "$lib/components/Monogram.svelte";
  import Modal from "$lib/components/Modal.svelte";
  import Toggle from "$lib/components/Toggle.svelte";

  type Step = "" | "confirm" | "running" | "leftovers" | "cleaning" | "result";

  let apps = $state<InstalledApp[]>([]);
  let loading = $state(true);
  let error = $state("");
  let query = $state("");
  let sortKey = $state<"name" | "publisher" | "sizeBytes" | "installDate">("name");
  let sortDir = $state<1 | -1>(1);
  let appIcons = $state<Record<string, string>>({});
  const iconsRequested = new Set<string>();

  let step = $state<Step>("");
  let target = $state<InstalledApp | null>(null);
  let quiet = $state(false);
  let busyMsg = $state("");
  let leftovers = $state<Leftover[]>([]);
  let chosen = $state<Record<string, boolean>>({});
  let report = $state<CleanupReport | null>(null);
  let cleanError = $state("");

  function keyOf(l: Leftover) {
    return `${l.kind}|${l.hive}|${l.path}`;
  }

  async function loadApps() {
    loading = true;
    try {
      apps = await api.getApps();
      error = "";
      void loadIcons();
    } catch (e) {
      error = errText(e);
    } finally {
      loading = false;
    }
  }

  async function loadIcons() {
    for (let round = 0; round < 8; round++) {
      const uniq = [
        ...new Set(apps.map((a) => a.iconPath).filter((p) => p && appIcons[p] === undefined && !iconsRequested.has(p))),
      ].slice(0, 100);
      if (uniq.length === 0) break;
      for (const p of uniq) iconsRequested.add(p);
      try {
        const map = await api.getIcons(uniq);
        appIcons = { ...appIcons, ...map };
      } catch {
        break;
      }
    }
  }

  $effect(() => {
    void loadApps();
  });

  function setSort(k: typeof sortKey) {
    if (sortKey === k) sortDir = sortDir === 1 ? -1 : 1;
    else {
      sortKey = k;
      sortDir = k === "sizeBytes" || k === "installDate" ? -1 : 1;
    }
  }

  let rows = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const list = q
      ? apps.filter((a) => a.name.toLowerCase().includes(q) || a.publisher.toLowerCase().includes(q))
      : apps;
    const dir = sortDir;
    const k = sortKey;
    return [...list].sort((a, b) => {
      let cmp = 0;
      if (k === "sizeBytes") cmp = a.sizeBytes - b.sizeBytes;
      else if (k === "installDate") cmp = a.installDate.localeCompare(b.installDate);
      else cmp = a[k].localeCompare(b[k], "ru", { sensitivity: "base" });
      if (cmp === 0) cmp = a.name.localeCompare(b.name);
      return cmp * dir;
    });
  });

  let totalSize = $derived(apps.reduce((a, x) => a + x.sizeBytes, 0));
  let canQuiet = $derived(
    !!target &&
      (!!target.quietUninstallString ||
        target.windowsInstaller ||
        (target.keyId.startsWith("{") && target.keyId.endsWith("}"))),
  );
  let selectedLeftovers = $derived(leftovers.filter((l) => chosen[keyOf(l)]));
  let selectedBytes = $derived(selectedLeftovers.reduce((a, l) => a + l.sizeBytes, 0));

  function startUninstall(app: InstalledApp) {
    target = app;
    quiet = false;
    leftovers = [];
    chosen = {};
    report = null;
    cleanError = "";
    step = "confirm";
  }

  function closeWizard() {
    if (step === "running" || step === "cleaning") return;
    step = "";
    target = null;
    leftovers = [];
    chosen = {};
    report = null;
    cleanError = "";
  }

  async function proceedUninstall() {
    if (!target) return;
    step = "running";
    busyMsg = quiet
      ? "Запущено тихое удаление — дождитесь завершения…"
      : "Запущен деинсталлятор. Завершите удаление в его окне…";
    try {
      await api.launchUninstaller(target.hive, target.keyId, quiet);
      busyMsg = "Поиск оставшихся файлов, папок, ярлыков и записей реестра…";
      const found = await api.scanAppLeftovers(target);
      const name = target.name;
      await loadApps();
      if (found.length === 0) {
        toast("ok", `«${name}» удалён. Остатков не найдено — система чистая.`);
        step = "";
        target = null;
        return;
      }
      leftovers = found;
      const sel: Record<string, boolean> = {};
      for (const l of found) sel[keyOf(l)] = true;
      chosen = sel;
      step = "leftovers";
    } catch (e) {
      toastError(e);
      step = "confirm";
    }
  }

  function toggleAllLeftovers(v: boolean) {
    const sel: Record<string, boolean> = {};
    for (const l of leftovers) sel[keyOf(l)] = v;
    chosen = sel;
  }

  async function removeLeftovers() {
    if (!target) return;
    step = "cleaning";
    cleanError = "";
    try {
      report = await api.cleanupLeftovers(selectedLeftovers);
      step = "result";
      await loadApps();
    } catch (e) {
      cleanError = errText(e);
      step = "leftovers";
    }
  }

  function kindIcon(kind: string): string {
    if (kind === "registry") return "settings";
    if (kind === "dir") return "folder";
    return "apps";
  }

  function kindChip(kind: string): string {
    if (kind === "registry") return "chip-warn";
    if (kind === "dir") return "chip-accent";
    return "chip-net";
  }

  function kindLabel(kind: string): string {
    if (kind === "registry") return "Реестр";
    if (kind === "dir") return "Папка";
    return "Файл";
  }
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1 class="page-title">Приложения</h1>
      <div class="page-sub">
        <span>Установленные программы: <b class="num" style="color: var(--text)">{apps.length}</b></span>
        <span class="faint">·</span>
        <span>оценочный размер {bytes(totalSize)}</span>
        <span class="faint">·</span>
        <span>удаление с полной очисткой остатков</span>
      </div>
    </div>
    <div class="head-actions">
      <button class="btn btn-sm" onclick={loadApps} disabled={loading}><Icon name="refresh" size={13} /> Обновить</button>
    </div>
  </div>

  {#if error}
    <div class="banner banner-err"><Icon name="alert" size={15} /><span>{error}</span></div>
  {/if}

  <div class="toolbar">
    <div class="input" style="flex: 1; max-width: 400px">
      <Icon name="search" size={15} />
      <input bind:value={query} placeholder="Поиск: название или издатель…" aria-label="Поиск приложений" />
      {#if query}
        <button class="clear-btn" onclick={() => (query = "")} aria-label="Очистить"><Icon name="x" size={13} /></button>
      {/if}
    </div>
    <span class="faint" style="font-size: 12px">
      «Удалить» запускает штатный деинсталлятор, затем TaskPilot находит и чистит остатки: папки, кэш, временные файлы, ярлыки и записи реестра
    </span>
  </div>

  <div class="card" style="overflow: hidden">
    <div class="table-wrap">
      <table class="tp-table tbl-fixed">
        <thead>
          <tr>
            <th class="sortable" onclick={() => setSort("name")}>
              Приложение
              {#if sortKey === "name"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable" style="width: 176px" onclick={() => setSort("publisher")}>
              Издатель
              {#if sortKey === "publisher"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable num" style="width: 92px" onclick={() => setSort("sizeBytes")}>
              Размер
              {#if sortKey === "sizeBytes"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th class="sortable" style="width: 106px" onclick={() => setSort("installDate")}>
              Установлено
              {#if sortKey === "installDate"}<span class="sort-arrow"><Icon name={sortDir === -1 ? "chevron-down" : "chevron-up"} size={12} /></span>{/if}
            </th>
            <th style="width: 120px"></th>
          </tr>
        </thead>
        <tbody>
          {#each rows as a (`${a.hive}|${a.keyId}`)}
            <tr>
              <td>
                <div class="row" style="gap: 9px">
                  {#if a.iconPath && appIcons[a.iconPath]}
                    <img src={appIcons[a.iconPath]} alt="" class="app-ic" width="24" height="24" />
                  {:else}
                    <Monogram name={a.name} size={24} />
                  {/if}
                  <div style="min-width: 0; flex: 1">
                    <div class="cell-ellipsis app-name" title={a.name}>{a.name}</div>
                    <div class="faint cell-ellipsis" style="font-size: 11.5px">
                      {a.version ? `Версия ${a.version} · ` : ""}{a.locationHint}
                    </div>
                  </div>
                </div>
              </td>
              <td><span class="cell-ellipsis pub" title={a.publisher}>{a.publisher || "—"}</span></td>
              <td class="num">{a.sizeBytes > 0 ? bytes(a.sizeBytes) : "—"}</td>
              <td class="num">{dateFromYmd(a.installDate)}</td>
              <td class="num">
                <button class="btn btn-sm btn-danger-ghost" onclick={() => startUninstall(a)}>
                  <Icon name="trash" size={13} /> Удалить
                </button>
              </td>
            </tr>
          {:else}
            <tr>
              <td colspan="5">
                <div class="empty">
                  {#if loading}
                    <div class="spinner spinner-lg"></div>
                    <div class="empty-title">Читаем список установленных программ…</div>
                  {:else}
                    <Icon name="apps" size={22} />
                    <div class="empty-title">Приложения не найдены</div>
                    <div class="empty-sub">Измените запрос поиска</div>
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

<!-- Step 1: confirm -->
<Modal open={step === "confirm" && !!target} title="Удалить приложение?" size="md" onclose={closeWizard}>
  {#if target}
    <div class="app-card">
      {#if target.iconPath && appIcons[target.iconPath]}
        <img src={appIcons[target.iconPath]} alt="" class="app-ic" width="36" height="36" />
      {:else}
        <Monogram name={target.name} size={36} />
      {/if}
      <div style="min-width: 0">
        <div style="font-weight: 650; color: var(--text)" class="ellipsis">{target.name}</div>
        <div class="faint" style="font-size: 12px">
          {target.publisher || "Издатель неизвестен"}{target.version ? ` · ${target.version}` : ""}{target.sizeBytes > 0 ? ` · ${bytes(target.sizeBytes)}` : ""}
        </div>
      </div>
    </div>
    <p style="line-height: 1.55; margin: 12px 0 10px">
      Сначала запустится штатный деинсталлятор приложения. После его завершения TaskPilot просканирует систему и покажет найденные остатки — папки установки и данных, кэш, временные файлы, ярлыки и записи реестра, — чтобы вы могли удалить всё лишнее.
    </p>
    <div class="quiet-row" class:disabled={!canQuiet}>
      <div>
        <div style="color: var(--text); font-weight: 550">Тихая деинсталляция</div>
        <div class="faint" style="font-size: 12px">
          {#if canQuiet}
            Без окон и вопросов мастера — если приложение поддерживает беззвучное удаление
          {:else}
            Приложение не поддерживает тихое удаление — мастер откроется в обычном режиме
          {/if}
        </div>
      </div>
      <Toggle bind:checked={quiet} disabled={!canQuiet} label="Тихая деинсталляция" />
    </div>
  {/if}
  {#snippet footer()}
    <button class="btn" onclick={closeWizard}>Отмена</button>
    <button class="btn btn-danger" onclick={proceedUninstall}><Icon name="trash" size={14} /> Удалить приложение</button>
  {/snippet}
</Modal>

<!-- Step 2: running -->
<Modal open={step === "running"} title="Деинсталляция…" size="md" onclose={() => {}}>
  <div class="run-box">
    <div class="spinner spinner-lg"></div>
    <div>
      <div style="color: var(--text); font-weight: 600">{busyMsg}</div>
      <div class="faint" style="font-size: 12px; margin-top: 4px">
        Не закрывайте окно деинсталлятора до завершения. Ожидание может занять несколько минут.
      </div>
    </div>
  </div>
</Modal>

<!-- Step 3: leftovers -->
<Modal open={step === "leftovers"} title={`Остатки после удаления: ${target?.name ?? ""}`} size="lg" onclose={closeWizard}>
  {#if cleanError}
    <div class="banner banner-err"><Icon name="alert" size={15} /><span>{cleanError}</span></div>
  {/if}
  <div class="row" style="margin-bottom: 10px; flex-wrap: wrap">
    <span class="muted">Найдено остатков: <b style="color: var(--text)">{leftovers.length}</b> на <b style="color: var(--text)">{bytes(leftovers.reduce((a, l) => a + l.sizeBytes, 0))}</b>. Отметьте то, что нужно удалить:</span>
    <span class="spacer"></span>
    <button class="btn btn-sm" onclick={() => toggleAllLeftovers(true)}>Выбрать все</button>
    <button class="btn btn-sm" onclick={() => toggleAllLeftovers(false)}>Снять все</button>
  </div>
  <div class="lo-list">
    {#each leftovers as l (keyOf(l))}
      <label class="lo-item" class:unchecked={!chosen[keyOf(l)]}>
        <input type="checkbox" bind:checked={chosen[keyOf(l)]} />
        <span class="chip {kindChip(l.kind)} lo-kind"><Icon name={kindIcon(l.kind)} size={12} /> {kindLabel(l.kind)}</span>
        <div style="min-width: 0; flex: 1">
          <div class="lo-label ellipsis">{l.label}</div>
          <div class="mono faint lo-path" title={l.path}>{l.path}</div>
        </div>
        <span class="num faint lo-size">{l.sizeBytes > 0 ? bytes(l.sizeBytes) : ""}</span>
      </label>
    {/each}
  </div>
  {#snippet footer()}
    <button class="btn btn-ghost" onclick={closeWizard}>Пропустить и закрыть</button>
    <button class="btn btn-danger" disabled={selectedLeftovers.length === 0} onclick={removeLeftovers}>
      <Icon name="trash" size={14} /> Удалить выбранное ({selectedLeftovers.length}{selectedBytes > 0 ? ` · ${bytes(selectedBytes)}` : ""})
    </button>
  {/snippet}
</Modal>

<!-- Step 4: cleaning -->
<Modal open={step === "cleaning"} title="Очистка остатков…" size="md" onclose={() => {}}>
  <div class="run-box">
    <div class="spinner spinner-lg"></div>
    <div>
      <div style="color: var(--text); font-weight: 600">Удаляем выбранные файлы, папки и записи реестра…</div>
      <div class="faint" style="font-size: 12px; margin-top: 4px">Это может занять несколько секунд</div>
    </div>
  </div>
</Modal>

<!-- Step 5: result -->
<Modal open={step === "result"} title="Очистка завершена" size="lg" onclose={closeWizard}>
  {#if report}
    <div class="res-grid">
      <div class="res-card">
        <span class="faint">Удалено элементов</span>
        <b class="num">{report.removed.length}</b>
      </div>
      <div class="res-card">
        <span class="faint">Освобождено места</span>
        <b class="num">{bytes(report.freedBytes)}</b>
      </div>
      <div class="res-card">
        <span class="faint">Не удалось удалить</span>
        <b class="num" class:err-text={report.failed.length > 0}>{report.failed.length}</b>
      </div>
    </div>
    {#if report.failed.length > 0}
      <div class="sec-title" style="margin-top: 14px">Не удалось удалить:</div>
      <div class="fail-list">
        {#each report.failed as f (f)}
          <div class="mono fail-item">{f}</div>
        {/each}
      </div>
      <div class="faint" style="font-size: 12px; margin-top: 8px">
        Обычно причина — файлы заняты запущенным приложением или не хватает прав администратора. Закройте приложение и повторите сканирование.
      </div>
    {/if}
    {#if report.removed.length > 0}
      <div class="sec-title" style="margin-top: 14px">Удалённые элементы:</div>
      <div class="fail-list">
        {#each report.removed as r (r)}
          <div class="mono ok-text" style="word-break: break-all">{r}</div>
        {/each}
      </div>
    {/if}
  {/if}
  {#snippet footer()}
    <button class="btn btn-primary" onclick={closeWizard}>Готово</button>
  {/snippet}
</Modal>

<style>
  .app-ic {
    border-radius: 5px;
    object-fit: contain;
    flex: none;
    display: block;
  }
  .app-name {
    font-weight: 550;
  }
  .pub {
    color: var(--text-dim);
    font-size: 12.5px;
  }
  .app-card {
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--surface);
  }
  .quiet-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--surface);
  }
  .quiet-row.disabled {
    opacity: 0.65;
  }
  .run-box {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px 0 6px;
  }
  .lo-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 46vh;
    overflow-y: auto;
    padding-right: 4px;
  }
  .lo-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    cursor: pointer;
    transition:
      border-color var(--t-fast),
      opacity var(--t-fast);
  }
  .lo-item:hover {
    border-color: var(--border-strong);
  }
  .lo-item.unchecked {
    opacity: 0.5;
  }
  .lo-item input[type="checkbox"] {
    width: 16px;
    height: 16px;
    accent-color: var(--accent);
    flex: none;
    cursor: pointer;
  }
  .lo-kind {
    flex: none;
  }
  .lo-label {
    color: var(--text);
    font-weight: 550;
    font-size: 12.5px;
  }
  .lo-path {
    font-size: 11.5px;
    word-break: break-all;
    white-space: normal;
    line-height: 1.35;
  }
  .lo-size {
    flex: none;
    font-size: 12px;
  }
  .res-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }
  .res-card {
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--surface);
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 11.5px;
  }
  .res-card b {
    font-size: 20px;
    font-family: var(--font-display);
    font-weight: 650;
    color: var(--text);
  }
  .sec-title {
    font-size: 11px;
    font-weight: 650;
    letter-spacing: 0.07em;
    text-transform: uppercase;
    color: var(--text-faint);
    margin-bottom: 6px;
  }
  .fail-list {
    max-height: 24vh;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11.5px;
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 8px 10px;
    background: var(--surface);
  }
  .fail-item {
    color: var(--c-err);
    word-break: break-all;
  }
</style>
