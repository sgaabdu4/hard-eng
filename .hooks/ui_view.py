"""The view facts of a capture: for each measured element, its box, whether the window and every clipping box show it whole, and what covers its centre."""

VIEW_RULES = {"covered-text": "Widths", "clipped-menu": "Widths"}
_VIEW_JS = r"""const viewPort = { left: 0, top: 0, right: innerWidth, bottom: innerHeight, by: ["", "", "", ""], of: [null, null, null, null] };
const viewRooms = new Map(), viewInsides = new Map();
const pageBox = (n) => n === document.body || n === document.documentElement;
const holdsFixed = (t) => t.transform !== "none" || t.filter !== "none" || t.perspective !== "none" || /paint|layout|strict|content/.test(t.contain) || /transform|filter|perspective/.test(t.willChange);
const holderOf = (el, s) => {
  if (s.position !== "absolute" && s.position !== "fixed") return el.parentElement;
  let n = el.parentElement;
  while (n && !pageBox(n)) { const t = getComputedStyle(n); if ((s.position === "absolute" && t.position !== "static") || holdsFixed(t)) return n; n = n.parentElement; }
  return null;
};
const roomOf = (el) => {
  if (!viewRooms.has(el)) {
    const s = getComputedStyle(el), holder = holderOf(el, s);
    viewRooms.set(el, holder && !pageBox(holder) ? insideOf(holder) : viewPort);
  }
  return viewRooms.get(el);
};
const insideOf = (n) => {
  if (!viewInsides.has(n)) {
    const room = roomOf(n), s = getComputedStyle(n), cutX = s.overflowX !== "visible", cutY = s.overflowY !== "visible";
    if (!cutX && !cutY) viewInsides.set(n, room);
    else {
      const b = n.getBoundingClientRect(), left = b.left + n.clientLeft, top = b.top + n.clientTop;
      const own = [left, top, left + n.clientWidth, top + n.clientHeight], keep = [room.left, room.top, room.right, room.bottom];
      const by = [...room.by], of = [...room.of], who = name(n);
      [0, 1, 2, 3].forEach((i) => { if (i % 2 ? cutY : cutX) { const tighter = i < 2 ? own[i] > keep[i] : own[i] < keep[i]; if (tighter) { keep[i] = own[i]; by[i] = who; of[i] = n; } } });
      viewInsides.set(n, { left: keep[0], top: keep[1], right: keep[2], bottom: keep[3], by, of });
    }
  }
  return viewInsides.get(n);
};
const pageScroller = document.scrollingElement;
const isInnerScrollBox = (n) => n !== pageScroller && n !== document.documentElement
  && (n !== document.body || getComputedStyle(document.documentElement).overflowY !== "visible");
const stickyScroller = (el) => {
  for (let n = el.parentElement; n && isInnerScrollBox(n); n = n.parentElement) {
    const overflow = getComputedStyle(n).overflowY;
    if (overflow !== "visible" && overflow !== "clip") return n;
  }
  return pageScroller;
};
const scrollerTop = (scroller) => scroller === pageScroller ? 0 : scroller.getBoundingClientRect().top + scroller.clientTop;
const scrollCanClear = (el, scroller, y, edge) => {
  const scrollable = scroller === pageScroller ? pageScrolls() : scrollsY(scroller, getComputedStyle(scroller));
  const distance = y - edge, top = scrollerTop(scroller);
  const remaining = scroller.scrollHeight - scroller.clientHeight - scroller.scrollTop;
  if (!scrollable || edge <= Math.max(0, top) || remaining <= distance) return false;
  for (let n = el; n !== scroller; n = n.parentElement) {
    const s = getComputedStyle(n);
    if (s.position === "fixed") return false;
    if (s.position === "absolute" && scroller !== pageScroller && !scroller.contains(n.offsetParent ?? null)) return false;
    if (s.position === "sticky" && stickyScroller(n) === scroller) {
      if (s.bottom !== "auto") return false;
      if (s.top === "auto") continue;
      const pin = top + parseFloat(s.top) + parseFloat(s.marginTop);
      if (!s.top.endsWith("px") || n.getBoundingClientRect().top <= pin + distance) return false;
    }
  }
  return true;
};
const scrollCanClearFixedBar = (el, y, edge) => {
  for (let n = el.parentElement; n && isInnerScrollBox(n); n = n.parentElement) {
    if (scrollCanClear(el, n, y, edge)) return true;
  }
  return scrollCanClear(el, pageScroller, y, edge);
};
const pointIn = (r, x, y) => x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
const coverExtendsAboveBar = (hit, bar, edge, x, y) => {
  for (let n = hit; n !== bar; n = n.parentElement) {
    const r = n.getBoundingClientRect();
    if (r.top < edge - 1 && pointIn(r, x, y)) return true;
  }
  return false;
};
const bottomBarClearableByScroll = (hit, el, x, y) => {
  for (let n = hit; n && !n.contains(el); n = n.parentElement) {
    const s = getComputedStyle(n);
    if (s.bottom === "auto" || n.matches(CONTROLS) || n.matches("dialog,[role=dialog],:popover-open")) continue;
    const scroller = s.position === "sticky" ? stickyScroller(n)
      : s.position === "fixed" && n instanceof HTMLElement && !n.offsetParent ? pageScroller : null;
    if (!scroller?.contains(el)) continue;
    const r = n.getBoundingClientRect();
    const landmark = n.matches("nav,footer,[role=navigation],[role=contentinfo],[role=toolbar]");
    if (r.width <= r.height || (!landmark && r.width * 2 < scroller.clientWidth)) continue;
    if (Math.abs(r.bottom - scrollerTop(scroller) - scroller.clientHeight) > 1 || !pointIn(r, x, y)) continue;
    if (coverExtendsAboveBar(hit, n, r.top, x, y)) return null;
    const clear = s.position === "fixed" ? scrollCanClearFixedBar(el, y, r.top) : scrollCanClear(el, scroller, y, r.top);
    if (clear) return n;
  }
  return null;
};
const viewHit = (el, x, y) => {
  const hit = document.elementFromPoint(x, y);
  if (!hit || el.contains(hit)) return hit;
  let bar = bottomBarClearableByScroll(hit, el, x, y);
  if (!bar) return hit;
  for (const under of document.elementsFromPoint(x, y)) {
    if (bar.contains(under)) continue;
    if (el.contains(under)) return under;
    bar = bottomBarClearableByScroll(under, el, x, y);
    if (!bar) return under;
  }
  return null;
};
const viewKinds = new Set([...controls, ...texts, ...[...document.querySelectorAll("img,video,canvas,svg")].filter((el) => shownOf(el) && !el.closest('[aria-hidden="true"]') && !el.closest(CONTROLS) && !el.parentElement.closest("svg"))]);
const viewCounts = new Map(), textKinds = new Set(texts);
const viewItems = [];
for (const el of document.body.querySelectorAll("*")) {
  if (!viewKinds.has(el)) continue;
  const key = name(el), index = viewCounts.get(key) || 0;
  viewCounts.set(key, index + 1);
  const b = el.getBoundingClientRect(), room = roomOf(el);
  const edges = [b.left < room.left - 1, b.top < room.top - 1, b.right > room.right + 1, b.bottom > room.bottom + 1];
  const cut = edges.findIndex(Boolean);
  const mark = (getComputedStyle(el).display.startsWith("inline") && el.getClientRects()[0]) || b;
  const x = (mark.left + mark.right) / 2, y = (mark.top + mark.bottom) / 2;
  let cover = null;
  if (x > room.left && x < room.right && y > room.top && y < room.bottom) {
    const hit = textKinds.has(el) ? viewHit(el, x, y) : document.elementFromPoint(x, y);
    cover = !hit ? null : el.contains(hit) ? "" : hit.contains(el) ? null : name(hit);
    let layer = false;
    for (let n = cover ? hit : null; n && !layer && !n.contains(el); n = n.parentElement) {
      const r = n.getBoundingClientRect(), s = getComputedStyle(n);
      layer = pointIn(r, x, y) && (n.matches("img,video,canvas,svg") || painted(n, s) || rgb(s.backgroundColor)[3] >= 0.99);
    }
    if (layer && textKinds.has(el) && getComputedStyle(el).pointerEvents !== "none") found.push({ rule: "covered-text", at: key, by: cover });
  }
  viewItems.push([key, index, Math.round(b.left), Math.round(b.top), Math.round(b.width), Math.round(b.height), cut < 0 ? "" : room.by[cut] || "the window", cover]);
}
const view = { window: [innerWidth, innerHeight], items: viewItems, coverRule: 1 };
const pinned = (el) => { for (let n = el; n && !pageBox(n); n = n.parentElement) if (getComputedStyle(n).position === "fixed") return true; return false; };
for (const menu of document.querySelectorAll("[role=menu],[role=listbox],[popover]")) {
  if (!shownOf(menu) || (menu.matches("[popover]") && !menu.matches(":popover-open"))) continue;
  const b = menu.getBoundingClientRect(), room = roomOf(menu);
  if (b.right <= room.left || b.left >= room.right || b.bottom <= room.top || b.top >= room.bottom) continue;
  const sides = [b.left < room.left - 1, b.top < room.top - 1, b.right > room.right + 1, b.bottom > room.bottom + 1];
  const side = sides.findIndex((cut, i) => cut && (room.of[i] ? /hidden|clip/.test(getComputedStyle(room.of[i])[i % 2 ? "overflowY" : "overflowX"]) : pinned(menu)));
  if (side >= 0) found.push({ rule: "clipped-menu", at: name(menu), by: room.by[side] || "the window" });
}
"""


def view_script() -> str:
    return _VIEW_JS
