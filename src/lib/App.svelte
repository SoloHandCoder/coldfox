<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import "./theme.css";
  import "./pages/page.css";
  import { api, type Bookmark, type Settings, type TabsChanged } from "./api";
  import { activeTab, applyTabs, tabsState } from "./tabs.svelte";
  import { matchShortcut, type Action } from "./shortcuts";
  import TitleBar from "./components/TitleBar.svelte";
  import Toolbar from "./components/Toolbar.svelte";
  import BookmarksBar from "./components/BookmarksBar.svelte";
  import NewTab from "./pages/NewTab.svelte";
  import History from "./pages/History.svelte";
  import Bookmarks from "./pages/Bookmarks.svelte";
  import SettingsPage from "./pages/Settings.svelte";

  let settings: Settings | null = $state(null);
  let bookmarks: Bookmark[] = $state([]);
  let content: HTMLElement | undefined = $state();
  let toolbar: Toolbar | undefined = $state();
  let systemDark = $state(matchMedia("(prefers-color-scheme: dark)").matches);
  const overlays = new Map<string, boolean>();
  let overlay = $state(false);

  const tab = $derived(activeTab());
  const bookmarked = $derived(!!tab && bookmarks.some((b) => b.url === tab.url));

  $effect(() => {
    const root = document.documentElement;
    const dark = settings?.theme === "dark" || (settings?.theme !== "light" && systemDark);
    root.dataset.theme = dark ? "dark" : "light";
    root.dataset.private = String(tabsState.private);
  });

  function setOverlay(key: string, on: boolean) {
    overlays.set(key, on);
    const any = [...overlays.values()].some(Boolean);
    if (any !== overlay) {
      overlay = any;
      api.setOverlay(any);
    }
  }

  function reportBounds() {
    if (!content) return;
    const r = content.getBoundingClientRect();
    api.setContentBounds(r.left, r.top, r.width, r.height);
  }

  async function toggleBookmark() {
    if (tab && !tab.internal) await api.bookmarkToggle(tab.url, tab.title);
  }

  function run(action: Action) {
    const t = activeTab();
    const i = tabsState.tabs.findIndex((x) => x.id === tabsState.active);
    const n = tabsState.tabs.length;
    switch (action) {
      case "newTab": return api.tabCreate();
      case "closeTab": return t && api.tabClose(t.id);
      case "focusOmnibox": return toolbar?.focusOmnibox();
      case "nextTab": return n && api.tabActivate(tabsState.tabs[(i + 1) % n].id);
      case "prevTab": return n && api.tabActivate(tabsState.tabs[(i - 1 + n) % n].id);
      case "reopenTab": return api.tabReopenClosed();
      case "newWindow": return api.windowNew(false);
      case "newPrivateWindow": return api.windowNew(true);
      case "reload": return t && !t.internal && api.tabReload(t.id);
      case "back": return t && api.tabBack(t.id);
      case "forward": return t && api.tabForward(t.id);
      case "history": return api.openInternal("history");
      case "bookmarkPage": return toggleBookmark();
    }
  }

  function onKey(e: KeyboardEvent) {
    const action = matchShortcut(e);
    if (action) {
      e.preventDefault();
      run(action);
    }
  }

  onMount(() => {
    const media = matchMedia("(prefers-color-scheme: dark)");
    const onScheme = () => (systemDark = media.matches);
    media.addEventListener("change", onScheme);

    const observer = new ResizeObserver(reportBounds);
    if (content) observer.observe(content);
    window.addEventListener("resize", reportBounds);

    const loadBookmarks = async () => (bookmarks = await api.bookmarksList());
    const unlisten = Promise.all([
      listen<TabsChanged>("tabs:changed", (e) => applyTabs(e.payload)),
      listen<{ action: Action }>("shortcut", (e) => run(e.payload.action)),
      listen<Settings>("settings:changed", (e) => (settings = e.payload)),
      listen("bookmarks:changed", loadBookmarks),
    ]);
    api.tabsList().then(applyTabs);
    api.settingsGet().then((s) => (settings = s));
    loadBookmarks();
    reportBounds();

    return () => {
      media.removeEventListener("change", onScheme);
      observer.disconnect();
      window.removeEventListener("resize", reportBounds);
      unlisten.then((fns) => fns.forEach((f) => f()));
    };
  });

  // Bookmarks bar appearing/disappearing moves the content area.
  $effect(() => {
    void settings?.show_bookmarks_bar;
    queueMicrotask(reportBounds);
  });
</script>

<svelte:window onkeydown={onKey} />

<div class="app">
  <TitleBar />
  <Toolbar bind:this={toolbar} {bookmarked} onToggleBookmark={toggleBookmark} onOverlay={setOverlay} />
  {#if settings?.show_bookmarks_bar}
    <BookmarksBar {bookmarks} />
  {/if}
  <main class="content" bind:this={content}>
    {#if tab?.internal === "newtab"}
      <NewTab />
    {:else if tab?.internal === "history"}
      <History />
    {:else if tab?.internal === "bookmarks"}
      <Bookmarks {bookmarks} />
    {:else if tab?.internal === "settings" && settings}
      <SettingsPage {settings} />
    {/if}
    {#if overlay && !tab?.internal}
      <div class="frost-veil" aria-hidden="true"></div>
    {/if}
  </main>
</div>

<style>
  .app {
    height: 100vh;
    display: flex;
    flex-direction: column;
  }
  .content {
    position: relative;
    flex: 1;
    min-height: 0;
    background: var(--page-bg);
  }
  /* While a menu or suggestions cover the page, the page sits under frost. */
  .frost-veil {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(900px 400px at 50% 0%, var(--accent-soft), transparent 70%),
      var(--veil);
    backdrop-filter: blur(8px);
    animation: veil var(--med) var(--ease);
  }
  @keyframes veil {
    from {
      opacity: 0;
    }
  }
</style>
