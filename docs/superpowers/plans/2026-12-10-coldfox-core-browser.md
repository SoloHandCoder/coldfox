# Coldfox Plan 1 — Core Browser Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A working, good-looking Coldfox browser on Windows: tabs, address bar,
navigation, multiple normal and private windows, history, bookmarks, settings,
new-tab page, icy-blue theme — published to a public GitHub repo.

**Architecture:** Tauri v2 app. Each window holds one *UI webview* (Svelte app
loaded from the bundle: tab strip, toolbar, internal pages) plus one *child
webview per tab* (WebView2, remote content) positioned under the toolbar. Rust
owns all state (tab registry, SQLite) and emits events to the UI webview;
the UI calls Rust commands. Internal pages (history, bookmarks, settings, new
tab) are routes of the UI app, shown in the content area while the active
tab's child webview is hidden.

**Tech Stack:** Rust (Tauri 2 with `unstable` feature for multi-webview),
`rusqlite` (bundled), `webview2-com` / `windows` crates for WebView2 settings
Tauri doesn't expose, `url`, `serde`, `uuid`; Svelte 5 + TypeScript + Vite,
Vitest; pnpm.

**Spec:** `docs/superpowers/specs/2026-12-10-coldfox-design.md`

## Roadmap (separate plans, written when the previous one ships)

1. **Core browser** — this plan.
2. **Passwords + downloads** — DPAPI-encrypted vault, injected login script
   with two origin-checked commands, Windows Hello gate, downloads list.
3. **Tab dragging** — reorder, move between windows (`Webview::reparent`),
   drag out to new window; normal/private never mix.
4. **Importing** — Chrome/Edge/Firefox bookmarks + history, Firefox passwords
   (NSS), Chrome/Edge password CSV; first-run wizard.
5. **Ship** — NSIS installer, default-browser registration, single instance
   opening URLs as tabs, signed Tauri updater against GitHub Releases
   (`latest.json`), release GitHub Action.

## Global Constraints

- Windows 11 only for v1; WebView2 runtime from the OS, never downloaded.
- Coldfox makes no network request of its own (no telemetry, analytics, crash
  reports, favicon/preview fetches, live search suggestions by default).
- Private windows: nothing persists after the window closes.
- Tracking prevention default **Strict**; WebView2 password autosave and
  general autofill **off**; SmartScreen **off**.
- Default search engine **DuckDuckGo**; choices: DuckDuckGo, Brave Search,
  Startpage, Google, Bing, custom (`%s` placeholder).
- Accent `#3B82F6` (light) / `#60A5FA` (dark); theme default follows Windows.
- UI animations 150–200 ms eased; disabled under `prefers-reduced-motion`.
- Repo: public `coldfox` on the owner's GitHub account.
- App identifier `com.coldfox.browser`; product name `Coldfox`.
- Commit messages carry **no** Claude / AI attribution (no `Co-Authored-By`
  trailer) — owner's instruction.

## Review Focus

1. Typing things that are neither URL nor obvious search (`localhost:3000`,
   `192.168.1.1`, `foo.local`, `about:blank`, `file:///C:/x.html`, a string
   with spaces and a dot) — each should go where a person expects. → Task 2
   tests.
2. Closing the last tab in a window closes the window; closing the last
   normal window quits only if no private windows remain. → Task 4 tests.
3. A private window crashing/killed leaves its data folder; next start must
   delete it. → Task 5 test.
4. Very long titles/URLs and 50+ tabs: tab strip shrinks tabs to a min width
   then scrolls; nothing overflows the toolbar. → Task 6 manual check.
5. History search with quotes/`%`/`_` and non-Latin text returns correct
   matches (LIKE escaping). → Task 3 test.

---

## File Structure

```
coldfox/
  package.json, vite.config.ts, svelte.config.js, tsconfig.json
  src/                                  # UI webview (Svelte)
    main.ts, App.svelte
    lib/api.ts                          # typed wrappers over invoke/listen
    lib/tabs.svelte.ts                  # tab store fed by Rust events
    lib/theme.css                       # design tokens, light/dark
    lib/shortcuts.ts
    components/TitleBar.svelte, TabStrip.svelte, Tab.svelte,
               Toolbar.svelte, Omnibox.svelte, LoadingBar.svelte,
               BookmarksBar.svelte
    pages/NewTab.svelte, History.svelte, Bookmarks.svelte, Settings.svelte
    tests/*.test.ts
  src-tauri/
    Cargo.toml, tauri.conf.json, capabilities/ui.json, icons/
    src/main.rs, lib.rs                 # builder, state, command registration
    src/omnibox.rs                      # input → URL
    src/db/mod.rs, migrations.rs, settings.rs, history.rs, bookmarks.rs,
           session.rs
    src/tabs/registry.rs                # pure tab/window model
    src/tabs/webviews.rs                # child webview create/position/glue
    src/tabs/commands.rs                # #[tauri::command]s for tabs
    src/privacy.rs                      # WebView2 hardening, private dirs
    src/windows.rs                      # create normal/private windows
```

---

### Task 1: Scaffold project and public repo

**Files:** Create everything under `coldfox/` via the Tauri template; move
`docs/` into it.

**Interfaces:** Produces: `pnpm tauri dev` opens a frameless 1280×800 window
titled `Coldfox` showing `App.svelte`.

- [ ] **Step 1:** `pnpm create tauri-app coldfox --template svelte-ts --manager pnpm --yes`, then `pnpm install`.
- [ ] **Step 2:** In `src-tauri/Cargo.toml` set `tauri = { version = "2", features = ["unstable"] }`; add `rusqlite = { version = "*", features = ["bundled"] }`, `url`, `uuid` (v4, serde), `serde`, `serde_json`, `thiserror`, `webview2-com`, `windows` (versions: latest compatible). Dev-dep: `tempfile`.
- [ ] **Step 3:** `tauri.conf.json`: productName `Coldfox`, identifier `com.coldfox.browser`, main window `decorations: false`, 1280×800, minWidth 640, minHeight 400; `app.windows[0].additionalBrowserArgs = "--disable-features=msSmartScreenProtection"`.
- [ ] **Step 4:** Verify: `cargo test --manifest-path src-tauri/Cargo.toml` passes and `pnpm build` succeeds.
- [ ] **Step 5:** Add `.gitignore` (template + `target/`, `node_modules/`, `dist/`), `README.md` (one paragraph from the spec's Intent), MIT `LICENSE`.
- [ ] **Step 6:** `git init -b main`, commit `chore: scaffold Coldfox`, `gh repo create coldfox --public --source . --push --description "Coldfox — a fast, private browser with its own look"`.

### Task 2: Omnibox input resolver

**Files:** Create `src-tauri/src/omnibox.rs`.

**Interfaces:**
- Produces: `pub enum SearchEngine { DuckDuckGo, Brave, Startpage, Google, Bing, Custom(String) }` with `fn search_url(&self, q: &str) -> String` (query percent-encoded) and serde as lowercase strings / `{"custom": "..."}`; `pub fn resolve_input(input: &str, engine: &SearchEngine) -> String`.

- [ ] **Step 1: Write failing tests** in `omnibox.rs` `#[cfg(test)]`:

```rust
let e = SearchEngine::DuckDuckGo;
assert_eq!(resolve_input("example.com", &e), "https://example.com/");
assert_eq!(resolve_input("http://example.com", &e), "http://example.com/");
assert_eq!(resolve_input("localhost:3000", &e), "http://localhost:3000/");
assert_eq!(resolve_input("192.168.1.1", &e), "http://192.168.1.1/");
assert_eq!(resolve_input("foo.local", &e), "http://foo.local/");
assert_eq!(resolve_input("about:blank", &e), "about:blank");
assert_eq!(resolve_input("file:///C:/x.html", &e), "file:///C:/x.html");
assert_eq!(resolve_input("rust lang 1.0", &e), "https://duckduckgo.com/?q=rust%20lang%201.0");
assert_eq!(resolve_input("  hello  ", &e), "https://duckduckgo.com/?q=hello");
assert_eq!(resolve_input("what is a.b", &e), "https://duckduckgo.com/?q=what%20is%20a.b");
assert_eq!(SearchEngine::Custom("https://s.io/?q=%s".into()).search_url("a b"), "https://s.io/?q=a%20b");
```
- [ ] **Step 2:** `cargo test omnibox` → FAIL (not defined).
- [ ] **Step 3:** Implement. Rule: trim; has scheme (`http`, `https`, `file`, `about`) → as-is (normalized by `url::Url`); contains whitespace → search; `localhost`/IPv4/`.local` (optional port) → `http://`; has a dot and a TLD-shaped last label (letters, ≥2) → `https://`; otherwise search. Engine URLs: DDG `https://duckduckgo.com/?q=`, Brave `https://search.brave.com/search?q=`, Startpage `https://www.startpage.com/do/search?q=`, Google `https://www.google.com/search?q=`, Bing `https://www.bing.com/search?q=`.
- [ ] **Step 4:** `cargo test omnibox` → PASS.
- [ ] **Step 5:** Commit `feat: omnibox input resolver`.

### Task 3: Local database (settings, history, bookmarks, session)

**Files:** Create `src-tauri/src/db/{mod,migrations,settings,history,bookmarks,session}.rs`.

**Interfaces:**
- Produces:
  - `pub struct Db(Mutex<Connection>)`; `Db::open(path: &Path) -> Result<Db>`; `Db::open_in_memory() -> Result<Db>`; runs migrations (`user_version`).
  - `#[derive(Serialize, Deserialize, Clone)] pub struct Settings { search_engine: SearchEngine, homepage: Homepage /* NewTab | Url(String) */, theme: Theme /* System|Light|Dark */, tracking_prevention: Tracking /* Basic|Balanced|Strict */, downloads_dir: Option<PathBuf>, restore_session: bool, live_search_suggestions: bool, show_bookmarks_bar: bool, check_for_updates: bool }` with `Default` = DDG, NewTab, System, Strict, None, true, false, false, true. `Db::settings() -> Settings`, `Db::save_settings(&Settings)` (stored as one JSON row).
  - `pub struct HistoryEntry { id: i64, url: String, title: String, visited_at: i64 /* unix ms */, visit_count: i64 }`; `Db::add_visit(url, title, at_ms)` (upsert by url, bump count/time); `Db::update_title(url, title)`; `Db::search_history(query: &str, limit: u32) -> Vec<HistoryEntry>` (url or title, LIKE with `ESCAPE '\'`, newest first; empty query = recent); `Db::delete_history(id)`; `Db::clear_history(since_ms: Option<i64>)`; `Db::top_sites(limit) -> Vec<HistoryEntry>` (by visit_count).
  - `pub struct Bookmark { id: i64, url: String, title: String, folder: Option<String>, created_at: i64, position: i64 }`; `Db::add_bookmark(url, title) -> Bookmark`; `Db::remove_bookmark(id)`; `Db::bookmark_for_url(url) -> Option<Bookmark>`; `Db::list_bookmarks() -> Vec<Bookmark>`; `Db::rename_bookmark(id, title)`.
  - `pub struct SessionWindow { tabs: Vec<String>, active: usize }`; `Db::save_session(&[SessionWindow])`; `Db::load_session() -> Vec<SessionWindow>`.
  - `Db::suggest(query, limit) -> Vec<Suggestion { url, title, kind: "history"|"bookmark" }>` (bookmarks first, then history by visit_count; prefix matches on host rank first).

- [ ] **Step 1: Write failing tests** (in-memory DB), including:
  - `settings_default_roundtrip`: fresh DB returns `Settings::default()`; save with `theme=Dark` → reload equals.
  - `add_visit_upserts`: two visits same url → one entry, `visit_count == 2`, latest `visited_at`.
  - `search_escapes_wildcards`: entries `100%_real` and `100abc`; `search_history("100%_", 10)` returns only the first.
  - `search_non_latin`: title `日本語のページ` found by `日本`.
  - `clear_history_since`: visits at t=1000 and t=5000; `clear_history(Some(3000))` keeps only t=1000.
  - `bookmark_crud`: add → `bookmark_for_url` some → remove → none.
  - `session_roundtrip`: two windows saved → loaded equal.
  - `suggest_ranks_bookmarks_first`.
  - `open_file_persists`: `Db::open(tempdir/x.db)`, add visit, drop, reopen → entry present.
- [ ] **Step 2:** `cargo test db::` → FAIL.
- [ ] **Step 3:** Implement the functions above.
- [ ] **Step 4:** `cargo test db::` → PASS.
- [ ] **Step 5:** Commit `feat: local SQLite storage`.

### Task 4: Tab and window model (pure Rust)

**Files:** Create `src-tauri/src/tabs/registry.rs`.

**Interfaces:**
- Produces: `pub type TabId = String /* uuid v4 */`; `pub type WindowLabel = String`;
  `#[derive(Serialize, Clone)] pub struct TabState { id, window: WindowLabel, url: String, title: String, favicon: Option<String>, loading: bool, can_go_back: bool, can_go_forward: bool, internal: Option<InternalPage> }`, `pub enum InternalPage { NewTab, History, Bookmarks, Settings }` (serde lowercase);
  `pub struct Registry`: `add_window(label, private: bool)`, `is_private(label) -> bool`, `create_tab(window, url_or_internal, after: Option<TabId>, activate: bool) -> TabId`, `close_tab(id) -> CloseOutcome { NextActive(Option<TabId>), WindowEmpty }`, `activate(id)`, `active(window) -> Option<TabId>`, `tabs(window) -> Vec<TabState>` (ordered), `update(id, f: impl FnOnce(&mut TabState))`, `move_tab(id, index)`, `remove_window(label) -> Vec<TabId>`, `normal_window_count()`, `private_window_count()`, `pop_closed() -> Option<(WindowLabel, String)>` (recently-closed stack, normal windows only, max 25).

- [ ] **Step 1: Write failing tests**: tab order on create-after; closing active tab activates the tab to its right, else left; closing last tab → `WindowEmpty`; `pop_closed` restores most recent url; private-window tabs never pushed to closed stack; `move_tab` reorders; `remove_window` returns its tab ids and counts update.
- [ ] **Step 2:** `cargo test tabs::registry` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat: tab registry`.

### Task 5: Privacy hardening and private-window data folders

**Files:** Create `src-tauri/src/privacy.rs`.

**Interfaces:**
- Produces: `pub fn private_data_dir(root: &Path, window: &str) -> PathBuf` (`<app_local_data>/private/<window>`); `pub fn cleanup_private_dirs(root: &Path) -> io::Result<usize>` (deletes every subfolder of `<root>/private`, returns count); `pub fn harden(webview: &tauri::Webview, tracking: Tracking)` — via `webview.with_webview` → `ICoreWebView2Settings4::SetIsPasswordAutosaveEnabled(false)`, `SetIsGeneralAutofillEnabled(false)`, `ICoreWebView2Profile3::SetPreferredTrackingPreventionLevel(...)` mapped Basic/Balanced/Strict.

- [ ] **Step 1: Failing test** `cleanup_removes_leftovers`: tempdir with `private/a/x`, `private/b/` → returns 2, `private/` empty; missing `private/` → Ok(0).
- [ ] **Step 2:** FAIL → **Step 3:** implement → **Step 4:** PASS.
- [ ] **Step 5:** Call `cleanup_private_dirs` in `lib.rs` setup before any window opens.
- [ ] **Step 6:** Commit `feat: privacy hardening + private dir cleanup`.

### Task 6: Child webviews, commands and UI shell

**Files:** Create `src-tauri/src/tabs/{webviews,commands}.rs`, `src-tauri/src/windows.rs`, `src-tauri/capabilities/ui.json`; `src/lib/{api.ts,tabs.svelte.ts,theme.css}`, `src/components/*`, `src/App.svelte`, `src/tests/tabs.test.ts`.

**Interfaces:**
- Consumes: `Registry`, `Db`, `resolve_input`, `harden`, `private_data_dir`.
- Produces Rust commands (registered in `lib.rs`, allowed only for the UI webview via `capabilities/ui.json`, never for remote URLs):
  `tab_create(window: String, input: Option<String>) -> TabId` (None = new tab page), `tab_close(id)`, `tab_activate(id)`, `tab_navigate(id, input: String)`, `tab_back(id)`, `tab_forward(id)`, `tab_reload(id)`, `tab_stop(id)`, `tab_reopen_closed(window)`, `tabs_list(window) -> Vec<TabState>`, `set_content_bounds(window, x: f64, y: f64, w: f64, h: f64)` (logical px), `window_new(private: bool)`, `window_close(window)`.
- Event to the window's UI webview: `"tabs:changed"` payload `{ tabs: Vec<TabState>, active: Option<TabId> }`, emitted after every registry change.
- Child webview label = `tab-<TabId>`; created with `WebviewBuilder::new(...)`, `.data_directory(private_data_dir(..))` + `.incognito(true)` for private windows; `on_page_load` → loading/url/can_go_back/forward (from `ICoreWebView2::CanGoBack/CanGoForward`); `on_document_title_changed` → title; favicon via `ICoreWebView2_15::FaviconUriChanged` URI (stored, not fetched by Coldfox). Back/forward/reload/stop via `ICoreWebView2` `GoBack/GoForward/Reload/Stop`. Only the active tab's webview is shown; others `hide()`. Internal-page tabs have no child webview.
- Window lifecycle: `WindowEmpty` → close window; on window destroy remove from registry, delete its private dir; app exits when no windows remain.
- UI: `tabs.svelte.ts` exports `tabsState` (`$state` of the event payload) and `initTabs(window)`; `Toolbar` reports content-area bounds via `ResizeObserver` → `set_content_bounds`.
- Look: custom `TitleBar` (drag region `data-tauri-drag-region`, min/max/close), `TabStrip` (tabs shrink to min 72px then horizontal scroll, animated open/close 180ms), `Omnibox` (shows URL; on focus selects all; Enter → `tab_navigate`), `LoadingBar` (2px accent bar). Private windows use a deeper navy chrome with a "Private" badge. Tokens in `theme.css` per Global Constraints.

- [ ] **Step 1: Failing Vitest** `tabs.test.ts`: applying a `tabs:changed` payload sets `tabsState.tabs` and `tabsState.active`; `activeTab()` returns the matching tab or undefined.
- [ ] **Step 2:** `pnpm vitest run` → FAIL. **Step 3:** implement store. **Step 4:** PASS.
- [ ] **Step 5:** Implement Rust webview glue, commands, windows, UI components.
- [ ] **Step 6: Manual check** (`pnpm tauri dev`): open `example.com`, `wikipedia.org`; switch tabs with no flicker; back/forward/reload work; resize window → page fills content area; 50 tabs → strip scrolls, toolbar intact; long title truncates with ellipsis; a private window opened from the toolbar menu shows the Private badge; close private window → its folder under `%LOCALAPPDATA%\com.coldfox.browser\private\` is gone; visit `https://www.whatismybrowser.com/detect/are-third-party-cookies-enabled` in a normal tab → blocked (Strict).
- [ ] **Step 7:** `cargo test` and `pnpm vitest run` pass; commit `feat: tabs, windows and browser chrome`.

### Task 7: Shortcuts and session restore

**Files:** Create `src/lib/shortcuts.ts`, `src/tests/shortcuts.test.ts`; modify `windows.rs`, `lib.rs`.

**Interfaces:**
- Produces: `matchShortcut(e: Pick<KeyboardEvent,'key'|'ctrlKey'|'shiftKey'|'altKey'>) -> Action | null` with `Action` ∈ `newTab, closeTab, focusOmnibox, nextTab, prevTab, reopenTab, newWindow, newPrivateWindow, reload, back, forward, history, bookmarkPage`.
- Child webviews swallow keys, so the same shortcuts are caught in tab webviews by an initialization script that `postMessage`s nothing remote-callable — instead use WebView2 `AcceleratorKeyPressed` (via `with_webview`) to forward to the UI as event `"shortcut"` `{ action }`.

- [ ] **Step 1: Failing tests:** Ctrl+T→newTab, Ctrl+W→closeTab, Ctrl+L→focusOmnibox, Ctrl+Tab→nextTab, Ctrl+Shift+Tab→prevTab, Ctrl+Shift+T→reopenTab, Ctrl+N→newWindow, Ctrl+Shift+N→newPrivateWindow, F5→reload, Alt+ArrowLeft→back, Alt+ArrowRight→forward, Ctrl+H→history, Ctrl+D→bookmarkPage, plain `t`→null.
- [ ] **Step 2–4:** FAIL → implement → PASS.
- [ ] **Step 5:** Session: on every `tabs:changed` from a normal window (debounced 1 s) and on exit, `Db::save_session`; at startup, if `settings.restore_session` and session non-empty, recreate windows/tabs (only active tab loads; others load when first activated); else one window with homepage.
- [ ] **Step 6: Manual check:** every shortcut works with focus in the page and in the UI; quit with 3 tabs → relaunch restores them; private tabs never restored.
- [ ] **Step 7:** Commit `feat: shortcuts and session restore`.

### Task 8: History recording, history page, omnibox suggestions

**Files:** Create `src/pages/History.svelte`; modify `tabs/webviews.rs`, `tabs/commands.rs`, `Omnibox.svelte`.

**Interfaces:**
- Consumes: `Db::add_visit/update_title/search_history/delete_history/clear_history/suggest`.
- Produces commands: `history_search(query, limit) -> Vec<HistoryEntry>`, `history_delete(id)`, `history_clear(range: "hour"|"day"|"week"|"all")`, `omnibox_suggest(query) -> Vec<Suggestion>`.
- Recording: in `on_page_load` Finished for **normal** windows only, http/https URLs only.

- [ ] **Step 1: Failing Rust test** `records_only_normal_http`: helper `should_record(private: bool, url: &str) -> bool` — `(false,"https://a.com")` true; `(true, ...)` false; `about:blank`, `file:///x` false.
- [ ] **Step 2–4:** FAIL → implement → PASS.
- [ ] **Step 5:** History page: search box, entries grouped by day, delete per row, "Clear browsing data" with the four ranges. Omnibox dropdown: up to 8 suggestions from `omnibox_suggest`, arrow keys + Enter, first row is "Search DuckDuckGo for …" (current engine name). Live search suggestions only when `live_search_suggestions` is on: Rust calls `https://duckduckgo.com/ac/?q=` (DDG endpoint regardless of engine; other engines' endpoints are a later addition) and appends up to 4 results after local ones.
- [ ] **Step 6: Manual check:** visit 3 sites → appear in history; private window visits don't; typing `wik` suggests wikipedia.
- [ ] **Step 7:** Commit `feat: history and omnibox suggestions`.

### Task 9: Bookmarks

**Files:** Create `src/pages/Bookmarks.svelte`, `src/components/BookmarksBar.svelte`; modify `Toolbar.svelte`, commands.

**Interfaces:** Commands `bookmark_toggle(url, title) -> Option<Bookmark>` (returns the bookmark if now saved), `bookmark_for_url(url)`, `bookmarks_list()`, `bookmark_remove(id)`, `bookmark_rename(id, title)`.

- [ ] **Step 1: Failing Rust test** `toggle_twice_removes` on a command-level helper `toggle_bookmark(db, url, title)`.
- [ ] **Step 2–4:** FAIL → implement → PASS.
- [ ] **Step 5:** Star in omnibox fills accent blue when bookmarked (Ctrl+D toggles); Bookmarks page lists, renames, deletes; bar shown when `show_bookmarks_bar`.
- [ ] **Step 6:** Commit `feat: bookmarks`.

### Task 10: Settings page and new-tab page

**Files:** Create `src/pages/Settings.svelte`, `src/pages/NewTab.svelte`; commands `settings_get() -> Settings`, `settings_set(settings: Settings)` (emits `"settings:changed"` to all UI webviews; re-applies tracking level to every live webview).

- [ ] **Step 1: Failing Rust test** `settings_set_persists_and_validates`: custom engine without `%s` → `Err`, valid one → saved.
- [ ] **Step 2–4:** FAIL → implement → PASS.
- [ ] **Step 5:** Settings sections: General (homepage, restore tabs, downloads folder picker), Search (engine, custom URL, live suggestions toggle with note "sends what you type to the search engine"), Appearance (theme, bookmarks bar), Privacy (tracking level, clear browsing data, plain-language list: "Coldfox sends nothing about you. Pages are drawn by Microsoft WebView2; some WebView2 diagnostic data follows your Windows privacy settings. SmartScreen is off."), About (version). New tab: centred Coldfox wordmark + search box + up to 8 top sites from `Db::top_sites` with stored favicons or letter tiles.
- [ ] **Step 6: Manual check:** change engine → omnibox search uses it; switch theme → all windows update instantly; tracking Basic → the cookie test page changes.
- [ ] **Step 7:** `cargo test`, `pnpm vitest run`, `pnpm tauri build` all succeed; commit `feat: settings and new tab page`; `git push`.
