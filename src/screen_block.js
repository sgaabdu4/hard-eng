(() => {
  const NAMES = ["pointerdown", "mousedown", "touchstart", "pointerup", "mouseup", "touchend", "click", "focus", "focusin", "keydown", "keypress", "keyup"];
  const HELD = ["click", "keydown"];
  const stop = (event) => {
    event.stopImmediatePropagation();
    if (HELD.includes(event.type)) event.preventDefault();
  };
  for (const name of NAMES) addEventListener(name, stop, { capture: true });
  return "blocked";
})()
