<script lang="ts">
  import { api, type Suggestion } from "../api";
  import { activeTab } from "../tabs.svelte";
  import Icon from "./Icon.svelte";

  let { bookmarked, onToggleBookmark, onOverlay }: {
    bookmarked: boolean;
    onToggleBookmark: () => void;
    onOverlay: (on: boolean) => void;
  } = $props();

  type Row = { kind: "search" | "bookmark" | "history" | "remote"; text: string; sub?: string; value: string };

  let input: HTMLInputElement | undefined = $state();
  let value = $state("");
  let editing = $state(false);
  let rows: Row[] = $state([]);
  let selected = $state(0);
  let seq = 0;

  const tab = $derived(activeTab());
  const shown = $derived(tab?.internal ? "" : (tab?.url ?? ""));
  const secure = $derived(shown.startsWith("https://"));
  const open = $derived(editing && rows.length > 0 && value.trim().length > 0);

  $effect(() => {
    if (!editing) value = shown;
  });

  $effect(() => {
    onOverlay(open);
  });

  export function focus() {
    input?.focus();
    input?.select();
  }

  async function refresh() {
    const q = value;
    const mine = ++seq;
    if (!q.trim()) {
      rows = [];
      return;
    }
    const s = await api.omniboxSuggest(q);
    if (mine !== seq) return;
    const fromLocal = (x: Suggestion): Row => ({ kind: x.kind, text: x.title || x.url, sub: x.url, value: x.url });
    rows = [
      { kind: "search", text: q, sub: `Search ${s.engine_name}`, value: q },
      ...s.local.map(fromLocal),
      ...s.remote.filter((r) => r !== q).map((r): Row => ({ kind: "remote", text: r, value: r })),
    ];
    selected = 0;
  }

  function go(text: string) {
    if (!tab || !text.trim()) return;
    api.tabNavigate(tab.id, text.trim());
    editing = false;
    rows = [];
    input?.blur();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      go(open ? rows[selected].value : value);
    } else if (e.key === "Escape") {
      editing = false;
      rows = [];
      value = shown;
      input?.blur();
    } else if (e.key === "ArrowDown" && open) {
      e.preventDefault();
      selected = (selected + 1) % rows.length;
    } else if (e.key === "ArrowUp" && open) {
      e.preventDefault();
      selected = (selected - 1 + rows.length) % rows.length;
    }
  }
</script>

<div class="omnibox" class:focused={editing}>
  <span class="lead" title={secure ? "Secure connection" : ""}>
    <Icon name={secure ? "lock" : "search"} size={14} />
  </span>
  <input
    bind:this={input}
    bind:value
    spellcheck="false"
    autocomplete="off"
    placeholder="Search or type a web address"
    aria-label="Address and search bar"
    onfocus={() => {
      editing = true;
      input?.select();
    }}
    onblur={() => setTimeout(() => {
      editing = false;
      rows = [];
    }, 120)}
    oninput={refresh}
    onkeydown={onKey}
  />
  {#if tab && !tab.internal}
    <button class="star" class:on={bookmarked} aria-label={bookmarked ? "Remove bookmark" : "Bookmark this page"} onclick={onToggleBookmark}>
      <Icon name="star" />
    </button>
  {/if}

  {#if open}
    <ul class="suggestions" role="listbox">
      {#each rows as r, i}
        <li
          role="option"
          aria-selected={i === selected}
          class:selected={i === selected}
          onmousedown={(e) => {
            e.preventDefault();
            go(r.value);
          }}
          onmouseenter={() => (selected = i)}
        >
          <Icon name={r.kind === "bookmark" ? "star" : r.kind === "history" ? "clock" : "search"} size={14} />
          <span class="text">{r.text}</span>
          {#if r.sub}<span class="sub">{r.sub}</span>{/if}
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .omnibox {
    position: relative;
    flex: 1;
    height: 34px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 6px 0 12px;
    border-radius: 17px;
    background: var(--frost);
    box-shadow: inset 0 0 0 1px var(--edge);
    transition: box-shadow var(--fast) var(--ease), background var(--fast) var(--ease);
  }
  .omnibox:hover {
    background: var(--glacier);
  }
  .omnibox.focused {
    background: var(--snow);
    box-shadow: inset 0 0 0 2px var(--accent), 0 0 0 4px var(--accent-soft);
  }
  .lead {
    display: grid;
    color: var(--ice-muted);
  }
  input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: transparent;
    font-size: 14px;
    user-select: text;
  }
  input::placeholder {
    color: var(--ice-muted);
  }
  .star {
    width: 28px;
    height: 28px;
    border-radius: 14px;
    display: grid;
    place-items: center;
    color: var(--ice-muted);
    transition: color var(--fast) var(--ease), background var(--fast) var(--ease);
  }
  .star:hover {
    background: var(--glacier-strong);
  }
  .star.on {
    color: var(--accent);
  }
  .star.on :global(path) {
    fill: currentColor;
  }

  .suggestions {
    position: absolute;
    z-index: 20;
    left: 0;
    right: 0;
    top: calc(100% + 6px);
    margin: 0;
    padding: 6px;
    list-style: none;
    border-radius: 14px;
    background: var(--snow);
    box-shadow: 0 0 0 1px var(--edge), 0 18px 40px -12px rgba(14, 42, 71, 0.35);
    animation: drop var(--med) var(--ease);
  }
  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 36px;
    padding: 0 10px;
    border-radius: 9px;
    color: var(--ice-muted);
  }
  li.selected {
    background: var(--accent-soft);
    color: var(--ice-text);
  }
  .text {
    color: var(--ice-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 55%;
  }
  .sub {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 12px;
  }
</style>
