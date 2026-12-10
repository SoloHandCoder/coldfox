<script lang="ts">
  import { api, type ImportResult, type ImportSource } from "../api";

  let sources: ImportSource[] = $state([]);
  let source = $state("");
  let what = $state({ bookmarks: true, history: true, passwords: true });
  let primary = $state("");
  let needsPrimary = $state(false);
  let busy = $state(false);
  let error = $state("");
  let done: string | null = $state(null);

  api.importSources().then((s) => {
    sources = s;
    source = s.find((x) => x.found)?.id ?? "";
  });

  const chosen = $derived(sources.find((s) => s.id === source));

  function plural(n: number, one: string, many: string) {
    return `${n.toLocaleString()} ${n === 1 ? one : many}`;
  }

  function summary(r: ImportResult) {
    const parts = [];
    if (what.bookmarks) parts.push(plural(r.bookmarks, "bookmark", "bookmarks"));
    if (what.history) parts.push(plural(r.history, "history page", "history pages"));
    if (what.passwords && chosen?.passwords_in_profile) parts.push(plural(r.passwords, "password", "passwords"));
    return `Imported ${parts.join(", ")} from ${chosen?.name}.`;
  }

  async function run() {
    if (!chosen) return;
    busy = true;
    error = "";
    done = null;
    try {
      const r = await api.importBrowser(
        chosen.id,
        what.bookmarks,
        what.history,
        what.passwords && chosen.passwords_in_profile,
        primary || null,
      );
      needsPrimary = r.needs_primary_password;
      done = summary(r);
      if (needsPrimary) {
        // Bookmarks and history are in; a second try only needs the passwords.
        what = { bookmarks: false, history: false, passwords: true };
        error = primary
          ? "That Firefox primary password isn't right. Try again to import passwords."
          : "Firefox protects its passwords with a primary password. Enter it below to import them.";
      }
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function csv() {
    error = "";
    done = null;
    try {
      const n = await api.importPasswordCsv();
      if (n !== null) done = `Imported ${plural(n, "password", "passwords")} from the file. Passwords you already had were left as they were.`;
    } catch (e) {
      error = String(e);
    }
  }
</script>

<section class="page">
  <header>
    <h1>Import</h1>
  </header>
  <p class="hint intro">Bring your bookmarks, history and passwords from another browser on this PC. Everything is read here, on your computer.</p>

  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if done}<p class="done" role="status">{done}</p>{/if}

  <div class="group">
    <div class="row">
      <div class="text-col"><strong>From</strong></div>
      <div class="choices" role="radiogroup" aria-label="Browser">
        {#each sources as s}
          <label class="choice" class:off={!s.found}>
            <input type="radio" name="source" value={s.id} bind:group={source} disabled={!s.found} />
            {s.name}{#if !s.found}<small> (not found)</small>{/if}
          </label>
        {/each}
      </div>
    </div>
    <div class="row">
      <div class="text-col"><strong>What</strong></div>
      <div class="choices">
        <label class="choice"><input type="checkbox" bind:checked={what.bookmarks} /> Bookmarks</label>
        <label class="choice"><input type="checkbox" bind:checked={what.history} /> History</label>
        {#if chosen?.passwords_in_profile}
          <label class="choice"><input type="checkbox" bind:checked={what.passwords} /> Passwords</label>
        {/if}
      </div>
    </div>
    {#if chosen?.passwords_in_profile && what.passwords && needsPrimary}
      <div class="row">
        <div class="text-col"><strong>Firefox primary password</strong><small>Used once to read your Firefox passwords. Coldfox doesn't keep it.</small></div>
        <input class="field" type="password" bind:value={primary} aria-label="Firefox primary password" />
      </div>
    {/if}
    <div class="row end">
      <button class="primary" disabled={!chosen || busy || !(what.bookmarks || what.history || what.passwords)} onclick={run}>
        {busy ? "Importing…" : "Import"}
      </button>
    </div>
  </div>

  <h2>Passwords from Chrome or Edge</h2>
  <div class="group">
    <div class="row">
      <div class="text-col">
        <strong>Import a passwords file</strong>
        <small>Chrome and Edge lock their saved passwords to themselves. In Chrome open Settings › Passwords › Export passwords (in Edge: Settings › Passwords › … › Export), then choose that file here, and delete it afterwards: it isn't encrypted.</small>
      </div>
      <button class="secondary" onclick={csv}>Choose file</button>
    </div>
  </div>
</section>

<style>
  .intro {
    margin: -12px 0 20px;
    max-width: 70ch;
  }
  .choices {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 6px 18px;
  }
  .choice {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .choice.off {
    color: var(--ice-muted);
  }
  .choice input {
    accent-color: var(--accent);
  }
  .end {
    justify-content: flex-end;
  }
  .done {
    padding: 10px 14px;
    border-radius: 10px;
    background: var(--accent-soft);
    color: var(--ice-text);
  }
</style>
