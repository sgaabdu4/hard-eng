"""The view facts of a capture: for each measured element, its box, whether the window and every clipping box show it whole, and what covers its centre."""

_VIEW_JS = r"""const viewPort = { left: 0, top: 0, right: innerWidth, bottom: innerHeight, by: ["", "", "", ""] };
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
      const by = [...room.by], who = name(n);
      [0, 1, 2, 3].forEach((i) => { if (i % 2 ? cutY : cutX) { const tighter = i < 2 ? own[i] > keep[i] : own[i] < keep[i]; if (tighter) { keep[i] = own[i]; by[i] = who; } } });
      viewInsides.set(n, { left: keep[0], top: keep[1], right: keep[2], bottom: keep[3], by });
    }
  }
  return viewInsides.get(n);
};
const viewKinds = new Set([...controls, ...texts, ...[...document.querySelectorAll("img,video,canvas,svg")].filter((el) => shownOf(el) && !el.closest('[aria-hidden="true"]') && !el.closest(CONTROLS) && !el.parentElement.closest("svg"))]);
const viewCounts = new Map();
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
    const hit = document.elementFromPoint(x, y);
    cover = !hit ? null : el.contains(hit) ? "" : hit.contains(el) ? null : name(hit);
  }
  viewItems.push([key, index, Math.round(b.left), Math.round(b.top), Math.round(b.width), Math.round(b.height), cut < 0 ? "" : room.by[cut] || "the window", cover]);
}
const view = { window: [innerWidth, innerHeight], items: viewItems };
"""


def view_script() -> str:
    return _VIEW_JS
