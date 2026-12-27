<script lang="ts">
  import Icon from "$lib/components/Icon.svelte";
  import Sparkline from "$lib/components/Sparkline.svelte";
  import { t } from "$lib/i18n.svelte";
  import { locale } from "$lib/format";
  import { toast } from "$lib/toast.svelte";

  type Phase = "idle" | "ping" | "download" | "upload" | "done" | "error" | "aborted";

  interface SpeedResult {
    ts: number;
    downMbps: number;
    upMbps: number;
    pingMs: number;
    jitterMs: number;
  }

  const HISTORY_KEY = "taskpilot.speedtest.v1";
  const BASE = "https://speed.cloudflare.com";
  const DOWNLOAD_BYTES = 25_000_000;
  const UPLOAD_BYTES = 10_000_000;

  function loadHistory(): SpeedResult[] {
    try {
      const raw = JSON.parse(localStorage.getItem(HISTORY_KEY) || "[]");
      return Array.isArray(raw) ? raw.slice(0, 8) : [];
    } catch {
      return [];
    }
  }

  let phase = $state<Phase>("idle");
  let liveMbps = $state(0);
  let progress = $state(0);
  let pingMs = $state(0);
  let jitterMs = $state(0);
  let downMbps = $state(0);
  let upMbps = $state(0);
  let errorText = $state("");
  let history = $state<SpeedResult[]>(loadHistory());
  let samples = $state<number[]>([]);
  let running = false;
  let abortCtl: AbortController | null = null;
  let xhr: XMLHttpRequest | null = null;

  let runningView = $derived(phase === "ping" || phase === "download" || phase === "upload");
  let statusText = $derived(
    phase === "ping"
      ? t("speed.status.ping")
      : phase === "download"
        ? t("speed.status.download")
        : phase === "upload"
          ? t("speed.status.upload")
          : phase === "done"
            ? t("speed.status.done")
            : phase === "aborted"
              ? t("speed.status.aborted")
              : phase === "error"
                ? t("speed.status.error")
                : t("speed.status.idle"),
  );
  let heroValue = $derived(
    phase === "download" ? liveMbps : phase === "upload" ? liveMbps : downMbps > 0 ? downMbps : liveMbps,
  );
  let heroLabel = $derived(
    phase === "download"
      ? t("speed.hero.download")
      : phase === "upload"
        ? t("speed.hero.upload")
        : phase === "ping"
          ? t("speed.status.ping_short")
          : downMbps > 0
            ? t("speed.hero.result_down")
            : t("speed.hero.idle"),
  );
  let heroColor = $derived(phase === "upload" ? "var(--c-disk)" : "var(--c-net)");

  function saveHistory() {
    try {
      localStorage.setItem(HISTORY_KEY, JSON.stringify($state.snapshot(history)));
    } catch {
      /* ignore */
    }
  }

  function sleep(ms: number) {
    return new Promise((r) => setTimeout(r, ms));
  }

  async function measurePing(): Promise<{ ping: number; jitter: number }> {
    const times: number[] = [];
    for (let i = 0; i < 5; i++) {
      const signal = abortCtl?.signal;
      const t0 = performance.now();
      const res = await fetch(`${BASE}/__down?bytes=0&r=${Math.random()}`, { cache: "no-store", signal });
      await res.arrayBuffer();
      times.push(performance.now() - t0);
      if (i < 4) await sleep(60);
    }
    const use = times.length > 2 ? times.slice(1) : times;
    const ping = Math.min(...use);
    let jitter = 0;
    for (let i = 1; i < use.length; i++) jitter += Math.abs(use[i] - use[i - 1]);
    jitter = use.length > 1 ? jitter / (use.length - 1) : 0;
    return { ping, jitter };
  }

  async function measureDownload(): Promise<number> {
    const signal = abortCtl?.signal;
    const res = await fetch(`${BASE}/__down?bytes=${DOWNLOAD_BYTES}&r=${Math.random()}`, {
      cache: "no-store",
      signal,
    });
    if (!res.ok || !res.body) throw new Error(t("speed.err.http", { s: res.status }));
    const reader = res.body.getReader();
    let received = 0;
    let started = 0;
    let lastPush = 0;
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      if (!started) started = performance.now();
      received += value.byteLength;
      const elapsed = (performance.now() - started) / 1000;
      if (elapsed > 0.05) {
        liveMbps = (received * 8) / elapsed / 1e6;
        progress = Math.min(99, (received / DOWNLOAD_BYTES) * 100);
        const now = performance.now();
        if (now - lastPush > 200) {
          samples = [...samples.slice(-59), liveMbps];
          lastPush = now;
        }
      }
    }
    const elapsed = Math.max(0.001, (performance.now() - (started || performance.now())) / 1000);
    if (received <= 0) throw new Error(t("speed.err.no_data"));
    return (received * 8) / elapsed / 1e6;
  }

  function measureUpload(): Promise<number> {
    return new Promise((resolve, reject) => {
      const payload = new Blob([new Uint8Array(UPLOAD_BYTES)], { type: "application/octet-stream" });
      const x = new XMLHttpRequest();
      xhr = x;
      x.open("POST", `${BASE}/__up?r=${Math.random()}`);
      let t0 = 0;
      let lastPush = 0;
      x.upload.onloadstart = () => {
        t0 = performance.now();
      };
      x.upload.onprogress = (e) => {
        const elapsed = (performance.now() - t0) / 1000;
        if (elapsed > 0.05) {
          liveMbps = (e.loaded * 8) / elapsed / 1e6;
          progress = Math.min(99, (e.loaded / UPLOAD_BYTES) * 100);
          const now = performance.now();
          if (now - lastPush > 200) {
            samples = [...samples.slice(-59), liveMbps];
            lastPush = now;
          }
        }
      };
      x.onload = () => {
        if (x.status >= 200 && x.status < 400) {
          const elapsed = Math.max(0.001, (performance.now() - t0) / 1000);
          resolve((UPLOAD_BYTES * 8) / elapsed / 1e6);
        } else {
          reject(new Error(t("speed.err.http", { s: x.status })));
        }
      };
      x.onerror = () => reject(new Error(t("speed.err.upload_network")));
      x.onabort = () => reject(new DOMException(t("speed.err.aborted"), "AbortError"));
      x.ontimeout = () => reject(new Error(t("speed.err.upload_timeout")));
      x.timeout = 180_000;
      x.send(payload);
    });
  }

  async function runTest() {
    if (running) return;
    running = true;
    abortCtl = new AbortController();
    errorText = "";
    liveMbps = 0;
    progress = 0;
    samples = [];
    downMbps = 0;
    upMbps = 0;
    pingMs = 0;
    jitterMs = 0;
    try {
      phase = "ping";
      const p = await measurePing();
      pingMs = p.ping;
      jitterMs = p.jitter;

      phase = "download";
      progress = 0;
      samples = [];
      downMbps = await measureDownload();
      progress = 100;

      phase = "upload";
      liveMbps = 0;
      progress = 0;
      samples = [];
      upMbps = await measureUpload();
      progress = 100;

      phase = "done";
      liveMbps = 0;
      history = [
        { ts: Date.now(), downMbps, upMbps, pingMs, jitterMs },
        ...history,
      ].slice(0, 8);
      saveHistory();
      toast("ok", t("speed.toast_done", { d: downMbps.toFixed(1), u: upMbps.toFixed(1) }));
    } catch (e) {
      const name = e instanceof DOMException || e instanceof Error ? e.name : "";
      if (name === "AbortError") {
        phase = "aborted";
        liveMbps = 0;
      } else {
        phase = "error";
        errorText =
          e instanceof Error ? e.message : typeof e === "string" ? e : t("speed.error_suffix");
        liveMbps = 0;
      }
    } finally {
      running = false;
      abortCtl = null;
      xhr = null;
    }
  }

  function cancelTest() {
    abortCtl?.abort();
    try {
      xhr?.abort();
    } catch {
      /* ignore */
    }
  }

  function clearHistory() {
    history = [];
    saveHistory();
    toast("info", t("speed.toast_cleared"));
  }

  function mbpsToMBps(mbps: number): string {
    const v = mbps / 8;
    return v >= 100 ? v.toFixed(0) : v.toFixed(1);
  }

  function fmtTime(ts: number): string {
    return new Date(ts).toLocaleString(locale(), {
      day: "2-digit",
      month: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
    });
  }
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1 class="page-title">{t("speed.title")}</h1>
      <div class="page-sub">
        <span>{t("speed.sub")}</span>
      </div>
    </div>
    <div class="head-actions">
      {#if history.length > 0 && !runningView}
        <button class="btn btn-sm btn-ghost" onclick={clearHistory}><Icon name="trash" size={13} /> {t("speed.clear_history")}</button>
      {/if}
      {#if runningView}
        <button class="btn btn-danger" onclick={cancelTest}><Icon name="stop" size={14} /> {t("speed.cancel")}</button>
      {:else}
        <button class="btn btn-primary" onclick={runTest}><Icon name="speed" size={15} /> {phase === "done" || history.length ? t("speed.retry") : t("speed.start")}</button>
      {/if}
    </div>
  </div>

  <div class="grid" style="grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr); margin-bottom: var(--gap)">
    <section class="card card-pad hero">
      <div class="row" style="margin-bottom: 4px">
        <div class="card-title">
          <span class="icon-dot" style="background: {heroColor}"></span>{heroLabel}
        </div>
        <span class="spacer"></span>
        <span class="chip" class:chip-net={runningView}>{statusText}</span>
      </div>
      <div class="hero-value num" style="color: {runningView ? heroColor : 'var(--text)'}">
        {heroValue > 0 ? heroValue.toFixed(1) : "—"}
        <span class="hero-unit">{t("common.mbps")}</span>
      </div>
      <div class="muted num" style="margin-bottom: 10px">
        {#if heroValue > 0}
          {phase === "download" || phase === "upload"
            ? t("speed.hero.approx_current", { mb: mbpsToMBps(heroValue) })
            : t("speed.hero.approx_download", { mb: mbpsToMBps(heroValue) })}
        {:else}
          {runningView ? t("speed.waiting_data") : t("speed.idle_hint")}
        {/if}
      </div>
      <Sparkline data={samples} color={heroColor} height={74} floorMax={10} grid />
      <div class="bar bar-net" style="margin-top: 12px">
        <i style="width: {runningView ? progress : phase === "done" ? 100 : 0}%"></i>
      </div>
      <div class="row" style="margin-top: 6px; font-size: 11.5px">
        <span class="faint">{runningView ? t("speed.progress_done", { p: progress.toFixed(0) }) : phase === "done" ? t("speed.progress_finished") : ""}</span>
        <span class="spacer"></span>
        <span class="faint num">{t("speed.traffic_est")}</span>
      </div>
      {#if errorText}
        <div class="banner banner-err" style="margin: 12px 0 0">
          <Icon name="alert" size={15} />
          <span>{errorText}. {t("speed.error_suffix")}</span>
        </div>
      {/if}
    </section>

    <div class="grid" style="grid-template-columns: 1fr 1fr; align-content: start">
      <section class="card card-pad res">
        <div class="row"><span class="res-ic" style="--ic: var(--c-net)"><Icon name="download" size={15} /></span><span class="faint">{t("speed.res.download")}</span></div>
        <div class="res-val num">{downMbps > 0 ? downMbps.toFixed(1) : "—"} <small>{t("common.mbps")}</small></div>
        <div class="faint res-sub num">{downMbps > 0 ? `${mbpsToMBps(downMbps)} ${t("speed.unit_mb_s")}` : t("speed.res.sub.download")}</div>
      </section>
      <section class="card card-pad res">
        <div class="row"><span class="res-ic" style="--ic: var(--c-disk)"><Icon name="upload" size={15} /></span><span class="faint">{t("speed.res.upload")}</span></div>
        <div class="res-val num">{upMbps > 0 ? upMbps.toFixed(1) : "—"} <small>{t("common.mbps")}</small></div>
        <div class="faint res-sub num">{upMbps > 0 ? `${mbpsToMBps(upMbps)} ${t("speed.unit_mb_s")}` : t("speed.res.sub.upload")}</div>
      </section>
      <section class="card card-pad res">
        <div class="row"><span class="res-ic" style="--ic: var(--accent)"><Icon name="clock" size={15} /></span><span class="faint">{t("speed.res.ping")}</span></div>
        <div class="res-val num">{pingMs > 0 ? pingMs.toFixed(0) : "—"} <small>{t("common.ms")}</small></div>
        <div class="faint res-sub num">{t("speed.res.ping_sub")}</div>
      </section>
      <section class="card card-pad res">
        <div class="row"><span class="res-ic" style="--ic: var(--c-cpu)"><Icon name="performance" size={15} /></span><span class="faint">{t("speed.res.jitter")}</span></div>
        <div class="res-val num">{jitterMs > 0 ? jitterMs.toFixed(1) : "—"} <small>{t("common.ms")}</small></div>
        <div class="faint res-sub num">{t("speed.res.jitter_sub")}</div>
      </section>
    </div>
  </div>

  {#if history.length > 0}
    <section class="card" style="overflow: hidden; margin-bottom: var(--gap)">
      <div class="card-pad" style="padding-bottom: 8px">
        <div class="card-title"><span class="icon-dot" style="background: var(--c-net)"></span>{t("speed.history_title")}</div>
      </div>
      <table class="tp-table">
        <thead>
          <tr>
            <th>{t("speed.col.datetime")}</th>
            <th class="num">{t("speed.col.down")}</th>
            <th class="num">{t("speed.col.up")}</th>
            <th class="num">{t("speed.col.ping")}</th>
            <th class="num">{t("speed.col.jitter")}</th>
          </tr>
        </thead>
        <tbody>
          {#each history as r (r.ts)}
            <tr>
              <td class="num">{fmtTime(r.ts)}</td>
              <td class="num ok-text"><b>{r.downMbps.toFixed(1)}</b> {t("common.mbps")}</td>
              <td class="num warn-text"><b>{r.upMbps.toFixed(1)}</b> {t("common.mbps")}</td>
              <td class="num">{r.pingMs.toFixed(0)} {t("common.ms")}</td>
              <td class="num">{r.jitterMs.toFixed(1)} {t("common.ms")}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}

  <div class="banner" style="align-items: flex-start">
    <Icon name="info" size={15} />
    <div>
      {t("speed.banner_pre")}<b>speed.cloudflare.com</b>{t("speed.banner_post")}
    </div>
  </div>
</div>

<style>
  .hero {
    display: flex;
    flex-direction: column;
  }
  .hero-value {
    font-family: var(--font-display);
    font-size: 56px;
    font-weight: 700;
    letter-spacing: -0.03em;
    line-height: 1.05;
    margin: 6px 0 2px;
    font-variant-numeric: tabular-nums;
  }
  .hero-unit {
    font-size: 17px;
    font-weight: 600;
    letter-spacing: 0;
    color: var(--text-dim);
    margin-left: 4px;
  }
  .res {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .res-ic {
    width: 26px;
    height: 26px;
    border-radius: 8px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--ic);
    background: color-mix(in srgb, var(--ic) 15%, transparent);
    border: 1px solid color-mix(in srgb, var(--ic) 26%, transparent);
    margin-right: 2px;
  }
  .res-val {
    font-family: var(--font-display);
    font-size: 24px;
    font-weight: 650;
    letter-spacing: -0.02em;
    margin-top: 2px;
  }
  .res-val small {
    font-size: 11.5px;
    font-weight: 550;
    color: var(--text-dim);
    letter-spacing: 0;
  }
  .res-sub {
    font-size: 11.5px;
  }
  @media (max-width: 1100px) {
    .grid[style*="1.5fr"] {
      grid-template-columns: minmax(0, 1fr) !important;
    }
  }
</style>
