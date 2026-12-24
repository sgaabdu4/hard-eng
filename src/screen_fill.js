(([selector, value]) => {
  const all = document.querySelectorAll(selector);
  if (all.length !== 1 || !("value" in all[0])) return "none";
  const [field] = all;
  const isText = field.nodeName === "TEXTAREA" || (field.nodeName === "INPUT" && !["button", "checkbox", "file", "image", "radio", "reset", "submit"].includes(field.type));
  if (!isText || field.disabled || field.readOnly || !field.checkVisibility({ visibilityProperty: true })) return "none";
  field.focus();
  // A framework watches the value of its own field, so the browser's setter is used.
  Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), "value").set.call(field, value);
  for (const name of ["input", "change"]) field.dispatchEvent(new Event(name, { bubbles: true }));
  // A field drops what it cannot hold, such as the end of a line.
  return field.value === value ? "filled" : "none";
})(GIVEN)
