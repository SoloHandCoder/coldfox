<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { api, type TabState } from "../api";
  import { tabsState } from "../tabs.svelte";
  import Icon from "./Icon.svelte";

  const win = getCurrentWindow();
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
  <div class="strip" bind:this={strip} onwheel={onWheel} role="tablist" data-tauri-drag-region>
    {#each tabsState.tabs as t (t.id)}
      <div
        class="tab"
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
            <Icon name={t.internal === "settings" ? "gear" : t.internal === "history" ? "clock" : t.internal === "bookmarks" ? "bookmarks" : "globe"} size={14} />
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
    <button class="icon-btn new-tab" aria-label="New tab" onclick={() => api.tabCreate()}>
      <Icon name="plus" />
    </button>
  </div>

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
