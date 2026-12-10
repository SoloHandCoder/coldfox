<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { api, type TabState } from "../api";
  import { tabsState } from "../tabs.svelte";
  import Icon from "./Icon.svelte";
  import { flip } from "svelte/animate";

  const win = getCurrentWindow();
  const MIME = "application/x-coldfox-tab";
  let dragging: string | null = $state(null);
  let dropAt: number | null = $state(null);

  const internalIcon: Record<string, string> = {
    settings: "gear", history: "clock", bookmarks: "bookmarks", passwords: "key", downloads: "download", import: "import",
  };

  function onDragStart(e: DragEvent, t: TabState) {
    if (!e.dataTransfer) return;
    e.dataTransfer.setData(MIME, JSON.stringify({ id: t.id, private: tabsState.private }));
    e.dataTransfer.effectAllowed = "move";
    dragging = t.id;
  }

  /** The gap (0..n) the pointer is over. */
  function gapAt(x: number): number {
    const tabs = [...(strip?.querySelectorAll<HTMLElement>(".tab") ?? [])];
    const i = tabs.findIndex((el) => {
      const r = el.getBoundingClientRect();
      return x < r.left + r.width / 2;
    });
    return i < 0 ? tabs.length : i;
  }

  function onDragOver(e: DragEvent) {
    if (!e.dataTransfer?.types.includes(MIME)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "move";
    dropAt = gapAt(e.clientX);
  }

  async function onDrop(e: DragEvent) {
    const raw = e.dataTransfer?.getData(MIME);
    const gap = dropAt ?? gapAt(e.clientX);
    dropAt = null;
    if (!raw) return;
    e.preventDefault();
    const { id, private: fromPrivate } = JSON.parse(raw) as { id: string; private: boolean };
    const from = tabsState.tabs.findIndex((t) => t.id === id);
    if (from >= 0) {
      await api.tabMove(id, gap > from ? gap - 1 : gap);
    } else if (!fromPrivate && !tabsState.private) {
      await api.tabAdopt(id, gap);
    }
  }

  function onDragEnd(e: DragEvent, t: TabState) {
    dragging = null;
    dropAt = null;
    if (e.dataTransfer?.dropEffect !== "none" || tabsState.tabs.length < 2 || tabsState.private) return;
    // Let go well away from the tab strip: the tab becomes its own window.
    const away = e.clientY > 90 || e.clientY < -20 || e.clientX < -20 || e.clientX > innerWidth + 20;
    if (away) api.tabDetach(t.id, e.screenX, e.screenY);
  }
  let strip: HTMLDivElement | undefined = $state();

  function title(t: TabState) {
    return t.title || t.url.replace(/^https?:\/\//, "") || "New Tab";
  }

  // Only data: URLs (read from WebView2's own cache) are shown, so the UI never fetches anything.
  function icon(t: TabState) {
    return t.favicon?.startsWith("data:") ? t.favicon : null;
  }

  function onAux(e: MouseEvent, id: string) {
    if (e.button === 1) api.tabClose(id);
  }

  function onWheel(e: WheelEvent) {
    if (strip && Math.abs(e.deltaY) > Math.abs(e.deltaX)) strip.scrollLeft += e.deltaY;
  }

  $effect(() => {
    // Keep the active tab in view.
    const id = tabsState.active;
    strip?.querySelector<HTMLElement>(`[data-id="${id}"]`)?.scrollIntoView({ block: "nearest", inline: "nearest" });
  });
</script>

<header class="titlebar" data-tauri-drag-region>
  {#if tabsState.private}
    <span class="private-badge" title="Private window: nothing is saved after you close it">
      <Icon name="mask" size={14} /> Private
    </span>
  {/if}
  <div
    class="strip"
    bind:this={strip}
    onwheel={onWheel}
    role="tablist"
    tabindex="-1"
    data-tauri-drag-region
    ondragover={onDragOver}
    ondragleave={(e) => e.currentTarget === e.target && (dropAt = null)}
    ondrop={onDrop}
  >
    {#each tabsState.tabs as t, i (t.id)}
      <div
        class="tab"
        animate:flip={{ duration: 180 }}
        draggable="true"
        ondragstart={(e) => onDragStart(e, t)}
        ondragend={(e) => onDragEnd(e, t)}
        class:dragging={dragging === t.id}
        class:drop-before={dropAt === i}
        class:drop-after={dropAt === tabsState.tabs.length && i === tabsState.tabs.length - 1}
        class:active={t.id === tabsState.active}
        data-id={t.id}
        role="tab"
        tabindex="0"
        aria-selected={t.id === tabsState.active}
        title={title(t)}
        onmousedown={(e) => e.button === 0 && api.tabActivate(t.id)}
        onauxclick={(e) => onAux(e, t.id)}
        onkeydown={(e) => e.key === "Enter" && api.tabActivate(t.id)}
      >
        <span class="favicon">
          {#if t.loading}
            <span class="spinner"></span>
          {:else if icon(t)}
            <img src={icon(t)} alt="" width="16" height="16" />
          {:else}
            <Icon name={(t.internal && internalIcon[t.internal]) || "globe"} size={14} />
          {/if}
        </span>
        <span class="label">{title(t)}</span>
        <button
          class="close"
          aria-label="Close tab"
          onmousedown={(e) => e.stopPropagation()}
          onclick={() => api.tabClose(t.id)}
        >
          <Icon name="close" size={12} />
        </button>
      </div>
    {/each}
  </div>
  <button class="icon-btn new-tab" aria-label="New tab" onclick={() => api.tabCreate()}>
    <Icon name="plus" />
  </button>
  <!-- Always leave some title bar to drag the window by. -->
  <div class="drag-space" data-tauri-drag-region></div>

  <div class="window-controls">
    <button aria-label="Minimize" onclick={() => win.minimize()}><Icon name="minimize" size={14} /></button>
    <button aria-label="Maximize" onclick={() => win.toggleMaximize()}><Icon name="maximize" size={12} /></button>
    <button class="quit" aria-label="Close window" onclick={() => win.close()}><Icon name="close" size={14} /></button>
  </div>
</header>

<style>
  .titlebar {
    height: var(--titlebar-h);
    display: flex;
    align-items: flex-end;
    padding-left: 8px;
    gap: 6px;
  }

  .private-badge {
    align-self: center;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 9px 3px 7px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
    font-size: 12px;
    pointer-events: none;
  }

  .strip {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: flex-end;
    gap: 2px;
    overflow-x: auto;
    scrollbar-width: none;
    height: 100%;
  }
  .strip::-webkit-scrollbar {
    display: none;
  }

  .tab {
    position: relative;
    flex: 0 1 220px;
    min-width: 72px;
    height: 34px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 6px 0 11px;
    border-radius: 10px 10px 0 0;
    color: var(--ice-muted);
    transition: background var(--fast) var(--ease), color var(--fast) var(--ease);
    animation: tab-in var(--med) var(--ease);
  }
  .tab:hover {
    background: var(--glacier);
    color: var(--ice-text);
  }
  .tab.active {
    background: var(--snow);
    color: var(--ice-text);
  }
  /* The luminous edge: the active tab is a sheet of clear ice. */
  .tab.active::before {
    content: "";
    position: absolute;
    left: 10px;
    right: 10px;
    top: 0;
    height: 2px;
    border-radius: 0 0 2px 2px;
    background: var(--accent);
    box-shadow: 0 0 10px var(--accent);
  }
  @keyframes tab-in {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }

  .favicon {
    flex: none;
    width: 16px;
    height: 16px;
    display: grid;
    place-items: center;
  }
  .favicon img {
    border-radius: 3px;
  }
  .spinner {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    border: 2px solid var(--accent-soft);
    border-top-color: var(--accent);
    animation: spin 700ms linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .label {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .close {
    flex: none;
    width: 20px;
    height: 20px;
    border-radius: 6px;
    display: grid;
    place-items: center;
    opacity: 0;
    transition: opacity var(--fast) var(--ease), background var(--fast) var(--ease);
  }
  .tab:hover .close,
  .tab.active .close {
    opacity: 0.75;
  }
  .close:hover {
    opacity: 1 !important;
    background: var(--glacier-strong);
  }
  .tab:not(.active):not(:hover) .close {
    pointer-events: none;
  }

  .new-tab {
    flex: none;
    align-self: center;
    margin-left: 2px;
  }
  .drag-space {
    flex: 1 0 48px;
    align-self: stretch;
  }
  .strip {
    flex: 0 1 auto;
  }
  .tab.dragging {
    opacity: 0.45;
  }
  .tab.drop-before::after,
  .tab.drop-after::after {
    content: "";
    position: absolute;
    top: 6px;
    bottom: 6px;
    width: 2px;
    border-radius: 1px;
    background: var(--accent);
    box-shadow: 0 0 8px var(--accent);
  }
  .tab.drop-before::after {
    left: -2px;
  }
  .tab.drop-after::after {
    right: -2px;
  }

  .window-controls {
    display: flex;
    align-self: stretch;
  }
  .window-controls button {
    width: 46px;
    display: grid;
    place-items: center;
    color: var(--ice-muted);
    transition: background var(--fast) var(--ease), color var(--fast) var(--ease);
  }
  .window-controls button:hover {
    background: var(--glacier);
    color: var(--ice-text);
  }
  .window-controls .quit:hover {
    background: #d92f2f;
    color: #fff;
  }
</style>
