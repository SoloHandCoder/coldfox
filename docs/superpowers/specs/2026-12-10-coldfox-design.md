# Coldfox — Design

Date: 2026-12-10
Status: approved by owner 2026-12-10

## Intent

Coldfox is the owner's own desktop web browser. The main reason it exists is
**its own look and feel**: a smooth, polished interface with a "nice and blue"
default theme that the owner controls end to end. It is also built for
**privacy and performance**: Coldfox itself never collects or sends anything
about the user. Private windows leave nothing behind. Normal windows keep
browsing history, saved passwords and settings, like any everyday browser.

## Goals (v1)

- A working daily-driver browser on **Windows**.
- Tabs, address bar (URL or search), back / forward / reload / stop, and
  keyboard shortcuts people expect (Ctrl+T, Ctrl+W, Ctrl+L, Ctrl+Tab,
  Ctrl+Shift+T, Ctrl+Shift+N, F5, Alt+Left/Right, Ctrl+H, Ctrl+D).
- **Private windows**: nothing written to disk (no history, cookies, cache,
  passwords, session).
- **History**: recorded for normal windows, searchable history page, delete
  single entries / clear by time range.
- **Bookmarks**: add/remove from the address bar star, bookmarks page, optional
  bookmarks bar.
- **Passwords**: offer to save on login, autofill on return, a password manager
  page to view / copy / edit / delete. Stored encrypted on the user's PC only.
- **Downloads**: downloads go to the user's Downloads folder (configurable),
  with a downloads list showing progress.
- **Settings page**: search engine, home/new-tab page, theme (light / dark /
  follow Windows), tracking protection level, downloads folder, clear browsing
  data, restore tabs on startup on/off.
- **Smooth UI**: animated tab open/close/reorder, no visible flicker when
  switching tabs, UI that stays responsive while pages load.
- Default theme: cold, icy blue (see Look and feel).

## Non-goals (v1)

- Browser extensions (neither Firefox nor Chrome format).
- Sync between devices, accounts, cloud anything.
- macOS / Linux builds (Tauri makes these possible later; not tested now).
- Our own rendering engine (see "Rendering engine" below).

## Anti-goals (a failure even if it works)

- Coldfox sends any data anywhere on its own: no telemetry, no analytics, no
  crash reporting. The only exception is the update check, which can be
  turned off and sends nothing about the user.
- Anything a private window does survives after the window closes.
- The interface feels janky: flicker, stutter, layout jumps, laggy typing in
  the address bar.
- Saved passwords stored readable on disk, or handed to a site whose origin
  doesn't match.

## Constraints

- Owner's machine: Windows 11, Rust 1.99, Node 24, pnpm, Visual Studio Build
  Tools 2026, GitHub CLI logged in.
- Pages are rendered by **Microsoft WebView2** (Chromium-based, ships with
  Windows 11). Some WebView2 diagnostic reporting is governed by Windows'
  own privacy settings, not by Coldfox — accepted by the owner. Coldfox must
  turn off every WebView2 feature that contacts Microsoft that WebView2 lets
  an app turn off (e.g. SmartScreen), and say so in Settings → Privacy.
- Code lives in a **public GitHub repository named `coldfox`** under the
  owner's account (public so the auto-updater can download releases without
  embedding credentials). Releases and `latest.json` are published there.

## Approaches considered

1. **Rust + Tauri with a fully custom interface — chosen.** Full control over
   look and feel; WebView2 renders pages. We build history, bookmarks,
   passwords and settings ourselves. Picked because own look and feel is the
   top priority and the owner wanted Rust/Tauri.
2. **Firefox underneath, restyled and hardened (LibreWolf-style).** All
   features and Firefox extensions day one, stronger engine-level privacy, but
   the interface can only go as far as Firefox's styling allows, and a branded
   build needs a ~40 GB, multi-hour source compile. Rejected: limits the look
   and feel.
3. (Dropped early) Tauri with our own Firefox-extension support: months to
   years of work for an API layer; not worth it.

## Decided how

- **Tauri v2**, Rust backend, using Tauri's multi-webview support so one
  window holds the Coldfox interface plus one child webview per tab.
- The interface (tab strip, toolbar, menus, internal pages) is a web UI that
  Coldfox ships itself; it is the only content allowed to call Coldfox's full
  set of backend commands.
- **Private windows** are separate windows whose tab webviews run in WebView2
  InPrivate mode; Coldfox records nothing for them.
- **Tracking protection** uses WebView2's built-in tracking prevention, default
  level **Strict**, changeable in Settings.
- **Default search engine: DuckDuckGo**, changeable (Brave Search, Startpage,
  Google, Bing, custom URL).
- **Storage**: one local SQLite database in the user's app-data folder for
  history, bookmarks, settings, session and saved passwords.
- **Passwords**: encrypted with a key protected by Windows (DPAPI / Credential
  Manager), so only the logged-in Windows user can decrypt them. A small
  script injected into web pages detects login form submits and fills saved
  logins. Web pages get access to exactly two narrow backend calls (offer a
  login to save, ask for logins for this page). The backend checks the *real*
  URL of the calling tab itself — never trusts what the page script claims —
  before saving or returning anything. WebView2's own password autosave is
  turned off. Disabled entirely in private windows.

## Calls made after review (builder's calls, owner may override)

- **Private windows are strict.** Each private window gets its own throwaway
  WebView2 data folder (and so its own browser process), deleted when that
  window closes; leftovers from a crash are deleted on next startup. Private
  windows don't share cookies with each other. Files downloaded in a private
  window are kept (the user asked for them) but no download-list entry
  survives. A check that the folder is gone after close is part of testing.
- **Installable and can be the default browser.** v1 ships a Windows
  installer (Tauri's NSIS bundle), registers Coldfox as a browser for
  http/https/.html, and runs as a single instance: links clicked in other apps
  open as new tabs in the running Coldfox. The installer relies on the WebView2
  runtime already built into Windows 11 and does not download it.
- **Password protection.** Viewing or copying a saved password in the manager
  asks for Windows Hello / the Windows password first (like Edge and Chrome).
  Autofill only happens after the user clicks into the login field and picks
  the saved login — never silently on page load.
- **No network features of Coldfox's own.** Address-bar suggestions come from
  local history and bookmarks only; live search suggestions are an opt-in
  setting, off by default. Favicons are taken from pages the user actually
  visited; Coldfox never fetches icons or previews by itself.
- **Multiple normal windows** (Ctrl+N) are in v1.

## Owner additions (2026-12-10)

- **Dragging tabs** (owner: "it's nice"): reorder within the tab strip, drag a
  tab into another Coldfox window, or drag it out to open a new window. The
  live page moves with it (no reload). Normal and private tabs can't be mixed.
- **Importing** from Chrome, Edge and Firefox: bookmarks and history read
  directly from each browser's profile; Firefox passwords decrypted from its
  profile (asks for the Firefox primary password if one is set); Chrome/Edge
  passwords imported from the CSV file those browsers export, because current
  Chrome locks its saved passwords to Chrome itself. Offered on first run and
  in Settings.
- **Auto-updater** using Tauri's updater with signed releases published on
  GitHub. Checking for updates is the one time Coldfox goes online on its own;
  it is shown plainly in Settings → Privacy, can be turned off, and sends
  nothing but the request for the latest version.
- **Rendering engine stays WebView2.** The owner asked for our own rendering
  engine if it could be more optimized. It can't realistically: Chromium's
  engine is the product of thousands of engineers over decades. The closest
  option, Servo (a Rust engine), is slower and breaks many sites today. Revisit
  Servo as an optional experimental engine once it matures.

## Look and feel

- Name and wordmark: **Coldfox**, with a simple fox-head icon in blue.
- Default palette: icy blues. Accent around `#3B82F6` (light) / `#60A5FA`
  (dark), cool blue-grey surfaces, soft frosted panels.
- Light and dark variants; default follows Windows.
- Compact single toolbar: tabs on top, address bar below with back / forward /
  reload on the left and bookmark star + menu on the right.
- Custom window frame (no default Windows title bar), with Coldfox's own
  minimize / maximize / close buttons and drag area.
- New tab page: clean, search box centred, shortcuts to top sites (from local
  history only).
- Motion: short eased animations (~150–200 ms) for tabs, menus, page loading
  bar. Respect Windows "reduce animations".

## Left to the builder

- Frontend framework and tooling (Svelte, Solid, React or plain TS with Vite).
- Exact Rust crates (SQLite binding, DPAPI binding, etc.).
- Repository layout, test approach, internal page URL scheme.
- Exact icon artwork and final colour values within the palette above.
- How tab sleeping / memory saving works, if at all, in v1.
