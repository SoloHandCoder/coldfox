<script lang="ts">
  import { onMount } from "svelte";
  import { api, type HistoryEntry } from "../api";
  import { tabsState } from "../tabs.svelte";
  import Icon from "../components/Icon.svelte";

  let query = $state("");
  let entries: HistoryEntry[] = $state([]);
  let clearOpen = $state(false);
  let seq = 0;

  async function load() {
    const mine = ++seq;
    const r = await api.historySearch(query, 1000);
    if (mine === seq) entries = r;
  }
  onMount(load);

  const groups = $derived.by(() => {
    const out: { day: string; items: HistoryEntry[] }[] = [];
    const fmt = new Intl.DateTimeFormat(undefined, { weekday: "long", month: "long", day: "numeric" });
    const today = new Date().toDateString();
    const yesterday = new Date(Date.now() - 86_400_000).toDateString();
    for (const e of entries) {
      const d = new Date(e.visited_at);
      const day = d.toDateString() === today ? "Today" : d.toDateString() === yesterday ? "Yesterday" : fmt.format(d);
      if (out.at(-1)?.day !== day) out.push({ day, items: [] });
      out.at(-1)!.items.push(e);
    }
    return out;
  });

  const time = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });

  async function remove(id: number) {
    await api.historyDelete(id);
    entries = entries.filter((e) => e.id !== id);
  }

  let clearCookies = $state(false);
  let clearCache = $state(true);

  async function clear(range: "hour" | "day" | "week" | "all") {
    await api.clearBrowsingData(range, clearCookies, clearCache);
    clearOpen = false;
    load();
  }
</script>

<section class="page">
  <header>
    <h1>History</h1>
    <div class="actions">
      <label class="find">
        <Icon name="search" size={14} />
        <input bind:value={query} oninput={load} placeholder="Search history" aria-label="Search history" />
      </label>
      <button class="secondary" onclick={() => (clearOpen = !clearOpen)}>Clear browsing data</button>
    </div>
  </header>

  {#if clearOpen}
    <div class="clear">
      <span>History, plus</span>
      <label class="check"><input type="checkbox" bind:checked={clearCache} /> Cached files</label>
      <label class="check"><input type="checkbox" bind:checked={clearCookies} /> Cookies and site data (signs you out)</label>
      <span>from</span>
      <button onclick={() => clear("hour")}>The last hour</button>
      <button onclick={() => clear("day")}>The last day</button>
      <button onclick={() => clear("week")}>The last week</button>
      <button class="danger" onclick={() => clear("all")}>All time</button>
    </div>
  {/if}

  {#if tabsState.private}
    <p class="empty">Private windows don't save history. Pages from normal windows are listed here.</p>
  {/if}

  {#each groups as g (g.day)}
    <h2>{g.day}</h2>
    <ul>
      {#each g.items as e (e.id)}
        <li>
          <time>{time.format(new Date(e.visited_at))}</time>
          <button class="link" onclick={() => api.tabCreate(e.url)} title={e.url}>
            <span class="title">{e.title || e.url}</span>
            <span class="url">{e.url}</span>
          </button>
          <button class="icon-btn" aria-label="Remove from history" onclick={() => remove(e.id)}><Icon name="trash" size={14} /></button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="empty">{query ? "Nothing in your history matches that search." : "Pages you visit in normal windows will show up here."}</p>
  {/each}
</section>

<style>
  .clear {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-bottom: 24px;
    padding: 12px 14px;
    border-radius: 12px;
    background: var(--snow);
    box-shadow: 0 0 0 1px var(--edge);
  }
  .clear span {
    color: var(--ice-muted);
    margin-right: 4px;
  }
  .clear button {
    height: 30px;
    padding: 0 12px;
    border-radius: 15px;
    background: var(--glacier);
  }
  .clear button:hover {
    background: var(--glacier-strong);
  }
  .clear .check {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-right: 6px;
  }
  .clear .check input {
    accent-color: var(--accent);
  }
  .clear .danger {
    color: var(--danger);
  }
  time {
    width: 72px;
    flex: none;
    color: var(--ice-muted);
    font-variant-numeric: tabular-nums;
  }
</style>
