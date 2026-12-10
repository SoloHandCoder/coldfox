<script lang="ts">
  import { api, type Bookmark } from "../api";
  import { activeTab } from "../tabs.svelte";

  let { bookmarks }: { bookmarks: Bookmark[] } = $props();

  function open(b: Bookmark, e: MouseEvent) {
    const tab = activeTab();
    if (e.button === 1 || e.ctrlKey || !tab) api.tabCreate(b.url);
    else api.tabNavigate(tab.id, b.url);
  }
</script>

<div class="bar">
  {#each bookmarks as b (b.id)}
    <button title={b.url} onclick={(e) => open(b, e)} onauxclick={(e) => e.button === 1 && open(b, e)}>{b.title || b.url}</button>
  {:else}
    <span class="empty">Bookmarks you add with the star show up here.</span>
  {/each}
</div>

<style>
  .bar {
    height: var(--bookmarks-h);
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 0 8px;
    background: var(--snow);
    box-shadow: 0 1px 0 var(--edge);
    overflow: hidden;
  }
  button {
    max-width: 180px;
    height: 24px;
    padding: 0 10px;
    border-radius: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 12px;
    color: var(--ice-text);
  }
  button:hover {
    background: var(--glacier);
  }
  .empty {
    font-size: 12px;
    color: var(--ice-muted);
    padding-left: 4px;
  }
</style>
