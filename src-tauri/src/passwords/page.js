// Coldfox password helper. Runs in web pages of normal windows only.
// It can do exactly three things: offer a login the user just submitted,
// ask which usernames are saved for this site, and ask for one of them after
// the user picks it. Coldfox checks the page's real address itself.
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

  // ---- fill after the user picks a saved login ----
  let host = null;
  let list = null;
  let field = null;
  let saved = null; // [{id, username}] for this page, asked once

  function setValue(el, v) {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
    set.call(el, v);
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
  }
  function close() {
    if (host) host.remove();
    host = list = null;
  }
  function show(items) {
    close();
    if (!field || !items.length) return;
    host = document.createElement("coldfox-logins");
    const root = host.attachShadow({ mode: "closed" });
    const r = field.getBoundingClientRect();
    root.innerHTML = `<style>
      .box{position:fixed;z-index:2147483647;left:${Math.round(r.left)}px;top:${Math.round(r.bottom + 4)}px;
        min-width:${Math.max(220, Math.round(r.width))}px;background:#f4f8fd;color:#0e2a47;border-radius:10px;
        box-shadow:0 10px 30px rgba(14,42,71,.22),0 0 0 1px rgba(59,130,246,.25);padding:4px;
        font:13px "Segoe UI Variable","Segoe UI",sans-serif}
      @media (prefers-color-scheme:dark){.box{background:#13223a;color:#e6f0ff;box-shadow:0 10px 30px rgba(0,0,0,.5),0 0 0 1px rgba(96,165,250,.3)}}
      button{all:unset;display:block;box-sizing:border-box;width:100%;padding:7px 10px;border-radius:7px;cursor:pointer}
      button:hover,button:focus{background:rgba(59,130,246,.16)}
      small{display:block;opacity:.65;font-size:11px}</style><div class="box" role="listbox"></div>`;
    list = root.querySelector(".box");
    for (const it of items) {
      const b = document.createElement("button");
      b.setAttribute("role", "option");
      b.textContent = it.username || "(no username)";
      const s = document.createElement("small");
      s.textContent = "Saved in Coldfox";
      b.append(s);
      b.addEventListener("mousedown", (e) => {
        e.preventDefault();
        post({ coldfox: "fill", id: it.id });
        close();
      });
      list.append(b);
    }
    document.documentElement.append(host);
  }

  wv.addEventListener("message", (e) => {
    const m = e.data;
    if (!m || typeof m !== "object") return;
    if (m.coldfox === "logins") {
      saved = m.items || [];
      if (field && document.activeElement === field) show(saved);
    } else if (m.coldfox === "fill") {
      const pw = field && (field.type === "password" ? field : passwordIn(scopeOf(field)));
      if (!pw) return;
      const user = usernameFor(pw);
      if (user && m.username) setValue(user, m.username);
      setValue(pw, m.password || "");
      lastOffer = `${m.username || ""}\u0000${m.password || ""}`;
    }
  });

  document.addEventListener(
    "focusin",
    (e) => {
      const el = e.target;
      if (!(el instanceof HTMLInputElement)) return;
      const pw = el.type === "password" ? el : isUser(el) ? passwordIn(scopeOf(el)) : null;
      if (!pw) return;
      field = el;
      if (saved) show(saved);
      else post({ coldfox: "logins" });
    },
    true,
  );
  document.addEventListener("focusout", () => setTimeout(() => document.activeElement !== field && close(), 150), true);
  document.addEventListener("keydown", (e) => e.key === "Escape" && close(), true);
  window.addEventListener("scroll", close, true);
})();
