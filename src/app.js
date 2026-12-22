"use strict";
const { invoke } = window.__TAURI__.core;
const tauriEvent = window.__TAURI__.event;
const appWindow = window.__TAURI__.window.getCurrentWindow();
const $ = (id) => document.getElementById(id);

const isAndroid = document.documentElement.dataset.os === "android";
const isMac = !isAndroid && navigator.userAgent.includes("Mac");
if (!isAndroid) document.documentElement.dataset.os = isMac ? "mac" : "other";

const KINDS = ["left", "right", "key", "record", "task"];
const SPEEDS = [0.5, 1, 2, 5];
const KEYS_OK = /^(Key[A-Z]|Digit\d|F([1-9]|1[0-2])|Numpad(\d|Add|Subtract|Multiply|Divide|Decimal|Enter)|Arrow(Up|Down|Left|Right)|Minus|Equal|Bracket(Left|Right)|Semicolon|Quote|Backquote|Backslash|IntlBackslash|Comma|Period|Slash|Escape|Backspace|Tab|Enter|Space|Home|End|PageUp|PageDown|Delete)$/;
const NAMES = { Space: "Space", Escape: "Esc", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→", Backspace: "⌫" };

let settings, kind = "left", statuses = [], recorder = {}, permitted = true, notice = null, noteAction = null, listening = null, picking = 0;
const t = () => (isAndroid ? { ...LANGUAGES[settings.lang], ...LANGUAGES[settings.lang].android } : LANGUAGES[settings.lang]);
const fill = (text, value) => text.replace("{0}", value);
const cfg = () => settings[kind];
// All shortcuts; the recording has one to record and one to play.
const shortcuts = () => [...KINDS.map((k) => [k, settings[k].hotkey]), ["recordHotkey", settings.recordHotkey]];

let saveTimer;
function save() {
  clearTimeout(saveTimer);
  keepTask();
  return invoke("save_settings", { settings });
}
function saveSoon() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(save, 150);
}

// ---- Speed -----------------------------------------------------------

// Android drops faster taps.
const MIN_MS = isAndroid ? 5 : 1;
const totalMs = (c) => Math.max(MIN_MS, ((c.hours * 60 + c.minutes) * 60 + c.seconds) * 1000 + c.millis);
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

/** The tabs are as wide as their text needs. */
function moveThumb() {
  const tab = document.querySelector(`[role=tab][data-kind=${kind}]`), thumb = document.querySelector(".thumb");
  thumb.style.width = `${tab.offsetWidth}px`;
  thumb.style.transform = `translateX(${tab.offsetLeft}px)`;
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
  for (const f of ["hours", "minutes", "seconds", "millis", "jitter", "limit"]) if (document.activeElement !== $(f)) $(f).value = c[f];
  for (const f of ["double", "jitterOn", "limitOn", "fixedOn", "moves"]) $(f).checked = c[f];
  for (const f of ["jitter", "limit", "fixed"]) $(f + "On").parentElement.querySelector(".extra").classList.toggle("off", !c[f + "On"]);
  $("onTop").checked = settings.onTop;
  $("autoUpdate").checked = settings.autoUpdate;
  renderUpdate();
  $("pick").textContent = picking ? `${picking}…` : `${c.x}, ${c.y}`;
  $("pick").title = tx.pick;
  $("keyCap").textContent = listening === "key" ? tx.listen : c.keyLabel;
  $("keyCap").classList.toggle("listening", listening === "key");
  $("hotkey").textContent = listening === "hotkey" ? tx.listen : hotkeyLabel(c.hotkey);
  $("hotkey").classList.toggle("listening", listening === "hotkey");
  $("hotkeyLabel").textContent = kind === "record" ? tx.playHotkey : tx.hotkey;
  $("recordHotkey").textContent = listening === "recordHotkey" ? tx.listen : hotkeyLabel(settings.recordHotkey);
  $("recordHotkey").classList.toggle("listening", listening === "recordHotkey");
  document.querySelectorAll("#speeds button").forEach((b) => {
    b.setAttribute("aria-checked", Number(b.dataset.speed) === c.speed);
    b.textContent = `${Number(b.dataset.speed).toLocaleString(settings.lang)}×`;
  });
  $("start").textContent = kind === "record" ? tx.play : tx.start;
  $("stop").textContent = tx.stop;
  renderRate();
  renderTask();
  renderStatus();
}

function renderStatus() {
  const s = statuses[KINDS.indexOf(kind)] || { running: false, count: 0 };
  document.querySelectorAll("[data-kind][role=tab]").forEach((b) => {
    b.setAttribute("aria-selected", b.dataset.kind === kind);
    b.classList.toggle("running", !!statuses[KINDS.indexOf(b.dataset.kind)]?.running);
  });
  moveThumb(); // the running dot makes a tab wider
  const { recording = false, presses = 0, length = 0 } = recorder;
  $("start").disabled = s.running || recording || (kind === "record" && !presses) || (kind === "task" && !canStartTask());
  $("stop").disabled = !s.running;

  const note = $("note"), tx = t();
  document.body.classList.toggle("recording", recording);
  $("recButton").lastChild.textContent = recording ? tx.recStop : presses ? tx.recAgain : tx.recStart;
  const tenths = Math.floor(length / 100), minutes = Math.floor(tenths / 600);
  $("recTime").textContent = `${minutes}:${String(Math.floor(tenths / 10) % 60).padStart(2, "0")}.${tenths % 10}`;
  $("recInfo").textContent = presses || recording ? fill(tx.recCount, presses.toLocaleString(settings.lang)) : tx.recEmpty;
  let text = "", warn = false, button = null, action = null;
  const own = kind === "task" && !s.running && taskNote();
  if (kind === "task") renderRunningStep();
  if (picking) text = fill(tx.picking, picking);
  else if (!permitted) [text, warn] = [tx.permission, true];
  else if (notice) [text, warn] = [notice, true];
  else if (own) [text, warn, button, action] = own;
  else if (["left", "right"].includes(kind) && cfg().fixedOn && !s.running && !s.count) text = tx.dragDot;
  else if (s.count) text = fill(tx.done, s.count.toLocaleString(settings.lang));
  if (!permitted && !picking) [button, action] = [tx.allow, () => invoke("has_permission", { ask: true })];
  noteAction = action; // the text can stay the same while the action changes
  if (note.dataset.text === text + button) return;
  note.dataset.text = text + button;
  note.textContent = text;
  note.classList.toggle("warn", !!warn);
  if (button) {
    const b = document.createElement("button");
    b.type = "button";
    b.textContent = button;
    b.addEventListener("click", () => noteAction());
    note.append(" ", b);
  }
}

function warn(text) {
  notice = text;
  renderStatus();
}

// ---- Picking shortcuts and keys -------------------------------------------

async function enableHotkeys() {
  const failed = await invoke("set_hotkeys", { enabled: true });
  if (failed.length) warn(fill(t().taken, hotkeyLabel(failed[0])));
}

async function listen(what) {
  if (listening) return stopListening();
  if (recorder.recording) return;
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

function pickKey(code, label, mods) {
  const clash = (hotkey) => warn(fill(t().clash, hotkeyLabel(hotkey)));
  notice = null;
  if (!KEYS_OK.test(code)) return warn(t().unsupported);
  if (listening === "key") {
    // If the macro pressed a shortcut key, it would trigger itself.
    if (shortcuts().some(([, hotkey]) => hotkey === code)) return clash(code);
    Object.assign(cfg(), { keyCode: code, keyLabel: label });
  } else {
    const own = listening === "hotkey" ? kind : listening;
    const hotkey = [...mods, code].join("+");
    if (shortcuts().some(([k, other]) => k !== own && other === hotkey) || hotkey === settings.key.keyCode || taskPresses(hotkey)) return clash(hotkey);
    if (own === "recordHotkey") settings.recordHotkey = hotkey;
    else cfg().hotkey = hotkey;
    // A letter works as a shortcut, but cannot be typed meanwhile.
    if (!mods.length && !/^F\d/.test(code)) notice = fill(t().blocked, label);
  }
  stopListening();
}

window.addEventListener("keydown", (e) => {
  if (!listening) {
    if (e.key === "Enter" && e.target.matches("input")) e.target.blur();
    return;
  }
  e.preventDefault();
  e.stopPropagation();
  if (listening === "step") return captureStep(e);
  if (/^(Shift|Control|Alt|Meta|OS|Fn|CapsLock)/.test(e.code) || e.repeat) return;
  pickKey(e.code, keyLabel(e), [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean));
}, true);

window.addEventListener("keyup", (e) => {
  if (listening !== "step") return;
  e.preventDefault();
  captureStep(e);
}, true);

// Mac top-row keys pressed without fn, such as play/pause for F8.
tauriEvent.listen("top-row", ({ payload }) => {
  if (!listening || !document.hasFocus()) return;
  if (listening === "step") setStepKeys([...pressed, payload]);
  else pickKey(payload, payload, []);
});

// ---- Target ----------------------------------------------------------------

tauriEvent.listen("dot-moved", ({ payload: [which, x, y] }) => {
  if (aimed(which, x, y)) return;
  Object.assign(settings[which], { x, y });
  if (which === kind) $("pick").textContent = `${x}, ${y}`;
  saveSoon();
});

/** Counts down while the user moves the mouse to the place. */
async function pickPlace() {
  for (picking = 3; picking > 0; picking--) {
    render();
    await new Promise((r) => setTimeout(r, 1000));
  }
  return invoke("cursor");
}

async function placeDot(which, at) {
  const [x, y] = await invoke("place_dot", { kind: which, at });
  Object.assign(settings[which], { x, y });
}

// ---- Updates ---------------------------------------------------------------

let update = { stage: "idle", current: "" };

function renderUpdate() {
  const tx = t(), { stage, version, current } = update, isNew = stage === "available" || stage === "ready";
  $("updates").textContent = isNew ? fill(tx.newVersion, version) : current;
  $("updates").classList.toggle("new", isNew);
  $("updateText").textContent = {
    checking: tx.checking, latest: fill(tx.latest, current), available: fill(tx.available, version),
    downloading: fill(tx.downloading, version), ready: fill(tx.ready, version), failed: tx.updateFailed,
  }[stage] || fill(tx.version, current);
  // Release notes are Markdown; show them as plain text.
  const notes = isNew && (update.notes || "").replace(/^#+ */gm, "").replace(/^[-*] /gm, "• ").replace(/\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/[*`]/g, "").trim();
  $("notes").hidden = !notes;
  $("notes").lastElementChild.textContent = notes || "";
  $("updateButton").textContent = { available: tx.download, downloading: tx.download, ready: tx.restart }[stage] || tx.checkNow;
  $("updateButton").disabled = stage === "checking" || stage === "downloading";
}

async function refreshUpdate() {
  const now = await invoke("update_info");
  if (JSON.stringify(now) === JSON.stringify(update)) return;
  update = now;
  renderUpdate();
}

function showOldCopies(copies) {
  const list = $("oldList"), tx = t();
  list.replaceChildren();
  if (!copies.length) {
    const p = document.createElement("p");
    p.textContent = tx.noOld;
    list.append(p);
  }
  for (const copy of copies) {
    const row = document.createElement("div"), text = document.createElement("p"), where = document.createElement("small"), b = document.createElement("button");
    text.textContent = copy.name;
    where.textContent = [copy.version, copy.folder].filter(Boolean).join(" · ");
    text.append(where);
    text.title = copy.path;
    b.type = "button";
    b.className = "cap";
    b.textContent = tx.remove;
    b.addEventListener("click", async () => {
      b.disabled = true;
      try {
        await invoke("delete_old_copy", { path: copy.path });
        row.remove();
        if (!list.children.length) showOldCopies([]);
      } catch {
        b.disabled = false;
        where.textContent = tx.removeFailed;
      }
    });
    row.append(text, b);
    list.append(row);
  }
}

function bindUpdates() {
  $("updates").addEventListener("click", () => {
    $("oldList").replaceChildren();
    $("sheet").showModal();
  });
  $("sheetClose").addEventListener("click", () => $("sheet").close());
  $("sheet").addEventListener("click", (e) => { if (e.target === $("sheet")) $("sheet").close(); });
  $("autoUpdate").addEventListener("change", (e) => {
    settings.autoUpdate = e.target.checked;
    save();
    if (settings.autoUpdate) invoke("update_check", { download: true });
  });
  $("updateButton").addEventListener("click", async () => {
    if (update.stage !== "ready") {
      await invoke("update_check", { download: update.stage === "available" || settings.autoUpdate });
      return refreshUpdate();
    }
    $("updateButton").disabled = true;
    try {
      await save();
      await invoke("update_install");
    } catch (error) {
      $("updateText").textContent = `${t().updateFailed} (${error})`;
      $("updateButton").disabled = false;
    }
  });
  $("findOld").addEventListener("click", async () => {
    $("findOld").disabled = true;
    const copies = await invoke("find_old_copies");
    if (copies) showOldCopies(copies); // Android opens its own file list instead
    $("findOld").disabled = false;
  });
  // Once at the start and then every six hours.
  const check = () => invoke("update_check", { download: settings.autoUpdate });
  check();
  setInterval(check, 6 * 3600 * 1000);
  setInterval(refreshUpdate, 1000);
}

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
  menuKeys($("langMenu"), () => { toggleMenu(false); $("lang").focus(); });
}

function menuKeys(menu, close) {
  menu.addEventListener("keydown", (e) => {
    const items = [...menu.children], i = items.indexOf(document.activeElement);
    if (e.key === "ArrowDown") items[(i + 1) % items.length].focus();
    else if (e.key === "ArrowUp") items[(i + items.length - 1) % items.length].focus();
    else if (e.key === "Escape") close();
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
    notice = undo = null;
    closeStep();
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
      if (totalMs(cfg()) === MIN_MS) cfg().millis = MIN_MS;
      saveSoon();
      setTimeout(render);
    });
  }
  $("slider").addEventListener("input", (e) => {
    setTotal(Math.max(MIN_MS, tidy(fromSlider(Number(e.target.value)))));
    render();
    saveSoon();
  });
  $("slider").addEventListener("change", (e) => e.target.blur());

  for (const f of ["double", "jitterOn", "limitOn", "moves"]) {
    $(f).addEventListener("change", (e) => { cfg()[f] = e.target.checked; save(); render(); });
  }
  $("fixedOn").addEventListener("change", async (e) => {
    const c = cfg();
    c.fixedOn = e.target.checked;
    if (c.fixedOn && !c.x && !c.y) await placeDot(kind, null); // never placed yet
    save();
    render();
  });
  for (const speed of SPEEDS) {
    const b = document.createElement("button");
    b.type = "button";
    b.dataset.speed = speed;
    b.setAttribute("role", "radio");
    b.addEventListener("click", () => { cfg().speed = speed; save(); render(); });
    $("speeds").append(b);
  }
  $("recButton").addEventListener("click", async () => {
    document.activeElement?.blur();
    if (listening) await stopListening();
    notice = null;
    const on = !recorder.recording;
    if (on) await save();
    await invoke("record", { on });
    await refresh();
  });
  $("onTop").addEventListener("change", (e) => { settings.onTop = e.target.checked; save(); });
  bindLanguageMenu();
  bindTask();
  $("keyCap").addEventListener("click", () => listen("key"));
  $("hotkey").addEventListener("click", () => listen("hotkey"));
  $("recordHotkey").addEventListener("click", () => listen("recordHotkey"));

  $("pick").addEventListener("click", async () => {
    if (picking) return;
    const which = kind;
    if (isAndroid) { // brings the target back into view
      await placeDot(which, null);
      return save().then(render);
    }
    await placeDot(which, await pickPlace());
    save();
    render();
  });

  $("start").addEventListener("click", async () => {
    document.activeElement?.blur(); // keep the macro key out of text fields
    // There is no mouse pointer on Android, so taps always need a target.
    if (isAndroid && ["left", "right"].includes(kind) && !cfg().fixedOn) return $("fixedOn").click();
    if (kind === "task" && !taskReady()) return;
    await save();
    invoke("start", { kind });
  });
  $("stop").addEventListener("click", () => invoke("stop", { kind }));
  $("min").addEventListener("click", () => appWindow.minimize());
  $("close").addEventListener("click", () => appWindow.close());
  window.addEventListener("contextmenu", (e) => e.preventDefault());
}

async function refresh() {
  const s = await invoke("status");
  statuses = s.macros;
  recorder = s;
  renderStatus();
}

(async () => {
  settings = await invoke("get_settings");
  if (!LANGUAGES[settings.lang]) settings.lang = "en";
  loadTasks();
  bind();
  await refreshUpdate();
  render();
  bindUpdates();
  document.fonts.ready.then(moveThumb);
  await enableHotkeys();
  permitted = await invoke("has_permission", { ask: !isAndroid });
  $("setupOpen").addEventListener("click", () => invoke("has_permission", { ask: true }));
  if (isAndroid && !permitted) $("setup").showModal();
  setInterval(refresh, 120);
  setInterval(async () => { permitted = await invoke("has_permission", { ask: false }); }, 1500);
})();
