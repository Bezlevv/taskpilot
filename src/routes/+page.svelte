<script lang="ts">
  import { sys, tick } from "$lib/system.svelte";
  import { settings, saveSettings } from "$lib/settings.svelte";
  import { api } from "$lib/api";
  import { t } from "$lib/i18n.svelte";
  import Sidebar from "$lib/components/Sidebar.svelte";
  import Toasts from "$lib/components/Toasts.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Overview from "$lib/pages/Overview.svelte";
  import Processes from "$lib/pages/Processes.svelte";
  import Performance from "$lib/pages/Performance.svelte";
  import Network from "$lib/pages/Network.svelte";
  import Speed from "$lib/pages/Speed.svelte";
  import Startup from "$lib/pages/Startup.svelte";
  import Services from "$lib/pages/Services.svelte";
  import Users from "$lib/pages/Users.svelte";
  import Apps from "$lib/pages/Apps.svelte";
  import Settings from "$lib/pages/Settings.svelte";

  let tab = $state("overview");

  $effect(() => {
    document.documentElement.dataset.theme = settings.theme;
    document.documentElement.dataset.density = settings.density;
    document.documentElement.lang = settings.language;
    void settings.theme;
    void settings.density;
    void settings.intervalMs;
    void settings.confirmKill;
    void JSON.stringify(settings.widgets);
    saveSettings();
  });

  $effect(() => {
    const lang = settings.language;
    // Keep backend-generated messages and labels in sync with the selected UI language.
    void api.setLanguage(lang).catch(() => {});
  });

  $effect(() => {
    const ms = settings.intervalMs;
    void tick();
    const id = setInterval(() => {
      if (!sys.paused) void tick();
    }, ms);
    return () => clearInterval(id);
  });
</script>

<div class="app-shell">
  <Sidebar {tab} onselect={(t) => (tab = t)} />
  <main class="main">
    {#if !sys.connected && sys.error}
      <div class="banner banner-err" style="position: sticky; top: 0; z-index: 30; backdrop-filter: blur(12px)">
        <Icon name="alert" size={15} />
        <span>{t("banner.lost", { err: sys.error })}</span>
        <span class="spacer"></span>
        <button class="btn btn-sm" onclick={() => tick()}>{t("banner.retry")}</button>
      </div>
    {/if}
    {#if tab === "overview"}
      <Overview onnavigate={(t2) => (tab = t2)} />
    {:else if tab === "processes"}
      <Processes />
    {:else if tab === "performance"}
      <Performance />
    {:else if tab === "network"}
      <Network />
    {:else if tab === "speed"}
      <Speed />
    {:else if tab === "startup"}
      <Startup />
    {:else if tab === "services"}
      <Services />
    {:else if tab === "users"}
      <Users />
    {:else if tab === "apps"}
      <Apps />
    {:else if tab === "settings"}
      <Settings />
    {/if}
  </main>
</div>

<Toasts />
