import type { TabState, TabsChanged } from "./api";

/** Live copy of this window's tabs, fed by Rust's `tabs:changed` event. */
export const tabsState: TabsChanged = $state({ tabs: [], active: null, private: false });

export function applyTabs(p: TabsChanged) {
  tabsState.tabs = p.tabs;
  tabsState.active = p.active;
  tabsState.private = p.private;
}

export function activeTab(): TabState | undefined {
  return tabsState.tabs.find((t) => t.id === tabsState.active);
}
