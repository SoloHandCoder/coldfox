<script lang="ts">
  import { api } from "../api";
  import { activeTab } from "../tabs.svelte";
  import { downloads, inProgress, overallProgress } from "../downloads.svelte";
  import Icon from "./Icon.svelte";
  import Omnibox from "./Omnibox.svelte";

  let { bookmarked, onToggleBookmark, onOverlay }: {
    bookmarked: boolean;
    onToggleBookmark: () => void;
    onOverlay: (key: string, on: boolean) => void;
  } = $props();

  let omnibox: Omnibox | undefined = $state();
  let menuOpen = $state(false);
  const tab = $derived(activeTab());
  const web = $derived(!!tab && !tab.internal);

  export function focusOmnibox() {
    omnibox?.focus();
  }

  $effect(() => onOverlay("menu", menuOpen));

  function menu(action: () => unknown) {
    menuOpen = false;
    action();
  }

  const items: { icon: string; label: string; keys: string; run: () => unknown }[] = [
    { icon: "plus", label: "New tab", keys: "Ctrl+T", run: () => api.tabCreate() },
    { icon: "window", label: "New window", keys: "Ctrl+N", run: () => api.windowNew(false) },
    { icon: "mask", label: "New private window", keys: "Ctrl+Shift+N", run: () => api.windowNew(true) },
    { icon: "clock", label: "History", keys: "Ctrl+H", run: () => api.openInternal("history") },
    { icon: "bookmarks", label: "Bookmarks", keys: "", run: () => api.openInternal("bookmarks") },
    { icon: "download", label: "Downloads", keys: "Ctrl+J", run: () => api.openInternal("downloads") },
    { icon: "key", label: "Passwords", keys: "", run: () => api.openInternal("passwords") },
    { icon: "import", label: "Import from another browser", keys: "", run: () => api.openInternal("import") },
    { icon: "gear", label: "Settings", keys: "", run: () => api.openInternal("settings") },
  ];
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && (menuOpen = false)} />

<nav class="toolbar">
  <button class="icon-btn" aria-label="Back" disabled={!tab?.can_go_back} onclick={() => tab && api.tabBack(tab.id)}>
    <Icon name="back" />
  </button>
  <button class="icon-btn" aria-label="Forward" disabled={!tab?.can_go_forward} onclick={() => tab && api.tabForward(tab.id)}>
    <Icon name="forward" />
  </button>
  {#if tab?.loading}
    <button class="icon-btn" aria-label="Stop loading" onclick={() => tab && api.tabStop(tab.id)}><Icon name="stop" /></button>
  {:else}
    <button class="icon-btn" aria-label="Reload" disabled={!web} onclick={() => tab && api.tabReload(tab.id)}><Icon name="reload" /></button>
  {/if}

  <Omnibox bind:this={omnibox} {bookmarked} {onToggleBookmark} onOverlay={(on) => onOverlay("omnibox", on)} />

  {#if downloads.items.length}
    {@const p = overallProgress()}
    <button
      class="icon-btn downloads"
      class:busy={inProgress().length > 0}
      aria-label={inProgress().length ? `Downloads, ${inProgress().length} in progress` : "Downloads"}
      title="Downloads"
      onclick={() => api.openInternal("downloads")}
    >
      <Icon name="download" />
      {#if inProgress().length}
        <svg class="ring" viewBox="0 0 32 32" aria-hidden="true">
          <circle cx="16" cy="16" r="14" pathLength="100" stroke-dasharray={p === null ? "25 75" : `${Math.max(3, p * 100)} 100`} class:spin={p === null} />
        </svg>
      {/if}
    </button>
  {/if}

  <div class="menu-wrap">
    <button class="icon-btn" aria-label="Menu" aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}>
      <Icon name="menu" />
    </button>
    {#if menuOpen}
      <div class="scrim" role="presentation" onmousedown={() => (menuOpen = false)}></div>
      <div class="menu" role="menu">
        {#each items as item}
          <button role="menuitem" onclick={() => menu(item.run)}>
            <Icon name={item.icon} size={15} />
            <span>{item.label}</span>
            <kbd>{item.keys}</kbd>
          </button>
        {/each}
      </div>
    {/if}
  </div>

  {#if tab?.loading}
    <div class="loading" aria-hidden="true"></div>
  {/if}
</nav>

<style>
  .toolbar {
    position: relative;
    height: var(--toolbar-h);
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0 8px;
    background: var(--snow);
    box-shadow: 0 1px 0 var(--edge);
  }

  /* The one bold moment: a sweep of cold light while a page loads. */
  .loading {
    position: absolute;
    left: 0;
    right: 0;
    bottom: -1px;
    height: 2px;
    overflow: hidden;
  }
  .loading::after {
    content: "";
    position: absolute;
    inset: 0;
    width: 40%;
    background: linear-gradient(90deg, transparent, var(--accent), #bfe0ff, var(--accent), transparent);
    box-shadow: 0 0 12px var(--accent);
    animation: sweep 1.1s var(--ease) infinite;
  }
  @keyframes sweep {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(260%);
    }
  }

  .menu-wrap {
    position: relative;
  }
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 29;
  }
  .menu {
    position: absolute;
    z-index: 30;
    right: 0;
    top: calc(100% + 6px);
    width: 260px;
    padding: 6px;
    border-radius: 14px;
    background: var(--snow);
    box-shadow: 0 0 0 1px var(--edge), 0 18px 40px -12px rgba(14, 42, 71, 0.35);
    animation: drop var(--med) var(--ease);
    transform-origin: top right;
  }
  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(-4px) scale(0.98);
    }
  }
  .menu button {
    width: 100%;
    height: 34px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 10px;
    border-radius: 9px;
    color: var(--ice-muted);
  }
  .menu button:hover {
    background: var(--accent-soft);
    color: var(--ice-text);
  }
  .menu span {
    flex: 1;
    text-align: left;
    color: var(--ice-text);
  }
  kbd {
    font: 12px var(--font);
    color: var(--ice-muted);
  }
  .downloads {
    position: relative;
  }
  .downloads.busy {
    color: var(--accent);
  }
  .ring {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    transform: rotate(-90deg);
    pointer-events: none;
  }
  .ring circle {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2;
    stroke-linecap: round;
    transition: stroke-dasharray var(--med) var(--ease);
  }
  .ring circle.spin {
    transform-origin: center;
    animation: ring-spin 1s linear infinite;
  }
  @keyframes ring-spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
