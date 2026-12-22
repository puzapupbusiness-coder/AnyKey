"use strict";
const { invoke } = window.__TAURI__.core;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const $ = (id) => document.getElementById(id);

const isMac = navigator.userAgent.includes("Mac");
document.documentElement.dataset.os = isMac ? "mac" : "other";

const KINDS = ["left", "right", "key"];
const KEYS_OK = /^(Key[A-Z]|Digit\d|F([1-9]|1[0-2])|Numpad(\d|Add|Subtract|Multiply|Divide|Decimal|Enter)|Arrow(Up|Down|Left|Right)|Minus|Equal|Bracket(Left|Right)|Semicolon|Quote|Backquote|Backslash|IntlBackslash|Comma|Period|Slash|Escape|Backspace|Tab|Enter|Space|Home|End|PageUp|PageDown|Delete)$/;
const NAMES = { Space: "Space", Escape: "Esc", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→", Backspace: "⌫" };

let settings, kind = "left", statuses = [], permitted = true, notice = null, listening = null, picking = 0;
const t = () => LANGUAGES[settings.lang];
const fill = (text, value) => text.replace("{0}", value);
const cfg = () => settings[kind];

let saveTimer;
function save() {
  clearTimeout(saveTimer);
  return invoke("save_settings", { settings });
}
function saveSoon() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(save, 150);
}

// ---- Speed -----------------------------------------------------------

const totalMs = (c) => Math.max(1, ((c.hours * 60 + c.minutes) * 60 + c.seconds) * 1000 + c.millis);
// Logarithmic slider: every 10 s on the left, every 1 ms on the right.
const MAX_MS = 10000;
const toSlider = (ms) => 1000 * (1 - Math.log(Math.min(ms, MAX_MS)) / Math.log(MAX_MS));
const fromSlider = (v) => Math.pow(MAX_MS, 1 - v / 1000);
const tidy = (ms) => (ms < 20 ? Math.round(ms) : ms < 200 ? Math.round(ms / 5) * 5 : ms < 2000 ? Math.round(ms / 50) * 50 : Math.round(ms / 500) * 500);

function setTotal(ms) {
  Object.assign(cfg(), { hours: 0, minutes: 0, seconds: Math.floor(ms / 1000), millis: ms % 1000 });
}

function renderRate() {
  const ms = totalMs(cfg()), tx = t();
  const number = (n, d) => n.toLocaleString(settings.lang, { maximumFractionDigits: d });
  if (ms <= 1000) {
    const rate = 1000 / ms;
    $("rate").textContent = number(rate, rate < 10 ? 1 : 0);
    $("rateUnit").textContent = kind === "key" ? tx.pressesPerSec : tx.clicksPerSec;
  } else {
    const parts = [[Math.floor(ms / 3600000), tx.h], [Math.floor(ms / 60000) % 60, tx.m], [(ms % 60000) / 1000, tx.s]];
    $("rate").textContent = parts.filter((p) => p[0]).map((p) => `${number(p[0], 2)} ${p[1]}`).join(" ");
    $("rateUnit").textContent = tx.between;
  }
  const v = toSlider(ms);
  if (document.activeElement !== $("slider")) $("slider").value = v;
  $("slider").style.setProperty("--p", `calc(14px + (100% - 28px) * ${v / 1000})`);
}

// ---- Rendering ---------------------------------------------------------

function hotkeyLabel(hotkey) {
  const mac = { Ctrl: "⌃", Alt: "⌥", Shift: "⇧", Super: "⌘" };
  return hotkey.split("+").map((p) => (isMac && mac[p]) || NAMES[p] || p.replace(/^(Key|Digit)/, "").replace("Super", "Win")).join(isMac ? " " : " + ");
}

function render() {
  const c = cfg(), tx = t();
  document.documentElement.lang = settings.lang;
  document.body.dataset.kind = kind;
  document.querySelectorAll("[data-t]").forEach((el) => (el.textContent = tx[el.dataset.t]));
  $("langCode").textContent = settings.lang.toUpperCase();
  $("lang").setAttribute("aria-label", tx.language);
  $("lang").title = tx.language;
  document.querySelectorAll("#langMenu button").forEach((b) => b.setAttribute("aria-checked", b.lang === settings.lang));
  document.querySelector(".thumb").style.transform = `translateX(${KINDS.indexOf(kind) * 100}%)`;
  for (const f of ["hours", "minutes", "seconds", "millis", "jitter", "limit"]) if (document.activeElement !== $(f)) $(f).value = c[f];
  for (const f of ["double", "jitterOn", "limitOn", "fixedOn"]) $(f).checked = c[f];
  for (const f of ["jitter", "limit", "fixed"]) $(f + "On").parentElement.querySelector(".extra").classList.toggle("off", !c[f + "On"]);
  $("onTop").checked = settings.onTop;
  $("pick").textContent = picking ? `${picking}…` : `${c.x}, ${c.y}`;
  $("pick").title = tx.pick;
  $("keyCap").textContent = listening === "key" ? tx.listen : c.keyLabel;
  $("keyCap").classList.toggle("listening", listening === "key");
  $("hotkey").textContent = listening === "hotkey" ? tx.listen : hotkeyLabel(c.hotkey);
  $("hotkey").classList.toggle("listening", listening === "hotkey");
  $("start").textContent = tx.start;
  $("stop").textContent = tx.stop;
  renderRate();
  renderStatus();
}

function renderStatus() {
  const s = statuses[KINDS.indexOf(kind)] || { running: false, count: 0 };
  document.querySelectorAll("[data-kind][role=tab]").forEach((b, i) => {
    b.setAttribute("aria-selected", b.dataset.kind === kind);
    b.classList.toggle("running", !!statuses[i]?.running);
  });
  $("start").disabled = s.running;
  $("stop").disabled = !s.running;

  const note = $("note"), tx = t();
  let text = "", warn = false;
  if (picking) text = fill(tx.picking, picking);
  else if (!permitted) [text, warn] = [tx.permission, true];
  else if (notice) [text, warn] = [notice, true];
  else if (s.count) text = fill(tx.done, s.count.toLocaleString(settings.lang));
  if (note.dataset.text === text) return;
  note.dataset.text = text;
  note.textContent = text;
  note.classList.toggle("warn", warn);
  if (!permitted && !picking) {
    const b = document.createElement("button");
    b.textContent = tx.allow;
    b.onclick = () => invoke("has_permission", { ask: true });
    note.append(b);
  }
}

function warn(text) {
  notice = text;
  renderStatus();
}

// ---- Picking shortcuts and keys -------------------------------------------

async function enableHotkeys() {
  const failed = await invoke("set_hotkeys", { enabled: true });
  if (failed.length) warn(fill(t().taken, hotkeyLabel(settings[failed[0]].hotkey)));
}

async function listen(what) {
  if (listening) return stopListening();
  await invoke("set_hotkeys", { enabled: false });
  listening = what;
  notice = null;
  render();
}

async function stopListening() {
  listening = null;
  await save();
  await enableHotkeys();
  render();
}

function keyLabel(e) {
  if (NAMES[e.code]) return NAMES[e.code];
  if (e.key.length !== 1) return e.key === "Dead" ? e.code.replace(/^(Key|Digit)/, "") : e.key;
  // Turkish keyboards: i → İ, ı → I. English keyboards: i → I.
  return e.code === "KeyI" && e.key === "i" ? "I" : e.key.toLocaleUpperCase("tr");
}

window.addEventListener("keydown", (e) => {
  if (!listening) {
    if (e.key === "Enter" && e.target.matches("input")) e.target.blur();
    return;
  }
  e.preventDefault();
  e.stopPropagation();
  if (/^(Shift|Control|Alt|Meta|OS|Fn|CapsLock)/.test(e.code) || e.repeat) return;
  if (!KEYS_OK.test(e.code)) return warn(t().unsupported);

  if (listening === "key") {
    // If the macro pressed a shortcut key, it would trigger itself.
    if (KINDS.some((k) => settings[k].hotkey === e.code)) return warn(fill(t().clash, hotkeyLabel(e.code)));
    Object.assign(cfg(), { keyCode: e.code, keyLabel: keyLabel(e) });
  } else {
    const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean);
    if (!/^F\d/.test(e.code) && !mods.some((m) => m !== "Shift")) return warn(t().needMod);
    const hotkey = [...mods, e.code].join("+");
    if (KINDS.some((k) => k !== kind && settings[k].hotkey === hotkey) || hotkey === settings.key.keyCode) return warn(fill(t().clash, hotkeyLabel(hotkey)));
    cfg().hotkey = hotkey;
  }
  notice = null;
  stopListening();
}, true);

// ---- Language menu ---------------------------------------------------------

function toggleMenu(open) {
  $("langMenu").hidden = !open;
  $("lang").setAttribute("aria-expanded", open);
  if (open) $("langMenu").querySelector('[aria-checked="true"]').focus();
}

function bindLanguageMenu() {
  for (const [code, { name }] of Object.entries(LANGUAGES)) {
    const b = document.createElement("button");
    b.type = "button";
    b.lang = code;
    b.textContent = name;
    b.setAttribute("role", "menuitemradio");
    b.addEventListener("click", () => {
      settings.lang = code;
      notice = null;
      toggleMenu(false);
      save();
      render();
    });
    $("langMenu").append(b);
  }
  $("lang").addEventListener("click", () => toggleMenu($("langMenu").hidden));
  document.addEventListener("pointerdown", (e) => {
    if (!e.target.closest("#lang, #langMenu")) toggleMenu(false);
  });
  $("langMenu").addEventListener("keydown", (e) => {
    const items = [...$("langMenu").children], i = items.indexOf(document.activeElement);
    if (e.key === "ArrowDown") items[(i + 1) % items.length].focus();
    else if (e.key === "ArrowUp") items[(i + items.length - 1) % items.length].focus();
    else if (e.key === "Escape") { toggleMenu(false); $("lang").focus(); }
    else return;
    e.preventDefault();
  });
}

// ---- Events --------------------------------------------------------------

function bind() {
  document.querySelectorAll("[role=tab]").forEach((b) => b.addEventListener("click", async () => {
    document.activeElement?.blur();
    if (listening) await stopListening();
    kind = b.dataset.kind;
    notice = null;
    render();
  }));

  const limits = { hours: 999, minutes: 999, seconds: 9999, millis: 99999, jitter: 99999, limit: 9999999 };
  for (const [f, max] of Object.entries(limits)) {
    const el = $(f);
    el.addEventListener("focus", () => el.select());
    el.addEventListener("input", () => {
      el.value = el.value.replace(/\D/g, "");
      cfg()[f] = Math.min(max, Number(el.value) || 0);
      renderRate();
      saveSoon();
    });
    el.addEventListener("blur", () => {
      if (f === "limit") cfg().limit = Math.max(1, cfg().limit);
      if (totalMs(cfg()) === 1) cfg().millis = 1; // the shortest interval is 1 ms
      saveSoon();
      setTimeout(render);
    });
  }
  $("slider").addEventListener("input", (e) => {
    setTotal(Math.max(1, tidy(fromSlider(Number(e.target.value)))));
    render();
    saveSoon();
  });
  $("slider").addEventListener("change", (e) => e.target.blur());

  for (const f of ["double", "jitterOn", "limitOn", "fixedOn"]) {
    $(f).addEventListener("change", (e) => { cfg()[f] = e.target.checked; save(); render(); });
  }
  $("fixedOn").addEventListener("change", () => {
    if (cfg().fixedOn && !cfg().x && !cfg().y) $("pick").click(); // no position picked yet
  });
  $("onTop").addEventListener("change", (e) => { settings.onTop = e.target.checked; save(); });
  bindLanguageMenu();
  $("keyCap").addEventListener("click", () => listen("key"));
  $("hotkey").addEventListener("click", () => listen("hotkey"));

  $("pick").addEventListener("click", async () => {
    if (picking) return;
    const target = cfg();
    for (picking = 3; picking > 0; picking--) {
      render();
      await new Promise((r) => setTimeout(r, 1000));
    }
    [target.x, target.y] = await invoke("cursor");
    save();
    render();
  });

  $("start").addEventListener("click", async () => {
    document.activeElement?.blur(); // keep the macro key out of text fields
    await save();
    invoke("start", { kind });
  });
  $("stop").addEventListener("click", () => invoke("stop", { kind }));
  $("min").addEventListener("click", () => appWindow.minimize());
  $("close").addEventListener("click", () => appWindow.close());
  window.addEventListener("contextmenu", (e) => e.preventDefault());
}

(async () => {
  settings = await invoke("get_settings");
  if (!LANGUAGES[settings.lang]) settings.lang = "en";
  bind();
  render();
  await enableHotkeys();
  permitted = await invoke("has_permission", { ask: true });
  setInterval(async () => {
    statuses = await invoke("status");
    renderStatus();
  }, 120);
  setInterval(async () => { permitted = await invoke("has_permission", { ask: false }); }, 1500);
})();
