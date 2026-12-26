(([selector, isClick]) => {
  let element;
  try {
    element = document.querySelector(selector);
  } catch {
    return "unknown";
  }
  if (!element || !element.checkVisibility({ visibilityProperty: true })) return "none";
  if (!isClick) return "seen";
  if (element.disabled) return "none";
  element.focus();
  element.click();
  return "clicked";
})(GIVEN);
