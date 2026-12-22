"use strict";
// Only in the Android app: offers the page what Tauri offers on Mac and Windows.
if (window.AnyKeyNative) {
  const call = async (command, args = {}) => {
    const result = JSON.parse(AnyKeyNative.call(command, JSON.stringify(args)));
    if (result?.error) throw result.error;
    return result;
  };
  const macro = { hours: 0, minutes: 0, seconds: 0, millis: 100, jitterOn: false, jitter: 20, double: false,
    limitOn: false, limit: 100, fixedOn: false, x: 0, y: 0, keyCode: "KeyE", keyLabel: "E", hotkey: "", speed: 1, moves: true };
  const commands = {
    get_settings: async () => {
      const saved = await call("get_settings");
      const settings = { lang: "", onTop: false, autoUpdate: true, recordHotkey: "", ...saved };
      for (const kind of ["left", "right", "key", "record", "task"]) settings[kind] = { ...macro, ...saved[kind] };
      // A task runs once unless the user wants more.
      settings.task = { ...macro, limitOn: true, limit: 1, prompt: "", steps: [], ...saved.task };
      if (!saved.right) settings.right.seconds = 1;
      return settings;
    },
    set_hotkeys: async () => [],
  };
  const handlers = {};
  window.anykeyEvent = (name, payload) => handlers[name]?.({ payload });
  window.__TAURI__ = {
    core: { invoke: (command, args) => (commands[command] || ((a) => call(command, a)))(args) },
    window: { getCurrentWindow: () => ({ minimize: () => call("minimize"), close: () => call("close") }) },
    event: { listen: (name, handler) => { handlers[name] = handler; } },
  };
  document.documentElement.dataset.os = "android";
}
