"use strict";
// The target that marks where a mouse macro clicks. Dragging moves its window.
document.documentElement.dataset.dot = window.__TAURI__.window.getCurrentWindow().label;
window.addEventListener("mousedown", (e) => {
  if (e.button === 0) window.__TAURI__.core.invoke("drag_dot");
});
window.addEventListener("contextmenu", (e) => e.preventDefault());
