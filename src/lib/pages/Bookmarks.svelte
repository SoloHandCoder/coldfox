<script lang="ts">
  import { api, type Bookmark } from "../api";
  import Icon from "../components/Icon.svelte";

  let { bookmarks }: { bookmarks: Bookmark[] } = $props();
  let editing: number | null = $state(null);
  let draft = $state("");

  function startEdit(b: Bookmark) {
    editing = b.id;
    draft = b.title;
  }

  async function save(b: Bookmark) {
    if (draft.trim() && draft !== b.title) await api.bookmarkRename(b.id, draft.trim());
    editing = null;
  }
</script>

<section class="page">
  <header><h1>Bookmarks</h1></header>
  <ul>
    {#each bookmarks as b (b.id)}
      <li>
        {#if editing === b.id}
          <!-- svelte-ignore a11y_autofocus -->
          <input
            class="rename"
            bind:value={draft}
            autofocus
            aria-label="Bookmark name"
            onkeydown={(e) => {
              if (e.key === "Enter") save(b);
              if (e.key === "Escape") editing = null;
            }}
            onblur={() => save(b)}
          />
        {:else}
          <button class="link" onclick={() => api.tabCreate(b.url)} title={b.url}>
            <span class="title">{b.title || b.url}</span>
            <span class="url">{b.url}</span>
          </button>
        {/if}
        <button class="icon-btn" aria-label="Rename bookmark" onclick={() => startEdit(b)}><Icon name="edit" size={14} /></button>
        <button class="icon-btn" aria-label="Delete bookmark" onclick={() => api.bookmarkRemove(b.id)}><Icon name="trash" size={14} /></button>
      </li>
    {:else}
      <p class="empty">No bookmarks yet. Click the star in the address bar, or press Ctrl+D, to save the page you're on.</p>
    {/each}
  </ul>
</section>

<style>
  .rename {
    flex: 1;
    height: 32px;
    padding: 0 10px;
    border: 0;
    outline: 2px solid var(--accent);
    border-radius: 8px;
    background: var(--snow);
  }
</style>
