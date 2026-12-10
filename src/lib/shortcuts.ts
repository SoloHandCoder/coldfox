export type Action =
  | "newTab" | "closeTab" | "focusOmnibox" | "nextTab" | "prevTab" | "reopenTab"
  | "newWindow" | "newPrivateWindow" | "reload" | "back" | "forward" | "history" | "bookmarkPage";

type Keys = { key: string; ctrlKey: boolean; shiftKey: boolean; altKey: boolean };

/** Same table as src-tauri/src/shortcuts.rs, for when Coldfox's own UI has focus. */
export function matchShortcut(e: Keys): Action | null {
  const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
  const { ctrlKey: c, shiftKey: s, altKey: a } = e;
  if (c && !a) {
    if (!s) {
      const map: Record<string, Action> = {
        t: "newTab", w: "closeTab", l: "focusOmnibox", Tab: "nextTab", n: "newWindow",
        r: "reload", h: "history", d: "bookmarkPage",
      };
      return map[k] ?? null;
    }
    const map: Record<string, Action> = { Tab: "prevTab", t: "reopenTab", n: "newPrivateWindow" };
    return map[k] ?? null;
  }
  if (!c && !s && !a && k === "F5") return "reload";
  if (a && !c && !s && k === "ArrowLeft") return "back";
  if (a && !c && !s && k === "ArrowRight") return "forward";
  return null;
}
