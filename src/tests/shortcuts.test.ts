import { expect, test } from "vitest";
import { matchShortcut } from "../lib/shortcuts";

const k = (key: string, mods: Partial<{ ctrlKey: boolean; shiftKey: boolean; altKey: boolean }> = {}) =>
  ({ key, ctrlKey: false, shiftKey: false, altKey: false, ...mods });

test("maps browser shortcuts", () => {
  expect(matchShortcut(k("t", { ctrlKey: true }))).toBe("newTab");
  expect(matchShortcut(k("w", { ctrlKey: true }))).toBe("closeTab");
  expect(matchShortcut(k("l", { ctrlKey: true }))).toBe("focusOmnibox");
  expect(matchShortcut(k("Tab", { ctrlKey: true }))).toBe("nextTab");
  expect(matchShortcut(k("Tab", { ctrlKey: true, shiftKey: true }))).toBe("prevTab");
  expect(matchShortcut(k("T", { ctrlKey: true, shiftKey: true }))).toBe("reopenTab");
  expect(matchShortcut(k("n", { ctrlKey: true }))).toBe("newWindow");
  expect(matchShortcut(k("N", { ctrlKey: true, shiftKey: true }))).toBe("newPrivateWindow");
  expect(matchShortcut(k("F5"))).toBe("reload");
  expect(matchShortcut(k("r", { ctrlKey: true }))).toBe("reload");
  expect(matchShortcut(k("ArrowLeft", { altKey: true }))).toBe("back");
  expect(matchShortcut(k("ArrowRight", { altKey: true }))).toBe("forward");
  expect(matchShortcut(k("h", { ctrlKey: true }))).toBe("history");
  expect(matchShortcut(k("d", { ctrlKey: true }))).toBe("bookmarkPage");
});

test("plain keys are not shortcuts", () => {
  expect(matchShortcut(k("t"))).toBeNull();
  expect(matchShortcut(k("ArrowLeft"))).toBeNull();
  expect(matchShortcut(k("c", { ctrlKey: true }))).toBeNull();
});
