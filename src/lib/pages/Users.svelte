<script lang="ts">
  import { api, errText } from "$lib/api";
  import { sys } from "$lib/system.svelte";
  import type { UserSession } from "$lib/types";
  import { userStateLabel, int } from "$lib/format";
  import { t } from "$lib/i18n.svelte";
  import Icon from "$lib/components/Icon.svelte";

  let users = $state<UserSession[]>([]);
  let loading = $state(true);
  let error = $state("");
  let busy = false;

  async function load() {
    if (busy) return;
    busy = true;
    try {
      users = await api.getUsers();
      error = "";
    } catch (e) {
      error = errText(e);
    } finally {
      loading = false;
      busy = false;
    }
  }

  $effect(() => {
    void load();
    const id = setInterval(() => {
      if (!sys.paused) void load();
    }, 5000);
    return () => clearInterval(id);
  });

  function avatarText(u: UserSession): string {
    const s = u.user || "?";
    const parts = s.split(/[\s._-]+/).filter(Boolean);
    return (parts.length >= 2 ? parts[0][0] + parts[1][0] : s.slice(0, 2)).toUpperCase();
  }

  function stateChip(state: string): string {
    if (state === "active") return "chip-ok";
    if (state === "disconnected") return "chip-warn";
    return "";
  }

  function avatarHue(name: string): number {
    let h = 0;
    for (const c of name) h = (h * 31 + c.codePointAt(0)!) % 360;
    return h;
  }
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1 class="page-title">{t("users.title")}</h1>
      <div class="page-sub">
        <span>{t("users.sub")}</span>
        <span class="faint">·</span>
        <span>{t("users.count", { n: users.length })}</span>
      </div>
    </div>
    <div class="head-actions">
      <button class="btn btn-sm" onclick={load} disabled={loading}><Icon name="refresh" size={13} /> {t("common.refresh")}</button>
    </div>
  </div>

  {#if error}
    <div class="banner banner-err"><Icon name="alert" size={15} /><span>{error}</span></div>
  {/if}

  {#if users.length === 0 && !loading}
    <div class="card empty">
      <Icon name="users" size={24} />
      <div class="empty-title">{t("users.empty_title")}</div>
      <div class="empty-sub">{t("users.empty_sub")}</div>
    </div>
  {:else}
    <div class="grid grid-2">
      {#each users as u (u.sessionId)}
        <section class="card card-pad user-card">
          <div class="row" style="gap: 12px">
            <span
              class="avatar"
              style="background: linear-gradient(135deg, hsl({avatarHue(u.user)} 58% 46%), hsl({(avatarHue(u.user) + 40) % 360} 58% 36%))"
              >{avatarText(u)}</span
            >
            <div style="min-width: 0; flex: 1">
              <div class="row" style="gap: 8px">
                <span class="ellipsis user-name" title={u.user}>{u.user}</span>
                <span class="chip {stateChip(u.state)}"><span class="dot {u.state === 'active' ? 'dot-ok dot-pulse' : 'dot-warn'}"></span>{userStateLabel(u.state)}</span>
              </div>
              <div class="faint" style="font-size: 12px">
                {#if u.domain}{u.domain}\{u.user}{:else}{t("users.local_account")}{/if}
              </div>
            </div>
            <div class="session-id">
              <span class="faint">{t("users.session")}</span>
              <b class="num">#{u.sessionId}</b>
            </div>
          </div>
          <div class="user-stats">
            <div class="u-stat">
              <span class="faint">{t("users.processes")}</span>
              <b class="num">{int(u.processCount)}</b>
            </div>
            <div class="u-stat">
              <span class="faint">{t("users.client")}</span>
              <b class="ellipsis" title={u.clientName ?? ""}>{u.clientName || "—"}</b>
            </div>
            <div class="u-stat">
              <span class="faint">{t("users.logon_type")}</span>
              <b>{u.sessionId === 1 ? t("users.logon_console") : u.clientName ? t("users.logon_rdp") : t("users.logon_local")}</b>
            </div>
          </div>
        </section>
      {/each}
    </div>
  {/if}

  {#if loading && users.length === 0}
    <div class="card empty" style="margin-top: var(--gap)">
      <div class="spinner spinner-lg"></div>
      <div class="empty-title">{t("users.loading")}</div>
    </div>
  {/if}
</div>

<style>
  .user-card {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .avatar {
    width: 44px;
    height: 44px;
    border-radius: 14px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: #fff;
    font-weight: 700;
    font-size: 15px;
    flex: none;
    letter-spacing: 0.02em;
  }
  .user-name {
    font-family: var(--font-display);
    font-size: 16px;
    font-weight: 650;
    letter-spacing: -0.01em;
  }
  .session-id {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    font-size: 11px;
    gap: 1px;
  }
  .session-id b {
    font-size: 15px;
  }
  .user-stats {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
    padding-top: 10px;
    border-top: 1px solid var(--border);
  }
  .u-stat {
    display: flex;
    flex-direction: column;
    gap: 1px;
    font-size: 11px;
    min-width: 0;
  }
  .u-stat b {
    font-size: 12.5px;
    font-weight: 550;
  }
</style>
