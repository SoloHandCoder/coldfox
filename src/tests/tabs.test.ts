import { describe, expect, test } from "vitest";
import { tabsState, applyTabs, activeTab } from "../lib/tabs.svelte";

const tab = (id: string, url = "https://a/") => ({
  id, window: "w1", url, title: id, favicon: null, loading: false,
  can_go_back: false, can_go_forward: false, internal: null,
});

describe("tab store", () => {
  test("applying a tabs:changed payload sets tabs, active and private", () => {
    applyTabs({ tabs: [tab("a"), tab("b")], active: "b", private: true });
    expect(tabsState.tabs.map((t) => t.id)).toEqual(["a", "b"]);
    expect(tabsState.active).toBe("b");
    expect(tabsState.private).toBe(true);
  });

  test("activeTab returns the matching tab or undefined", () => {
    applyTabs({ tabs: [tab("a")], active: "a", private: false });
    expect(activeTab()?.id).toBe("a");
    applyTabs({ tabs: [tab("a")], active: "zzz", private: false });
    expect(activeTab()).toBeUndefined();
  });
});
