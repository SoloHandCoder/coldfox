// Coldfox password helper. Runs in web pages of normal windows only.
// It can do exactly two things: offer a login the user just submitted, and
// say that a login field got focus. It never receives saved logins.
(() => {
  "use strict";
  if (window.top !== window) return;
  const wv = window.chrome && window.chrome.webview;
  if (!wv) return;
  const post = (m) => wv.postMessage(Object.assign({ coldfox: "" }, m));

  const visible = (el) => !!(el && (el.offsetWidth || el.offsetHeight || el.getClientRects().length));
  const isUser = (el) =>
    el instanceof HTMLInputElement &&
    ["text", "email", "tel", ""].includes(el.type) &&
    /user|login|mail|account|name|id/i.test(`${el.name} ${el.id} ${el.autocomplete} ${el.placeholder}`);

  function scopeOf(el) {
    return (el && (el.form || el.closest("form"))) || document;
  }
  function passwordIn(scope) {
    return [...scope.querySelectorAll('input[type="password"]')].find(visible) || null;
  }
  function usernameFor(pw) {
    const scope = scopeOf(pw);
    const inputs = [...scope.querySelectorAll("input")].filter(visible);
    const before = inputs.slice(0, inputs.indexOf(pw)).reverse();
    return before.find(isUser) || before.find((i) => ["text", "email", "tel"].includes(i.type)) || null;
  }

  // ---- offer to save ----
  let lastOffer = "";
  function offer(scope) {
    const pw = passwordIn(scope);
    if (!pw || !pw.value) return;
    const user = usernameFor(pw);
    const key = `${user ? user.value : ""}\u0000${pw.value}`;
    if (key === lastOffer) return;
    lastOffer = key;
    post({ coldfox: "offer", username: user ? user.value : "", password: pw.value });
  }
  document.addEventListener("submit", (e) => offer(e.target), true);
  document.addEventListener(
    "click",
    (e) => {
      const b = e.target instanceof Element && e.target.closest('button, input[type="submit"], [role="button"]');
      if (!b) return;
      const scope = scopeOf(b);
      if (passwordIn(scope)) setTimeout(() => offer(scope), 0);
    },
    true,
  );
  document.addEventListener(
    "keydown",
    (e) => {
      if (e.key === "Enter" && e.target instanceof HTMLInputElement && passwordIn(scopeOf(e.target))) {
        offer(scopeOf(e.target));
      }
    },
    true,
  );

  // ---- say when a login field gets focus ----
  // Coldfox then offers its saved logins in its own bar, outside the page;
  // the page never receives them.
  let told = false;
  document.addEventListener(
    "focusin",
    (e) => {
      const el = e.target;
      if (told || !(el instanceof HTMLInputElement)) return;
      if (el.type === "password" || (isUser(el) && passwordIn(scopeOf(el)))) {
        told = true;
        post({ coldfox: "focus" });
      }
    },
    true,
  );
})();
