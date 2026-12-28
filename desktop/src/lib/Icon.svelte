<script>
  // Minimal stroke icon set (Lucide-style, 24x24 grid).
  let { name, size = 18, stroke = 2, class: cls = "" } = $props();

  const paths = {
    phone: "M8 2h8a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2zM11 18h2",
    send: "M22 2 11 13M22 2l-7 20-4-9-9-4 20-7z",
    upload: "M12 16V4M7 9l5-5 5 5M4 20h16",
    up: "M12 19V5M6 11l6-6 6 6",
    down: "M12 5v14M6 13l6 6 6-6",
    back: "M19 12H5M11 6l-6 6 6 6",
    settings: "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.5v5M9 14.5v5",
    check: "M20 6 9 17l-5-5",
    x: "M18 6 6 18M6 6l12 12",
    minus: "M5 12h14",
    alert: "M12 8v5M12 16.5v.5M10.3 3.9 2.4 18a2 2 0 0 0 1.7 3h15.8a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z",
    refresh: "M21 12a9 9 0 1 1-2.6-6.4M21 4v5h-5",
    unlink: "M9 17H7a5 5 0 0 1 0-10h2M15 7h2a5 5 0 0 1 4.6 7M8 12h4M3 3l18 18",
    qr: "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h3v3h-3zM20 14v.01M14 20h.01M17 20h4v-3",
    image: "M4 4h16v16H4zM4 16l5-5 4 4 3-3 4 4M15 8.5v.01",
    video: "M3 6h13v12H3zM16 10l5-3v10l-5-3",
    audio: "M9 18V5l12-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM21 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z",
    archive: "M3 4h18v4H3zM5 8v12h14V8M10 12h4",
    app: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
    doc: "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zM14 2v6h6M8 13h8M8 17h5",
    menu: "M12 5v.01M12 12v.01M12 19v.01",
    trash: "M3 6h18M8 6V4h8v2M6 6l1 14h10l1-14",
    folder: "M3 6a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
    wifi: "M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M2 9a15 15 0 0 1 20 0M12 19.5v.01",
    mouse: "M12 2a6 6 0 0 0-6 6v8a6 6 0 0 0 12 0V8a6 6 0 0 0-6-6zM12 6v4",
    power: "M12 2v10M18.4 6.6a9 9 0 1 1-12.8 0",
  };
</script>

<svg
  class={cls}
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width={stroke}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={paths[name] ?? paths.doc} />
</svg>
