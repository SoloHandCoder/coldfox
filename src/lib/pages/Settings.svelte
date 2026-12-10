<script lang="ts">
  import { api, type Settings } from "../api";

  let { settings }: { settings: Settings } = $props();

  let error = $state("");
  let saved = $state(false);
  let customUrl = $state("");
  let homeUrl = $state("");

  const engines: [string, string][] = [
    ["duckduckgo", "DuckDuckGo"],
    ["brave", "Brave Search"],
    ["startpage", "Startpage"],
    ["google", "Google"],
    ["bing", "Bing"],
    ["custom", "Custom"],
  ];

  const engineKey = $derived(typeof settings.search_engine === "string" ? settings.search_engine : "custom");
  const homeKey = $derived(typeof settings.homepage === "string" ? "newtab" : "url");

  $effect(() => {
    if (typeof settings.search_engine === "object") customUrl = settings.search_engine.custom;
    if (typeof settings.homepage === "object") homeUrl = settings.homepage.url;
  });

  async function save(patch: Partial<Settings>) {
    error = "";
    try {
      await api.settingsSet({ ...settings, ...patch });
      saved = true;
      setTimeout(() => (saved = false), 1400);
    } catch (e) {
      error = String(e);
    }
  }

  function setEngine(key: string) {
    if (key === "custom") {
      if (customUrl) save({ search_engine: { custom: customUrl } });
      else error = "Enter a search address with %s where your search words go, then press Enter.";
    } else {
      save({ search_engine: key as Settings["search_engine"] });
    }
  }

  let pendingCustom = $state(false);
</script>

<section class="page settings">
  <header>
    <h1>Settings</h1>
    <span class="status" class:show={saved} aria-live="polite">Saved</span>
  </header>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <h2>Starting up</h2>
  <div class="group">
    <label class="row">
      <span><strong>Reopen your tabs</strong><small>Tabs from normal windows come back when you start Coldfox.</small></span>
      <input type="checkbox" class="switch" checked={settings.restore_session} onchange={(e) => save({ restore_session: e.currentTarget.checked })} />
    </label>
    <div class="row">
      <span><strong>New tabs and windows open</strong></span>
      <select value={homeKey} onchange={(e) => (e.currentTarget.value === "newtab" ? save({ homepage: "newtab" }) : homeUrl && save({ homepage: { url: homeUrl } }))}>
        <option value="newtab">The Coldfox new tab page</option>
        <option value="url">A page you choose</option>
      </select>
    </div>
    <div class="row">
      <span><strong>Your page</strong><small>Used when "A page you choose" is selected.</small></span>
      <input class="text" placeholder="https://example.com" bind:value={homeUrl} onkeydown={(e) => e.key === "Enter" && save({ homepage: { url: homeUrl } })} />
    </div>
  </div>

  <h2>Search</h2>
  <div class="group">
    <div class="row">
      <span><strong>Search engine</strong><small>Used when you type something that isn't a web address.</small></span>
      <select value={pendingCustom ? "custom" : engineKey} onchange={(e) => { pendingCustom = e.currentTarget.value === "custom"; setEngine(e.currentTarget.value); }}>
        {#each engines as [key, name]}<option value={key}>{name}</option>{/each}
      </select>
    </div>
    {#if engineKey === "custom" || pendingCustom}
      <div class="row">
        <span><strong>Custom search address</strong><small>Put %s where your search words go.</small></span>
        <input class="text" placeholder="https://search.example/?q=%s" bind:value={customUrl} onkeydown={(e) => e.key === "Enter" && save({ search_engine: { custom: customUrl } })} />
      </div>
    {/if}
    <label class="row">
      <span><strong>Live search suggestions</strong><small>Sends what you type in the address bar to DuckDuckGo as you type. Off means suggestions come only from your own history and bookmarks.</small></span>
      <input type="checkbox" class="switch" checked={settings.live_search_suggestions} onchange={(e) => save({ live_search_suggestions: e.currentTarget.checked })} />
    </label>
  </div>

  <h2>Appearance</h2>
  <div class="group">
    <div class="row">
      <span><strong>Theme</strong></span>
      <div class="segmented" role="radiogroup" aria-label="Theme">
        {#each [["system", "Match Windows"], ["light", "Light"], ["dark", "Dark"]] as [key, label]}
          <button role="radio" aria-checked={settings.theme === key} class:on={settings.theme === key} onclick={() => save({ theme: key as Settings["theme"] })}>{label}</button>
        {/each}
      </div>
    </div>
    <label class="row">
      <span><strong>Show bookmarks bar</strong></span>
      <input type="checkbox" class="switch" checked={settings.show_bookmarks_bar} onchange={(e) => save({ show_bookmarks_bar: e.currentTarget.checked })} />
    </label>
  </div>

  <h2>Privacy</h2>
  <div class="group">
    <div class="row">
      <span><strong>Tracking protection</strong><small>Strict blocks the most trackers. If a site breaks, try Balanced.</small></span>
      <div class="segmented" role="radiogroup" aria-label="Tracking protection">
        {#each [["basic", "Basic"], ["balanced", "Balanced"], ["strict", "Strict"]] as [key, label]}
          <button role="radio" aria-checked={settings.tracking_prevention === key} class:on={settings.tracking_prevention === key} onclick={() => save({ tracking_prevention: key as Settings["tracking_prevention"] })}>{label}</button>
        {/each}
      </div>
    </div>
    <div class="row">
      <span><strong>Clear browsing data</strong><small>History, cached files and cookies, from the History page.</small></span>
      <button class="secondary" onclick={() => api.openInternal("history")}>Open History</button>
    </div>
    <div class="about-privacy">
      <p>Coldfox sends nothing about you. No telemetry, no analytics, no crash reports.</p>
      <p>Pages are drawn by Microsoft WebView2, the engine built into Windows. Some WebView2 diagnostic data follows your Windows privacy settings, not Coldfox's. SmartScreen is turned off.</p>
      <p>Private windows keep their cookies and site data in a separate folder that is deleted when the window closes.</p>
    </div>
  </div>

  <h2>About</h2>
  <div class="group">
    <div class="row"><span><strong>Coldfox 0.1.0</strong><small>Open source under the MIT license.</small></span></div>
  </div>
</section>

<style>
  .status {
    color: var(--accent);
    font-weight: 600;
    opacity: 0;
    transition: opacity var(--med) var(--ease);
  }
  .status.show {
    opacity: 1;
  }
  .error {
    padding: 10px 14px;
    border-radius: 10px;
    background: var(--snow);
    color: var(--danger);
    box-shadow: inset 0 0 0 1px var(--danger);
  }
  .group {
    border-radius: 14px;
    background: var(--snow);
    box-shadow: 0 0 0 1px var(--edge);
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 24px;
    min-height: 56px;
    padding: 10px 16px;
  }
  .row + .row,
  .group > * + * {
    border-top: 1px solid var(--edge);
  }
  .row > span {
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-width: 62ch;
  }
  strong {
    font-weight: 600;
  }
  small {
    color: var(--ice-muted);
    font-size: 12px;
  }
  select,
  .text {
    height: 32px;
    min-width: 240px;
    padding: 0 10px;
    border: 0;
    border-radius: 8px;
    background: var(--frost);
    box-shadow: inset 0 0 0 1px var(--edge);
    color: var(--ice-text);
  }
  .text:focus,
  select:focus {
    outline: 2px solid var(--accent);
  }
  .switch {
    appearance: none;
    flex: none;
    width: 38px;
    height: 22px;
    border-radius: 11px;
    background: var(--glacier-strong);
    position: relative;
    transition: background var(--fast) var(--ease);
  }
  .switch::after {
    content: "";
    position: absolute;
    top: 3px;
    left: 3px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 3px rgba(14, 42, 71, 0.3);
    transition: transform var(--med) var(--ease);
  }
  .switch:checked {
    background: var(--accent);
  }
  .switch:checked::after {
    transform: translateX(16px);
  }
  .segmented {
    display: flex;
    padding: 3px;
    border-radius: 10px;
    background: var(--frost);
    box-shadow: inset 0 0 0 1px var(--edge);
  }
  .segmented button {
    height: 28px;
    padding: 0 12px;
    border-radius: 7px;
    color: var(--ice-muted);
    transition: background var(--fast) var(--ease), color var(--fast) var(--ease);
  }
  .segmented button.on {
    background: var(--snow);
    color: var(--ice-text);
    box-shadow: 0 1px 3px rgba(14, 42, 71, 0.18);
  }
  .about-privacy {
    padding: 14px 16px;
    color: var(--ice-muted);
  }
  .about-privacy p {
    margin: 0 0 6px;
    max-width: 68ch;
  }
</style>
