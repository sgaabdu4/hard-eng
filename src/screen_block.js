(() => {
  const NAMES = ["pointerdown", "mousedown", "touchstart", "pointerup", "mouseup", "touchend", "click", "focus", "focusin"];
  const stop = (event) => {
    event.stopImmediatePropagation();
    if (event.type === "click") event.preventDefault();
  };
  for (const name of NAMES) addEventListener(name, stop, { capture: true });
  return "blocked";
})()
