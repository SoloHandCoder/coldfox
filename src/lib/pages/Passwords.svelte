<script lang="ts">
  import { api, type Login } from "../api";
  import Icon from "../components/Icon.svelte";

  let logins: Login[] = $state([]);
  let query = $state("");
  let shown: Record<number, string> = $state({});
  let editing: number | null = $state(null);
  let editUser = $state("");
  let editPass = $state("");
  let error = $state("");
  let copied: number | null = $state(null);

  const filtered = $derived(
    logins.filter((l) => `${l.origin} ${l.username}`.toLowerCase().includes(query.trim().toLowerCase())),
  );

  async function load() {
    logins = await api.passwordsList();
  }
  load();

  function host(origin: string) {
    return origin.replace(/^https?:\/\//, "");
  }

  async function reveal(l: Login): Promise<string | null> {
    error = "";
    if (shown[l.id] !== undefined) return shown[l.id];
    try {
      const p = await api.passwordReveal(l.id);
      return p;
    } catch (e) {
      error = String(e);
      return null;
    }
  }

  async function toggleShow(l: Login) {
    if (shown[l.id] !== undefined) {
      const { [l.id]: _, ...rest } = shown;
      shown = rest;
      return;
    }
    const p = await reveal(l);
    if (p !== null) shown = { ...shown, [l.id]: p };
  }

  async function copy(l: Login) {
    const p = await reveal(l);
    if (p === null) return;
    await navigator.clipboard.writeText(p);
    copied = l.id;
    setTimeout(() => copied === l.id && (copied = null), 1500);
  }

  function startEdit(l: Login) {
    editing = l.id;
    editUser = l.username;
    editPass = "";
  }

  async function saveEdit(l: Login) {
    error = "";
    try {
      await api.passwordUpdate(l.id, editUser, editPass || null);
      editing = null;
      const { [l.id]: _, ...rest } = shown;
      shown = rest;
      load();
    } catch (e) {
      error = String(e);
    }
  }

  async function remove(l: Login) {
    await api.passwordDelete(l.id);
    logins = logins.filter((x) => x.id !== l.id);
  }
</script>

<section class="page">
  <header>
    <h1>Passwords</h1>
    <div class="actions">
      <label class="find">
        <Icon name="search" size={14} />
        <input bind:value={query} placeholder="Search passwords" aria-label="Search passwords" />
      </label>
      <button class="secondary" onclick={() => api.openInternal("import")}>Import</button>
    </div>
  </header>

  <p class="hint intro">
    Saved on this PC only, encrypted so that only your Windows account can read them. Showing or copying a password
    asks Windows Hello first.
  </p>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if filtered.length}
    <div class="group">
      {#each filtered as l (l.id)}
        <div class="row">
          {#if editing === l.id}
            <div class="edit">
              <span class="ellipsis site">{host(l.origin)}</span>
              <input class="field" bind:value={editUser} aria-label="Username" placeholder="Username" />
              <input class="field" bind:value={editPass} type="password" aria-label="New password" placeholder="New password (leave empty to keep)" />
              <button class="primary" onclick={() => saveEdit(l)}>Save</button>
              <button class="secondary" onclick={() => (editing = null)}>Cancel</button>
            </div>
          {:else}
            <div class="text-col">
              <strong class="ellipsis">{host(l.origin)}</strong>
              <small class="ellipsis">{l.username || "(no username)"}</small>
            </div>
            <code class="secret" class:masked={shown[l.id] === undefined}>{shown[l.id] ?? "••••••••••"}</code>
            <div class="tools">
              <button class="icon-btn" aria-label={shown[l.id] === undefined ? "Show password" : "Hide password"} onclick={() => toggleShow(l)}><Icon name="eye" size={15} /></button>
              <button class="icon-btn" aria-label="Copy password" onclick={() => copy(l)}><Icon name={copied === l.id ? "check" : "copy"} size={15} /></button>
              <button class="icon-btn" aria-label="Edit" onclick={() => startEdit(l)}><Icon name="edit" size={15} /></button>
              <button class="icon-btn" aria-label="Delete" onclick={() => remove(l)}><Icon name="trash" size={15} /></button>
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {:else}
    <p class="empty">
      {query ? "No saved password matches that search." : "When you sign in to a site, Coldfox offers to save the password here."}
    </p>
  {/if}
</section>

<style>
  .intro {
    margin: -12px 0 20px;
    max-width: 70ch;
  }
  .text-col {
    flex: 1;
  }
  .secret {
    flex: none;
    width: 180px;
    font: 13px ui-monospace, "Cascadia Mono", Consolas, monospace;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    user-select: text;
  }
  .secret.masked {
    color: var(--ice-muted);
    letter-spacing: 0.1em;
  }
  .tools {
    display: flex;
    gap: 2px;
  }
  .edit {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .edit .site {
    width: 150px;
    font-weight: 600;
  }
  .edit .field {
    flex: 1;
    min-width: 0;
  }
</style>
