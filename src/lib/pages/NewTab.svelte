<script lang="ts">
  import { onMount } from "svelte";
  import { api, type HistoryEntry, type Settings } from "../api";
  import { activeTab, tabsState } from "../tabs.svelte";
  import Icon from "../components/Icon.svelte";

  let { settings }: { settings: Settings | null } = $props();

  let query = $state("");
  let browsersFound = $state(false);
  const offerImport = $derived(!!settings && !settings.import_offered && !tabsState.private && browsersFound);

  async function closeImportCard(open: boolean) {
    if (settings) await api.settingsSet({ ...settings, import_offered: true });
    if (open) api.openInternal("import");
  }
  let sites: HistoryEntry[] = $state([]);
  let box: HTMLInputElement | undefined = $state();

  onMount(async () => {
    box?.focus();
    // Private windows show no shortcuts from history.
    if (!tabsState.private) sites = await api.topSites(8);
    if (settings && !settings.import_offered) browsersFound = (await api.importSources()).some((s) => s.found);
  });

  function go(text: string) {
    const tab = activeTab();
    if (tab && text.trim()) api.tabNavigate(tab.id, text.trim());
  }

  function host(url: string) {
    try {
      return new URL(url).hostname.replace(/^www\./, "");
    } catch {
      return url;
    }
  }
</script>

<section class="newtab">
  <img class="mark" src="/coldfox.svg" alt="" width="72" height="72" />
  <h1>Coldfox</h1>
  {#if tabsState.private}
    <p class="note">This is a private window. Your history, cookies and site data from it are deleted when you close it.</p>
  {/if}
  <form class="search" onsubmit={(e) => { e.preventDefault(); go(query); }}>
    <Icon name="search" size={18} />
    <input bind:this={box} bind:value={query} placeholder="Search or type a web address" spellcheck="false" aria-label="Search or type a web address" />
  </form>
  {#if offerImport}
    <div class="import-card" role="note">
      <Icon name="import" size={18} />
      <span>Moving from Chrome, Edge or Firefox? Bring your bookmarks, history and passwords along.</span>
      <button class="go" onclick={() => closeImportCard(true)}>Import</button>
      <button class="icon-btn" aria-label="No thanks" onclick={() => closeImportCard(false)}><Icon name="close" size={13} /></button>
    </div>
  {/if}
  {#if sites.length}
    <nav class="sites" aria-label="Your most visited sites">
      {#each sites as s (s.id)}
        <button onclick={() => go(s.url)} title={s.url}>
          <span class="tile">{host(s.url).charAt(0).toUpperCase()}</span>
          <span class="name">{s.title || host(s.url)}</span>
        </button>
      {/each}
    </nav>
  {/if}
</section>

<style>
  .newtab {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding-top: 18vh;
    background:
      radial-gradient(1200px 500px at 50% -10%, var(--accent-soft), transparent 70%),
      var(--page-bg);
  }
  .mark {
    margin-bottom: 14px;
    filter: drop-shadow(0 10px 24px rgba(59, 130, 246, 0.35));
  }
  h1 {
    margin: 0 0 28px;
    font: 600 56px/1 var(--font-display);
    letter-spacing: -0.035em;
    color: var(--ice-text);
  }
  .note {
    margin: -12px 0 24px;
    max-width: 46ch;
    text-align: center;
    color: var(--ice-muted);
  }
  .search {
    width: min(600px, 86vw);
    height: 52px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 20px;
    border-radius: 26px;
    background: var(--snow);
    color: var(--ice-muted);
    box-shadow: 0 0 0 1px var(--edge), 0 12px 30px -16px rgba(14, 42, 71, 0.4);
    transition: box-shadow var(--fast) var(--ease);
  }
  .search:focus-within {
    box-shadow: 0 0 0 2px var(--accent), 0 0 0 6px var(--accent-soft), 0 12px 30px -16px rgba(14, 42, 71, 0.4);
  }
  input {
    flex: 1;
    border: 0;
    outline: 0;
    background: transparent;
    font-size: 16px;
    color: var(--ice-text);
    user-select: text;
  }
  .sites {
    margin-top: 40px;
    display: grid;
    grid-template-columns: repeat(4, 96px);
    gap: 10px 18px;
  }
  .sites button {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 10px 4px;
    border-radius: 12px;
  }
  .sites button:hover {
    background: var(--glacier);
  }
  .tile {
    width: 44px;
    height: 44px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--snow);
    color: var(--accent);
    font: 600 18px var(--font-display);
    box-shadow: 0 0 0 1px var(--edge);
  }
  .name {
    max-width: 100%;
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--ice-text);
  }
  .import-card {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 22px;
    padding: 10px 10px 10px 16px;
    max-width: 640px;
    border-radius: 14px;
    background: var(--snow);
    box-shadow: 0 0 0 1px var(--edge), 0 8px 24px var(--accent-soft);
    color: var(--ice-text);
    animation: card-in var(--med) var(--ease);
  }
  .import-card :global(svg) {
    flex: none;
    color: var(--accent);
  }
  .import-card .go {
    flex: none;
    height: 30px;
    padding: 0 14px;
    border-radius: 15px;
    background: var(--accent);
    color: #fff;
    font-weight: 600;
  }
  @keyframes card-in {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
</style>
