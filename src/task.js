"use strict";
// The task tab: a description becomes steps, and every step can be added and changed by hand.
// Loaded before app.js; uses its settings, render(), save() and listen().

const STEP_KINDS = isAndroidPage() ? ["open", "click", "swipe", "type", "wait"] : ["open", "key", "type", "click", "swipe", "wait"];
const DIRECTIONS = { up: "↑", down: "↓", left: "←", right: "→" };
const NEW_STEPS = {
  open: { target: "" }, key: { keys: [], hold: 0, times: 1, gap: 100 }, type: { text: "" },
  click: { button: "left", at: false, x: 0, y: 0, hold: 0, times: 1, gap: 100 }, swipe: { dir: "down" }, wait: { ms: 1000 },
};
const MAX_STEPS = 500;

function isAndroidPage() {
  return document.documentElement.dataset.os === "android";
}

let openStep = -1, stepsShown = "", missed = [], undo = null, pressed = [];
// Android: the target of the tap tab is borrowed to choose the place for a step.
let aiming = null;
// The last error belongs to a task that is no longer shown.
let oldError = false;

const task = () => settings.task;
const stepsText = () => JSON.stringify([task().steps, openStep, settings.lang, listening === "step" && pressed, picking]);

function element(tag, props = {}, ...children) {
  const el = Object.assign(document.createElement(tag), props);
  el.append(...children);
  return el;
}

// ---- What a step says --------------------------------------------------------

function codeLabel(code) {
  const mac = { ShiftLeft: "⇧", ControlLeft: "⌃", AltLeft: "⌥", MetaLeft: "⌘" };
  const other = { ShiftLeft: "Shift", ControlLeft: "Ctrl", AltLeft: "Alt", MetaLeft: "Win" };
  const signs = { Minus: "-", Equal: "=", BracketLeft: "[", BracketRight: "]", Semicolon: ";", Quote: "'", Backquote: "`", Backslash: "\\", Comma: ",", Period: ".", Slash: "/" };
  return (isMac ? mac : other)[code] || NAMES[code] || signs[code] || code.replace(/^(Key|Digit)/, "").replace("Numpad", "Num ");
}
const keysLabel = (keys) => keys.map(codeLabel).join(" + ");

function timeLabel(ms) {
  return ms < 1000 ? `${ms} ${t().ms}` : `${(ms / 1000).toLocaleString(settings.lang, { maximumFractionDigits: 3 })} ${t().s}`;
}

function stepLabel(step) {
  const many = [step.hold && timeLabel(step.hold), step.times > 1 && `${step.times}×`];
  const parts = {
    open: () => [step.target.replace(/^https?:\/\/(www\.)?/, "")],
    key: () => [keysLabel(step.keys), ...many],
    type: () => [step.text],
    click: () => [t()[step.button], step.at && `${step.x}, ${step.y}`, ...many],
    swipe: () => [DIRECTIONS[step.dir]],
    wait: () => [timeLabel(step.ms)],
  }[step.do]();
  return parts.filter(Boolean).join(" · ") || "…";
}

const works = (step) => !isAndroid || step.do !== "key" || step.keys.join() === "Enter";
/** Steps that are still empty, or on Android a tap without a place, cannot run. */
const unfinished = (step) => ({ open: !step.target, key: !step.keys?.length, type: !step.text, click: isAndroid && !step.at }[step.do] || false);

/** A step that presses a shortcut of this app would start or stop a macro. */
function stepShortcut(step) {
  if (step.do !== "key") return null;
  const mods = [["ControlLeft", "Ctrl"], ["AltLeft", "Alt"], ["ShiftLeft", "Shift"], ["MetaLeft", "Super"]];
  const rest = step.keys.filter((k) => !mods.some(([code]) => code === k));
  return rest.length === 1 ? [...mods.filter(([code]) => step.keys.includes(code)).map((m) => m[1]), rest[0]].join("+") : null;
}
const taskPresses = (hotkey) => task().steps.some((step) => stepShortcut(step) === hotkey);
const taskClash = () => shortcuts().map(([, hotkey]) => hotkey).find((hotkey) => hotkey && taskPresses(hotkey));

// ---- The saved tasks ---------------------------------------------------------
// settings.task is the one that is shown and runs; settings.tasks holds them all.
// A task without a name of its own is called like the start of its description.

const MAX_TASKS = 50;
const blankTask = () => ({ name: "", prompt: "", steps: [], limitOn: true, limit: 1 });

function loadTasks() {
  settings.tasks = (settings.tasks || []).map((saved) => ({ ...blankTask(), ...saved }));
  if (!settings.tasks.length) settings.tasks.push(blankTask()); // from before there were several
  if (!settings.tasks[settings.taskIndex]) settings.taskIndex = 0;
  keepTask();
}

/** Writes the shown task back into the list. */
function keepTask() {
  const { prompt, steps, limitOn, limit } = task();
  Object.assign(settings.tasks[settings.taskIndex], { prompt, steps, limitOn, limit });
}

function showTask(i) {
  settings.taskIndex = i;
  const { prompt, steps, limitOn, limit } = settings.tasks[i];
  Object.assign(task(), { prompt, steps, limitOn, limit });
  missed = [];
  undo = notice = null;
  oldError = true;
  $("prompt").value = prompt;
  $("steps").scrollTop = 0;
}

function taskName(i) {
  const { name, prompt } = settings.tasks[i];
  const start = prompt.trim().split(/[,;\n、。，；]|\.(?=\s|$)/)[0].trim();
  return name || start.slice(0, 60) || `${t().task} ${i + 1}`;
}

const taskRuns = () => !!statuses[KINDS.indexOf("task")]?.running;

/** Changes which task is shown; not while one runs. */
async function changeTask(change) {
  if (listening) await stopListening();
  if (taskRuns() || picking) return;
  closeStep();
  keepTask();
  change();
  save();
  render();
}

const newTask = () => changeTask(() => {
  settings.tasks.push(blankTask());
  showTask(settings.tasks.length - 1);
});

const deleteTask = () => changeTask(() => {
  const i = settings.taskIndex, [old] = settings.tasks.splice(i, 1), last = !settings.tasks.length;
  if (last) settings.tasks.push(blankTask());
  showTask(Math.min(i, settings.tasks.length - 1));
  undo = { text: t().taskDeleted, back: () => changeTask(() => {
    settings.tasks.splice(i, last ? 1 : 0, old);
    showTask(i);
  }) };
});

function renameTask() {
  $("rename").value = taskName(settings.taskIndex);
  $("taskName").hidden = true;
  $("rename").hidden = false;
  $("rename").select();
}

function endRename(keep) {
  if ($("rename").hidden) return;
  const name = $("rename").value.trim(), i = settings.taskIndex;
  $("rename").hidden = true;
  $("taskName").hidden = false;
  // An empty name goes back to the automatic one.
  if (keep && name !== taskName(i)) settings.tasks[i].name = name;
  save();
  render();
}

function toggleTaskMenu(open) {
  $("taskMenu").hidden = !open;
  $("taskName").setAttribute("aria-expanded", open);
  if (!open) return;
  const item = (text, action, props) => {
    const b = element("button", { type: "button", ...props }, element("span", { textContent: text }));
    b.setAttribute("role", "menuitem");
    b.addEventListener("click", () => { toggleTaskMenu(false); action(); });
    return b;
  };
  const tx = t(), full = settings.tasks.length >= MAX_TASKS;
  const empty = settings.tasks.length === 1 && !task().prompt && !task().steps.length && !settings.tasks[0].name;
  $("taskMenu").replaceChildren(...settings.tasks.map((_, i) => {
    const b = item(taskName(i), () => changeTask(() => { if (i !== settings.taskIndex) showTask(i); }));
    b.setAttribute("role", "menuitemradio");
    b.setAttribute("aria-checked", i === settings.taskIndex);
    return b;
  }), item(tx.newTask, newTask, { className: "apart", disabled: full }), item(tx.rename, renameTask), item(tx.remove, deleteTask, { disabled: empty }));
  const at = $("taskName").getBoundingClientRect();
  $("taskMenu").style.top = `${Math.max(8, Math.min(at.bottom + 4, innerHeight - $("taskMenu").offsetHeight - 8))}px`;
  $("taskMenu").style.left = `${at.left}px`;
  $("taskMenu").querySelector('[aria-checked="true"]').focus();
}

// ---- Changing the list -------------------------------------------------------

function remember(text) {
  const { limitOn, limit } = task(), steps = JSON.parse(JSON.stringify(task().steps));
  undo = { text, back: () => {
    Object.assign(task(), { steps, limitOn, limit });
    undo = null;
    closeStep();
    saveSoon();
    render();
  } };
}

function describe() {
  const text = $("prompt").value.trim();
  if (!text) return $("prompt").focus();
  const { steps, unknown, repeat } = Smart.parse(text);
  missed = unknown;
  notice = null;
  if (steps.length) {
    closeStep();
    const first = !task().steps.length;
    remember(fill(t().made, steps.length));
    if (first) undo.back = null; // nothing to go back to
    Object.assign(task(), { steps: steps.slice(0, MAX_STEPS), limitOn: repeat !== 0, limit: repeat || 1 });
    const clash = !isAndroid && taskClash();
    if (clash) notice = fill(t().clash, hotkeyLabel(clash));
    $("steps").scrollTop = 0;
  }
  save();
  render();
}

function addStep(what) {
  if (task().steps.length >= MAX_STEPS) return;
  closeStep();
  undo = notice = null;
  task().steps.push({ do: what, ...JSON.parse(JSON.stringify(NEW_STEPS[what])) });
  toggleStep(task().steps.length - 1);
  saveSoon();
  const row = $("steps").lastElementChild;
  row.scrollIntoView({ block: "nearest" });
  row.querySelector("input:not([role]), .fields .cap")?.focus();
}

function moveStep(from, by) {
  const steps = task().steps, to = from + by;
  if (to < 0 || to >= steps.length) return;
  steps.splice(to, 0, steps.splice(from, 1)[0]);
  openStep = to;
  undo = null;
  saveSoon();
  render();
  const row = $("steps").children[to];
  row.scrollIntoView({ block: "nearest" });
  row.querySelector(by < 0 ? ".up" : ".down").focus();
}

function deleteStep(i) {
  closeStep();
  remember(t().deleted);
  task().steps.splice(i, 1);
  saveSoon();
  render();
}

/** Closes the open step. Does not draw. */
function closeStep() {
  openStep = -1;
  if (!aiming) return;
  Object.assign(settings.left, aiming.before);
  aiming = null;
  save();
}

async function toggleStep(i) {
  if (listening) await stopListening();
  const same = openStep === i;
  closeStep();
  openStep = same ? -1 : i;
  const step = task().steps[openStep];
  render();
  if (isAndroid && step?.do === "click") await aim(step);
}

async function aim(step) {
  aiming = { step, before: { fixedOn: settings.left.fixedOn, x: settings.left.x, y: settings.left.y } };
  if (!step.at) {
    const [x, y] = await invoke("place_dot", { kind: "left", at: null });
    if (aiming?.step !== step) return;
    Object.assign(step, { at: true, x, y });
  }
  Object.assign(settings.left, { fixedOn: true, x: step.x, y: step.y });
  save();
  render();
}

/** Whether the moved target belongs to a step. */
function aimed(which, x, y) {
  if (!aiming || which !== "left") return false;
  Object.assign(aiming.step, { x, y });
  Object.assign(settings.left, { x, y });
  save();
  render();
  return true;
}

// ---- Key capture -------------------------------------------------------------

const STEP_KEYS_OK = { ShiftLeft: 1, ControlLeft: 1, AltLeft: 1, MetaLeft: 1 };

/** Collects the keys that are held together; letting one go ends it. */
function captureStep(e) {
  const code = e.code.replace(/^(Shift|Control|Alt|Meta)Right$/, "$1Left").replace(/^OS(Left|Right)$/, "MetaLeft");
  if (e.type === "keyup") {
    if (pressed.length) setStepKeys(pressed);
    return;
  }
  if (e.repeat || pressed.includes(code)) return;
  if (!KEYS_OK.test(code) && !STEP_KEYS_OK[code]) return warn(t().unsupported);
  notice = null;
  pressed.push(code);
  render();
}

async function setStepKeys(keys) {
  const step = task().steps[openStep], next = { do: "key", keys };
  pressed = [];
  const taken = shortcuts().find(([, hotkey]) => hotkey === stepShortcut(next));
  if (taken) {
    notice = fill(t().clash, hotkeyLabel(taken[1]));
    return render();
  }
  if (step) step.keys = keys;
  await stopListening();
}

// ---- The open step -----------------------------------------------------------

function changed(row, step) {
  undo = null;
  row.querySelector(".what").textContent = stepLabel(step);
  row.classList.toggle("bad", !works(step) || unfinished(step));
  stepsShown = stepsText();
  $("start").disabled = !canStartTask();
  saveSoon();
}

function field(label, ...controls) {
  return element("div", { className: "field" }, element("span", { textContent: label }), ...controls);
}

function textField(row, step, name, label, placeholder = "") {
  const input = element("input", { type: "text", value: step[name], placeholder, spellcheck: false, maxLength: 2000, className: "wide" });
  input.setAttribute("aria-label", label);
  input.addEventListener("input", () => { step[name] = input.value; changed(row, step); });
  if (name === "target") input.addEventListener("change", () => { step.target = input.value = Smart.address(input.value.trim()); changed(row, step); });
  const box = field(label, input);
  box.firstElementChild.className = "short";
  return box;
}

function numberField(row, step, name, label, min, max, after) {
  const input = element("input", { value: step[name], inputMode: "numeric", maxLength: 6 });
  input.setAttribute("aria-label", label);
  input.addEventListener("focus", () => input.select());
  input.addEventListener("input", () => {
    input.value = input.value.replace(/\D/g, "");
    step[name] = Math.min(max, Math.max(min, Number(input.value) || 0));
    changed(row, step);
    after?.();
  });
  input.addEventListener("blur", () => { input.value = step[name]; });
  return field(label, input);
}

/** A time in milliseconds or seconds; a click on the unit changes it. */
function timeField(row, step, name, label, min) {
  let seconds = step[name] >= 1000 || step[name] === 0;
  const input = element("input", { inputMode: "decimal", maxLength: 8 }), unit = element("button", { type: "button", className: "unit" });
  const show = () => {
    input.value = seconds ? step[name] / 1000 : step[name];
    unit.textContent = seconds ? t().s : t().ms;
  };
  input.setAttribute("aria-label", label);
  input.addEventListener("focus", () => input.select());
  input.addEventListener("input", () => {
    input.value = input.value.replace(seconds ? /[^\d.,]/g : /\D/g, "");
    const n = parseFloat(input.value.replace(",", ".")) || 0;
    step[name] = Math.min(86400000, Math.max(min, Math.round(seconds ? n * 1000 : n)));
    changed(row, step);
  });
  input.addEventListener("blur", show);
  unit.addEventListener("click", () => { seconds = !seconds; show(); });
  show();
  return field(label, input, unit);
}

function choiceField(row, step, name, label, options) {
  const box = element("div", { className: "choices" });
  box.setAttribute("role", "radiogroup");
  for (const [value, text] of options) {
    const b = element("button", { type: "button", textContent: text });
    b.setAttribute("role", "radio");
    b.setAttribute("aria-checked", step[name] === value);
    b.addEventListener("click", () => {
      step[name] = value;
      for (const other of box.children) other.setAttribute("aria-checked", other === b);
      changed(row, step);
    });
    box.append(b);
  }
  return field(label, box);
}

function placeField(step) {
  const tx = t();
  const pick = element("button", { type: "button", className: "link", title: tx.pick });
  if (isAndroid) { // the target on the screen is dragged there
    pick.textContent = `${step.x}, ${step.y}`;
    pick.addEventListener("click", () => { step.at = false; closeStepAim(); aim(step); });
    return field(tx.place, pick);
  }
  pick.textContent = picking ? `${picking}…` : step.at ? `${step.x}, ${step.y}` : tx.pick;
  pick.addEventListener("click", async () => {
    if (picking) return;
    const at = await pickPlace();
    if (!task().steps.includes(step)) return;
    Object.assign(step, { at: true, x: at[0], y: at[1] });
    undo = null;
    save();
    render();
  });
  const clear = element("button", { type: "button", className: "unit", textContent: "×", hidden: !step.at });
  clear.setAttribute("aria-label", tx.remove);
  clear.addEventListener("click", () => { step.at = false; saveSoon(); render(); });
  return field(tx.place, clear, pick);
}

function closeStepAim() {
  if (aiming) Object.assign(settings.left, aiming.before);
  aiming = null;
}

function stepFields(row, step) {
  const tx = t(), box = element("div", { className: "fields" });
  const often = () => {
    const gap = timeField(row, step, "gap", tx.gap, 1);
    const show = () => { gap.hidden = step.times < 2; };
    show();
    return [timeField(row, step, "hold", tx.holdFor, 0), numberField(row, step, "times", tx.timesLabel, 1, 100000, show), gap];
  };
  if (step.do === "open") box.append(textField(row, step, "target", tx.target, isAndroid ? "YouTube" : "youtube.com"));
  if (step.do === "type") box.append(textField(row, step, "text", tx.text));
  if (step.do === "wait") box.append(timeField(row, step, "ms", tx.duration, 1));
  if (step.do === "swipe") box.append(choiceField(row, step, "dir", tx.direction, Object.entries(DIRECTIONS)));
  if (step.do === "key") {
    const on = listening === "step";
    const cap = element("button", { type: "button", className: "cap", textContent: on ? keysLabel(pressed) || tx.listenKeys : keysLabel(step.keys) || tx.choose });
    cap.classList.toggle("listening", on);
    cap.addEventListener("click", () => { pressed = []; listen("step"); });
    box.append(works(step) ? field(tx.keys, cap) : element("p", { className: "why", textContent: tx.notHere }), ...(works(step) ? often() : []));
  }
  if (step.do === "click") {
    box.append(choiceField(row, step, "button", tx.button, [["left", tx.left], ["right", tx.right]]), placeField(step), ...often());
  }
  return box;
}

// ---- Drawing -----------------------------------------------------------------

function iconButton(name, label, path, action) {
  const b = element("button", { type: "button", className: name, title: label });
  b.setAttribute("aria-label", label);
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg"), line = document.createElementNS(svg.namespaceURI, "path");
  svg.setAttribute("viewBox", "0 0 14 14");
  line.setAttribute("d", path);
  svg.append(line);
  b.append(svg);
  b.addEventListener("click", action);
  return b;
}

function stepRow(step, i) {
  const tx = t(), open = i === openStep;
  const head = element("button", { type: "button", className: "head" },
    element("i", { textContent: i + 1 }), element("b", { textContent: tx[`do_${step.do}`] }), element("span", { className: "what", textContent: stepLabel(step) }));
  head.setAttribute("aria-expanded", open);
  head.addEventListener("click", () => toggleStep(i));
  const line = element("div", { className: "line" }, head);
  const row = element("div", { className: "step" }, line);
  row.classList.toggle("bad", !works(step) || unfinished(step));
  if (open) {
    const up = iconButton("up", tx.up, "M7 11V3M3.5 6.5L7 3l3.5 3.5", () => moveStep(i, -1));
    const down = iconButton("down", tx.down, "M7 3v8M3.5 7.5L7 11l3.5-3.5", () => moveStep(i, 1));
    up.disabled = i === 0;
    down.disabled = i === task().steps.length - 1;
    line.append(up, down, iconButton("remove", tx.remove, "M2.5 4h9M5.5 4V2.5h3V4M4 4l.5 7.5h5L10 4", () => deleteStep(i)));
    row.append(stepFields(row, step));
  }
  return row;
}

function canStartTask() {
  return task().steps.some((s) => works(s) && (!unfinished(s) || (isAndroid && s.do === "click")));
}

function renderTask() {
  const tx = t();
  $("prompt").placeholder = tx.describe;
  if (document.activeElement !== $("prompt")) $("prompt").value = task().prompt;
  $("taskName").firstElementChild.textContent = taskName(settings.taskIndex);
  $("hint").textContent = missed.length ? fill(tx.missed, missed.join(" / ")) : tx.local;
  $("hint").title = missed.length ? missed.join("\n") : "";
  $("hint").classList.toggle("warn", missed.length > 0);
  $("addStep").disabled = !!recorder.recording;
  $("stepsEmpty").hidden = task().steps.length > 0;
  $("steps").hidden = !task().steps.length;
  const now = stepsText();
  if (now !== stepsShown) {
    stepsShown = now;
    const top = $("steps").scrollTop;
    $("steps").replaceChildren(...task().steps.map(stepRow));
    $("steps").scrollTop = top;
  }
  renderRunningStep();
}

function renderRunningStep() {
  if (taskRuns()) oldError = false;
  $("taskName").disabled = taskRuns();
  const at = taskRuns() ? recorder.taskStep : -1;
  [...$("steps").children].forEach((row, i) => {
    if (row.classList.contains("now") === (i === at)) return;
    row.classList.toggle("now", i === at);
    if (i === at && openStep < 0) row.scrollIntoView({ block: "nearest" });
  });
}

/** What the line above the buttons says: [text, is a warning, button text, its action]. */
function taskNote() {
  if (undo) return undo.back ? [undo.text, false, t().undo, undo.back] : [undo.text, false];
  if (recorder.taskError && !oldError) return [fill(t().notOpened, recorder.taskError), true];
  return null;
}

/** Whether the task may start; shows what is missing otherwise. */
function taskReady() {
  undo = missed.length ? undo : null;
  const i = task().steps.findIndex((s) => isAndroid && s.do === "click" && !s.at);
  if (i >= 0) {
    if (openStep !== i) toggleStep(i);
    return false;
  }
  if (openStep >= 0) {
    closeStep();
    render();
  }
  return true;
}

function toggleStepMenu(open) {
  const menu = $("stepMenu");
  menu.hidden = !open;
  $("addStep").setAttribute("aria-expanded", open);
  if (!open) return;
  menu.replaceChildren(...STEP_KINDS.map((what) => {
    const b = element("button", { type: "button", textContent: t()[`do_${what}`] });
    b.setAttribute("role", "menuitem");
    b.addEventListener("click", () => { toggleStepMenu(false); addStep(what); });
    return b;
  }));
  const at = $("addStep").getBoundingClientRect();
  menu.style.top = `${Math.max(8, Math.min(at.bottom + 4, innerHeight - menu.offsetHeight - 8))}px`;
  menu.style.right = `${innerWidth - at.right}px`;
  menu.firstElementChild.focus();
}

function bindTask() {
  $("prompt").addEventListener("input", (e) => {
    task().prompt = e.target.value;
    missed = [];
    renderTask();
    saveSoon();
  });
  $("prompt").addEventListener("keydown", (e) => {
    if (e.key !== "Enter" || !(e.ctrlKey || e.metaKey)) return;
    e.preventDefault();
    describe();
  });
  $("convert").addEventListener("click", describe);
  $("addStep").addEventListener("click", () => toggleStepMenu($("stepMenu").hidden));
  document.addEventListener("pointerdown", (e) => {
    if (!e.target.closest("#addStep, #stepMenu")) toggleStepMenu(false);
  });
  $("taskName").addEventListener("click", () => toggleTaskMenu($("taskMenu").hidden));
  document.addEventListener("pointerdown", (e) => {
    if (!e.target.closest("#taskName, #taskMenu")) toggleTaskMenu(false);
  });
  menuKeys($("taskMenu"), () => { toggleTaskMenu(false); $("taskName").focus(); });
  $("rename").addEventListener("blur", () => endRename(true));
  $("rename").addEventListener("keydown", (e) => { if (e.key === "Escape") endRename(false); });
  menuKeys($("stepMenu"), () => { toggleStepMenu(false); $("addStep").focus(); });
}
