<script lang="ts">
  // Small stroke icon set drawn for Coldfox (no icon font, no network).
  let { name, size = 16 }: { name: string; size?: number } = $props();
  const paths: Record<string, string> = {
    back: "M10 3 5 8l5 5",
    forward: "M6 3l5 5-5 5",
    reload: "M13 8a5 5 0 1 1-1.6-3.7M13 2.5v3h-3",
    stop: "M4 4l8 8M12 4l-8 8",
    plus: "M8 3v10M3 8h10",
    close: "M4.5 4.5l7 7M11.5 4.5l-7 7",
    minimize: "M3.5 8h9",
    maximize: "M4 4h8v8H4z",
    star: "M8 2.2l1.8 3.7 4 .6-2.9 2.8.7 4-3.6-1.9-3.6 1.9.7-4L2.2 6.5l4-.6z",
    menu: "M3 4.5h10M3 8h10M3 11.5h10",
    search: "M7 12A5 5 0 1 0 7 2a5 5 0 0 0 0 10zM10.6 10.6 14 14",
    clock: "M8 14A6 6 0 1 0 8 2a6 6 0 0 0 0 12zM8 4.8V8l2.2 1.4",
    lock: "M4.5 7.5h7v5.5h-7zM5.8 7.5V5.6a2.2 2.2 0 0 1 4.4 0v1.9",
    globe: "M8 14A6 6 0 1 0 8 2a6 6 0 0 0 0 12zM2 8h12M8 2c1.8 2 1.8 10 0 12M8 2c-1.8 2-1.8 10 0 12",
    gear: "M8 10.2a2.2 2.2 0 1 0 0-4.4 2.2 2.2 0 0 0 0 4.4zM8 1.8v1.6M8 12.6v1.6M1.8 8h1.6M12.6 8h1.6M3.6 3.6l1.1 1.1M11.3 11.3l1.1 1.1M3.6 12.4l1.1-1.1M11.3 4.7l1.1-1.1",
    bookmarks: "M4.5 2.5h7v11L8 11l-3.5 2.5z",
    mask: "M2.5 6.5c1.8-1.4 9.2-1.4 11 0-.3 3-2.2 4-3.6 4-1 0-1.3-1.2-1.9-1.2s-.9 1.2-1.9 1.2c-1.4 0-3.3-1-3.6-4z",
    window: "M2.5 3.5h11v9h-11zM2.5 6h11",
    trash: "M3.5 4.5h9M6.5 4.5V3h3v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5",
    edit: "M10.5 2.8l2.7 2.7L6 12.7H3.3V10z",
    key: "M5.5 10.5a3 3 0 1 1 2.6-1.5L13.5 14.4M10.5 11.4l1.4-1.4M12 12.9l1.2-1.2",
    download: "M8 2.5v8M4.8 7.6 8 10.8l3.2-3.2M3 13.5h10",
    folder: "M2.5 4.5h4l1.2 1.5h5.8v7h-11z",
    eye: "M1.8 8S4 3.8 8 3.8 14.2 8 14.2 8 12 12.2 8 12.2 1.8 8 1.8 8zM8 9.8a1.8 1.8 0 1 0 0-3.6 1.8 1.8 0 0 0 0 3.6z",
    copy: "M5.5 5.5h7v7.5h-7zM3.5 10.5V3h7",
    import: "M8 2.5v7M5 6.8 8 9.8l3-3M2.5 10.5v3h11v-3",
    check: "M3.2 8.4l3 3 6.6-6.8",
  };
</script>

<svg width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={paths[name] ?? ""} />
</svg>
