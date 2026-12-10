// Run by Coldfox in a page after the user picks a saved login in Coldfox's
// own bar. Values arrive as JSON literals; the origin is checked again here,
// in the page that will actually receive them.
(() => {
  if (location.origin !== __ORIGIN__) return;
  const visible = (el) => !!(el && (el.offsetWidth || el.offsetHeight || el.getClientRects().length));
  const a = document.activeElement;
  const scope = (a instanceof HTMLInputElement && (a.form || a.closest("form"))) || document;
  const pw =
    (a instanceof HTMLInputElement && a.type === "password" && a) ||
    [...scope.querySelectorAll('input[type="password"]')].find(visible);
  if (!pw) return;
  const inputs = [...scope.querySelectorAll("input")].filter(visible);
  const before = inputs.slice(0, inputs.indexOf(pw)).reverse();
  const user = before.find((i) => ["text", "email", "tel", ""].includes(i.type));
  const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
  const put = (el, v) => {
    set.call(el, v);
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
  };
  if (user && __USER__) put(user, __USER__);
  put(pw, __PASS__);
})();
