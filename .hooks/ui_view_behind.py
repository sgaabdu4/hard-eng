"""The page behind an open modal dialog, for the same-on-base compare of `look` only: the box of each element outside the dialog, the area of each dialog and the names on the top dialog. No measured rule, finding or reviewer fact reads them."""

BEHIND_JS = r"""const behindModal = () => {
  const inside = modals.flatMap((dialog) => [dialog, ...dialog.querySelectorAll("*")]);
  const unread = (el) => el.shadowRoot || el.localName.includes("-") || el.matches("iframe,frame,object,embed");
  if (!modal || inside.some(unread)) return {};
  const painted = (el) => {
    const b = el.getBoundingClientRect();
    return el.checkVisibility({ opacityProperty: true, visibilityProperty: true }) && !cutOut(getComputedStyle(el))
      && b.right + scrollX > 0 && b.bottom + scrollY > 0 && b.width > 1 && b.height > 1;
  };
  const listed = (el) => el.matches(CONTROLS) || ownText(el)
    || (el.matches("img,video,canvas,svg") && !el.closest(CONTROLS) && !el.parentElement.closest("svg"));
  const rowOf = (el) => {
    const b = el.getBoundingClientRect(), room = roomOf(el);
    const cut = [b.left < room.left - 1, b.top < room.top - 1, b.right > room.right + 1, b.bottom > room.bottom + 1].indexOf(true);
    return [name(el), Math.round(b.left), Math.round(b.top), Math.round(b.width), Math.round(b.height), cut < 0 ? "" : room.by[cut] || "the window"];
  };
  const areaOf = (dialog) => {
    let { left, top, right, bottom } = dialog.getBoundingClientRect();
    for (const el of dialog.querySelectorAll("*")) {
      if (!painted(el)) continue;
      const b = el.getBoundingClientRect(), room = roomOf(el);
      const seen = room === viewPort ? b : { left: Math.max(b.left, room.left), top: Math.max(b.top, room.top), right: Math.min(b.right, room.right), bottom: Math.min(b.bottom, room.bottom) };
      if (seen.right <= seen.left || seen.bottom <= seen.top) continue;
      left = Math.min(left, seen.left); top = Math.min(top, seen.top);
      right = Math.max(right, seen.right); bottom = Math.max(bottom, seen.bottom);
    }
    const x = Math.floor(left), y = Math.floor(top);
    return [x, y, Math.ceil(right) - x, Math.ceil(bottom) - y];
  };
  // A text that a style sheet draws, and one that an SVG takes from another part of the page. What cannot be read exactly leaves the page behind out of the record.
  let unclear = false;
  const drawn = (el, part) => {
    const said = getComputedStyle(el, part).content;
    if (/^(none|normal)$/.test(said)) return "";
    let text = "";
    const rest = said.replace(/url\("(?:\\.|[^"\\])*"\)/g, "").replace(/"((?:\\.|[^"\\])*)"|attr\(([\w-]+)\)/g, (_, held, at) => {
      text += at ? el.getAttribute(at) || "" : held.replace(/\\(?:([0-9a-f]{1,6}) ?|(.))/gi, (_, code, sign) => (code ? String.fromCodePoint(parseInt(code, 16)) : sign));
      return "";
    });
    if (rest.trim()) unclear = true;
    return text;
  };
  const target = (el) => {
    const at = el.getAttribute("href") || el.getAttribute("xlink:href") || "";
    const part = at.startsWith("#") ? document.getElementById(at.slice(1)) : null;
    if (!part) unclear = true;
    return part;
  };
  const texts = new Map();
  const whole = (el) => {
    if (texts.has(el)) return texts.get(el);
    texts.set(el, "");
    const marked = getComputedStyle(el);
    if (marked.display === "list-item" && (/["(]/.test(marked.listStyleType) || /["(]/.test(getComputedStyle(el, "::marker").content))) unclear = true;
    const part = el.localName === "use" ? target(el) : null;
    const inner = [...el.childNodes].map((node) => (node.nodeType === 3 ? node.nodeValue
      : node.nodeType !== 1 || node.matches("script,style,template,noscript,title,desc,defs,symbol") || getComputedStyle(node).display === "none" ? "" : whole(node)));
    const text = drawn(el, "::before") + (part ? whole(part) : "") + inner.join("") + drawn(el, "::after");
    texts.set(el, text);
    return text;
  };
  const titles = (el) => { const part = el.localName === "use" && target(el); return part ? [...part.querySelectorAll("title,desc")].map((at) => at.textContent) : []; };
  const spoken = (el) => [drawn(el, "::before"), drawn(el, "::after"), ...titles(el),
    ...["aria-label", "aria-valuetext", "aria-description", "placeholder", "title", "alt", "label"].map((at) => el.getAttribute(at)),
    el.matches("input[type=button],input[type=submit],input[type=reset]") ? el.value : "",
    (el.getAttribute("aria-labelledby") || "").split(/\s+/).map((id) => document.getElementById(id)?.textContent || "").join(" "),
    el.innerText === undefined ? el.textContent : ""];
  const recorded = (text) => firstChars(hide(text.trim()));
  const onDialog = inside.filter((el) => !el.matches("script,style,template,noscript"))
    .flatMap((el) => [name(el), ...spoken(el).filter((text) => text?.trim()).map(recorded)]);
  const outside = [...document.body.querySelectorAll("*")].filter((el) => !modal.contains(el) && !framed.has(el) && listed(el) && painted(el));
  const behind = outside.map(rowOf);
  // A typed value is personal data: it is compared here and never recorded.
  const plain = (text) => text.replace(/\s+/g, " ").trim().toLowerCase();
  const typed = new Set(inside.filter((el) => el.matches("textarea,input:not([type=checkbox],[type=radio],[type=button],[type=submit],[type=reset],[type=image],[type=hidden])"))
    .flatMap((el) => { const value = plain(recorded(el.value)); return [value, value.replace(/ #\d+$/, "")]; }));
  // The whole text of an element, its drawn parts too, is compared without spaces and hidden signs, and never recorded.
  const solid = (text) => text.replace(/[\s\u00ad\u200b-\u200d\u2060\ufeff]+/g, "").toLowerCase();
  const drawnTexts = new Set(inside.flatMap((el) => [whole(el), ...spoken(el)]).filter(Boolean).map((text) => solid(hide(text))));
  if (unclear) return {};
  const onIt = (at) => { const key = solid(at); return drawnTexts.has(key) || (Array.from(at).length > 29 && [...drawnTexts].some((text) => text.startsWith(key))); };
  const held = behind.map(([at]) => at).filter((at) => typed.has(plain(at)) || onIt(at) || onIt(at.replace(/ #\d+$/, "")));
  return { behind, dialog: modals.map(areaOf), dialogNames: [...new Set([...onDialog, ...held])] };
};
"""


def joined(view_js: str) -> str:
    """The view script with its parts: the page behind a dialog, and SVG paint."""
    from ui_view_svg import SVG_PAINT_JS

    return (BEHIND_JS + view_js).replace("SVG_PAINT_JS", SVG_PAINT_JS)
