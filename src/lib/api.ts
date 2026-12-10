import { invoke } from "@tauri-apps/api/core";

export type InternalPage = "newtab" | "history" | "bookmarks" | "settings";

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
}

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
};
