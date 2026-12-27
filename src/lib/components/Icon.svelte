<script lang="ts">
  let { name, size = 18, stroke = 1.8 }: { name: string; size?: number; stroke?: number } = $props();

  const ICONS: Record<string, string[]> = {
    overview: ["M3.5 3.5h7v7h-7z", "M13.5 3.5h7v7h-7z", "M3.5 13.5h7v7h-7z", "M13.5 13.5h7v7h-7z"],
    processes: ["M8 6h13", "M8 12h13", "M8 18h13", "M3.5 6h.01", "M3.5 12h.01", "M3.5 18h.01"],
    performance: ["M3 12h4l3-8 4 16 3-8h4"],
    network: [
      "M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18z",
      "M3.5 12h17",
      "M12 3c3 3 3 15 0 18",
      "M12 3c-3 3-3 15 0 18",
    ],
    speed: ["M4.5 17a8.5 8.5 0 1 1 15 0", "M12 14l4.2-4.2", "M12 14h.01"],
    startup: ["M13 2 4 14h6l-1 8 9-12h-6z"],
    services: [
      "M12 9a3 3 0 1 0 0 6a3 3 0 0 0 0-6z",
      "M12 2.5v3",
      "M12 18.5v3",
      "M4.6 4.6l2.1 2.1",
      "M17.3 17.3l2.1 2.1",
      "M2.5 12h3",
      "M18.5 12h3",
      "M4.6 19.4l2.1-2.1",
      "M17.3 6.7l2.1-2.1",
    ],
    users: [
      "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2",
      "M9 11a4 4 0 1 0 0-8a4 4 0 0 0 0 8z",
      "M22 21v-2a4 4 0 0 0-3-3.87",
      "M16 3.13a4 4 0 0 1 0 7.75",
    ],
    apps: ["M21 8 12 3 3 8v8l9 5 9-5z", "M3 8l9 5 9-5", "M12 13v8"],
    settings: [
      "M4 6h9",
      "M17 6h3",
      "M4 12h3",
      "M11 12h9",
      "M4 18h11",
      "M19 18h1",
      "M13 4v4",
      "M7 10v4",
      "M15 16v4",
    ],
    search: ["M11 4a7 7 0 1 0 0 14a7 7 0 0 0 0-14z", "M21 21l-4.3-4.3"],
    pause: ["M8 5v14", "M16 5v14"],
    play: ["M7 4l13 8-13 8z"],
    x: ["M6 6l12 12", "M18 6 6 18"],
    "chevron-down": ["M6 9l6 6 6-6"],
    "chevron-right": ["M9 6l6 6-6 6"],
    "chevron-up": ["M6 15l6-6 6 6"],
    refresh: [
      "M20 11a8 8 0 0 0-14.9-3",
      "M4 4v4h4",
      "M4 13a8 8 0 0 0 14.9 3",
      "M20 20v-4h-4",
    ],
    trash: ["M4 7h16", "M9 7V4h6v3", "M6 7l1 13h10l1-13", "M10 11v6", "M14 11v6"],
    folder: ["M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"],
    shield: ["M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z"],
    alert: ["M12 3 2 21h20z", "M12 10v4", "M12 17h.01"],
    check: ["M4 12l5 5L20 6"],
    info: ["M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18z", "M12 11v6", "M12 7.5h.01"],
    stop: ["M6 6h12v12H6z"],
    restart: ["M4 12a8 8 0 1 0 2.3-5.7", "M4 4v5h5"],
    cpu: [
      "M7 7h10v10H7z",
      "M4 10h3",
      "M4 14h3",
      "M17 10h3",
      "M17 14h3",
      "M10 4v3",
      "M14 4v3",
      "M10 17v3",
      "M14 17v3",
    ],
    memory: [
      "M6 6h12a1.5 1.5 0 0 1 1.5 1.5v9A1.5 1.5 0 0 1 18 18H6a1.5 1.5 0 0 1-1.5-1.5v-9A1.5 1.5 0 0 1 6 6z",
      "M9 9h6v6H9z",
    ],
    disk: [
      "M4 5h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z",
      "M15 12h3",
      "M7 12h3",
    ],
    gpu: ["M3 7h18v10H3z", "M7 11h4v3H7z", "M15 11h2", "M15 14h2"],
    bolt: ["M13 2 4 14h6l-1 8 9-12h-6z"],
    power: ["M12 4v8", "M7.5 6.5a7 7 0 1 0 9 0"],
    clock: ["M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18z", "M12 7v5l3 2"],
    download: ["M12 3v12", "M7 10l5 5 5-5", "M4 20h16"],
    upload: ["M12 16V4", "M7 9l5-5 5 5", "M4 20h16"],
    more: ["M5 12h.01", "M12 12h.01", "M19 12h.01"],
    "arrow-up": ["M12 19V5", "M6 11l6-6 6 6"],
    "arrow-down": ["M12 5v14", "M6 13l6 6 6-6"],
    "arrow-up-down": ["M7 3v18", "M3 7l4-4 4 4", "M17 21V3", "M13 17l4 4 4-4"],
    user: [
      "M12 11a4 4 0 1 0 0-8a4 4 0 0 0 0 8z",
      "M4 21v-1a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v1",
    ],
    box: ["M4 7l8-4 8 4v10l-8 4-8-4z", "M4 7l8 4 8-4", "M12 11v10"],
    panel: ["M3.5 5h17v14h-17z", "M3.5 15.5h17"],
  };
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width={stroke}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  style="flex: none"
>
  {#each ICONS[name] ?? [] as d}
    <path {d} />
  {/each}
</svg>
