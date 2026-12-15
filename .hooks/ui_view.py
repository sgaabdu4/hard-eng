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
const stickyScroller = (el) => {
  for (let n = el.parentElement; n && !pageBox(n); n = n.parentElement) {
    const overflow = getComputedStyle(n).overflowY;
    if (overflow !== "visible" && overflow !== "clip") return n;
  }
  return document.scrollingElement;
};
const scrollsWith = (el, scroller) => {
  for (let n = el; n !== scroller; n = n.parentElement) {
    const s = getComputedStyle(n);
    if (s.position === "fixed" || s.position === "sticky") return false;
    if (s.position === "absolute" && !pageBox(scroller) && !scroller.contains(holderOf(n, s))) return false;
  }
  return true;
};
const bottomBarClearableByScroll = (hit, el, x, y) => {
  for (let n = hit; n && !n.contains(el); n = n.parentElement) {
    const s = getComputedStyle(n);
    if (s.bottom === "auto") continue;
    const scroller = s.position === "sticky" ? stickyScroller(n)
      : s.position === "fixed" && !holderOf(n, s) ? document.scrollingElement : null;
    if (!scroller?.contains(el)) continue;
    const remaining = scroller.scrollHeight - scroller.clientHeight - scroller.scrollTop;
    if (remaining <= 0) continue;
    const top = pageBox(scroller) ? 0 : scroller.getBoundingClientRect().top + scroller.clientTop;
    const r = n.getBoundingClientRect();
    if (Math.abs(r.bottom - top - scroller.clientHeight) > 1 || r.top <= Math.max(0, top)) continue;
    if (x < r.left || x > r.right || y < r.top || y >= r.bottom || y - remaining >= r.top) continue;
    const overflow = getComputedStyle(scroller).overflowY;
    const pageOverflow = overflow === "visible" && pageBox(scroller) ? getComputedStyle(document.body).overflowY : overflow;
    if (pageOverflow === "hidden" || pageOverflow === "clip") continue;
    if (scrollsWith(el, scroller)) return n;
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
    const hit = viewHit(el, x, y);
    cover = !hit ? null : el.contains(hit) ? "" : hit.contains(el) ? null : name(hit);
    let layer = false;
    for (let n = cover ? hit : null; n && !layer && !n.contains(el); n = n.parentElement) {
      const r = n.getBoundingClientRect(), s = getComputedStyle(n);
      layer = x >= r.left && x <= r.right && y >= r.top && y <= r.bottom && (n.matches("img,video,canvas,svg") || painted(n, s) || rgb(s.backgroundColor)[3] >= 0.99);
    }
    if (layer && textKinds.has(el) && getComputedStyle(el).pointerEvents !== "none") found.push({ rule: "covered-text", at: key, by: cover });
  }
  viewItems.push([key, index, Math.round(b.left), Math.round(b.top), Math.round(b.width), Math.round(b.height), cut < 0 ? "" : room.by[cut] || "the window", cover]);
}
const view = { window: [innerWidth, innerHeight], items: viewItems };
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
