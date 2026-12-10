import { invoke } from "@tauri-apps/api/core";

export type InternalPage = "newtab" | "history" | "bookmarks" | "settings" | "passwords" | "downloads" | "import";

export interface TabState {
  id: string;
  window: string;
  url: string;
  title: string;
  favicon: string | null;
  loading: boolean;
  can_go_back: boolean;
  can_go_forward: boolean;
  internal: InternalPage | null;
}

export interface TabsChanged {
  tabs: TabState[];
  active: string | null;
  private: boolean;
}

export interface HistoryEntry { id: number; url: string; title: string; visited_at: number; visit_count: number; }
export interface Bookmark { id: number; url: string; title: string; folder: string | null; created_at: number; position: number; }
export interface Suggestion { url: string; title: string; kind: "bookmark" | "history"; }
export interface OmniboxSuggestions { engine_name: string; local: Suggestion[]; remote: string[]; }

export type SearchEngine = "duckduckgo" | "brave" | "startpage" | "google" | "bing" | { custom: string };
export type Homepage = "newtab" | { url: string };
export interface Settings {
  search_engine: SearchEngine;
  homepage: Homepage;
  theme: "system" | "light" | "dark";
  tracking_prevention: "basic" | "balanced" | "strict";
  downloads_dir: string | null;
  restore_session: boolean;
  live_search_suggestions: boolean;
  show_bookmarks_bar: boolean;
  check_for_updates: boolean;
  offer_passwords: boolean;
  import_offered: boolean;
}

export interface Login { id: number; origin: string; username: string; used_at: number; }
export interface PasswordOffer { id: string; origin: string; username: string; update: boolean; }
export interface FillOffer { tab: string; origin: string; logins: { id: number; username: string }[]; }
export type DownloadState = "in_progress" | "completed" | "interrupted" | "cancelled";
export interface DownloadItem {
  id: string; url: string; file_name: string; path: string; received: number; total: number | null;
  state: DownloadState; started_at: number; window: string | null;
}
export interface ImportSource { id: "chrome" | "edge" | "firefox"; name: string; found: boolean; passwords_in_profile: boolean; }
export interface ImportResult { bookmarks: number; history: number; passwords: number; needs_primary_password: boolean; }
export interface UpdateInfo { version: string; notes: string | null; }

export const api = {
  tabCreate: (input?: string) => invoke<string>("tab_create", { input: input ?? null }),
  tabClose: (id: string) => invoke("tab_close", { id }),
  tabActivate: (id: string) => invoke("tab_activate", { id }),
  tabMove: (id: string, index: number) => invoke("tab_move", { id, index }),
  tabNavigate: (id: string, input: string) => invoke("tab_navigate", { id, input }),
  tabBack: (id: string) => invoke("tab_back", { id }),
  tabForward: (id: string) => invoke("tab_forward", { id }),
  tabReload: (id: string) => invoke("tab_reload", { id }),
  tabStop: (id: string) => invoke("tab_stop", { id }),
  tabReopenClosed: () => invoke("tab_reopen_closed"),
  tabsList: () => invoke<TabsChanged>("tabs_list"),
  setContentBounds: (x: number, y: number, w: number, h: number) => invoke("set_content_bounds", { x, y, w, h }),
  setOverlay: (on: boolean) => invoke("set_overlay", { on }),
  windowNew: (isPrivate: boolean) => invoke("window_new", { private: isPrivate }),
  openInternal: (page: InternalPage) => invoke("open_internal", { page }),
  historySearch: (query: string, limit = 500) => invoke<HistoryEntry[]>("history_search", { query, limit }),
  historyDelete: (id: number) => invoke("history_delete", { id }),
  clearBrowsingData: (range: "hour" | "day" | "week" | "all", cookies: boolean, cache: boolean) =>
    invoke("history_clear", { range, cookies, cache }),
  topSites: (limit = 8) => invoke<HistoryEntry[]>("top_sites", { limit }),
  omniboxSuggest: (query: string) => invoke<OmniboxSuggestions>("omnibox_suggest", { query }),
  bookmarkToggle: (url: string, title: string) => invoke<Bookmark | null>("bookmark_toggle", { url, title }),
  bookmarkForUrl: (url: string) => invoke<Bookmark | null>("bookmark_for_url", { url }),
  bookmarksList: () => invoke<Bookmark[]>("bookmarks_list"),
  bookmarkRemove: (id: number) => invoke("bookmark_remove", { id }),
  bookmarkRename: (id: number, title: string) => invoke("bookmark_rename", { id, title }),
  settingsGet: () => invoke<Settings>("settings_get"),
  settingsSet: (settings: Settings) => invoke("settings_set", { settings }),
  tabAdopt: (id: string, index: number) => invoke("tab_adopt", { id, index }),
  tabDetach: (id: string, x: number, y: number) => invoke("tab_detach", { id, x, y }),
  passwordOfferAnswer: (id: string, save: boolean) => invoke("password_offer_answer", { id, save }),
  passwordFill: (tab: string, id: number) => invoke("password_fill", { tab, id }),
  passwordsList: () => invoke<Login[]>("passwords_list"),
  passwordReveal: (id: number) => invoke<string>("password_reveal", { id }),
  passwordUpdate: (id: number, username: string, password: string | null) => invoke("password_update", { id, username, password }),
  passwordDelete: (id: number) => invoke("password_delete", { id }),
  downloadsList: () => invoke<DownloadItem[]>("downloads_list"),
  downloadCancel: (id: string) => invoke("download_cancel", { id }),
  downloadOpen: (id: string) => invoke("download_open", { id }),
  downloadShow: (id: string) => invoke("download_show", { id }),
  downloadsClear: () => invoke("downloads_clear"),
  pickFolder: () => invoke<string | null>("pick_folder"),
  importSources: () => invoke<ImportSource[]>("import_sources"),
  importBrowser: (id: string, bookmarks: boolean, history: boolean, passwords: boolean, primaryPassword: string | null) =>
    invoke<ImportResult>("import_browser", { id, bookmarks, history, passwords, primaryPassword }),
  importPasswordCsv: () => invoke<number | null>("import_password_csv"),
  defaultBrowserStatus: () => invoke<boolean>("default_browser_status"),
  defaultBrowserOpen: () => invoke("default_browser_open"),
  updateCheck: () => invoke<UpdateInfo | null>("update_check"),
  updateInstall: () => invoke("update_install"),
};
