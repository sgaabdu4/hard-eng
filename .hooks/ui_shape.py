"""Page script text for the geometry rules of `browser measure`: one pass over the shown elements, then the shape rules that read it."""

import json

from ui_alignment import ALIGNMENT_RULES, alignment_script
from ui_motion import MOTION_RULES, motion_script
from ui_spacing import SPACING_RULES, spacing_script
from ui_sprawl import SPRAWL_RULES, sprawl_script

GEOMETRY_LIMITS = {"radius_mix": 3, "scale_px": 1}
GEOMETRY_RULES = (
    {
        "off-scale-radius": "Design system",
        "nested-radius": "Design system",
        "radius-mix": "Design system",
    }
    | SPACING_RULES
    | ALIGNMENT_RULES
    | MOTION_RULES
    | SPRAWL_RULES
)
MEMO_JS = r"""const memo = (f) => { const m = new Map(); return (el) => { if (!m.has(el)) m.set(el, f(el)); return m.get(el); }; };
const decorated = memo(DECORATED_JSFN);
const shownOf = memo(shown);
const visible = (el) => !decorated(el) && shownOf(el);
const tapBox = (el) => {
  const b = el.getBoundingClientRect();
  let width = b.width, height = b.height;
  for (const p of ["::after", "::before"]) {
    const s = getComputedStyle(el, p);
    if (s.content === "none" || s.position !== "absolute" || s.pointerEvents === "none") continue;
    width = Math.max(width, parseFloat(s.width) || 0);
    height = Math.max(height, parseFloat(s.height) || 0);
  }
  return { width, height };
};"""
BASE_JS = r"""const SCALE = SCALE_JSON;
const els = [...document.body.querySelectorAll("*")].filter(shownOf);
const info = new Map();
for (const el of els) info.set(el, { s: getComputedStyle(el), b: el.getBoundingClientRect() });
const px1 = (v) => Math.round(v * 10) / 10;
const gist = (el) => {
  const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  let n = walker.nextNode();
  for (let i = 0; n && i < 20; i++, n = walker.nextNode()) {
    const t = n.nodeValue.trim();
    if (t) return hide(t.replace(/\s+/g, " ")).slice(0, 30);
  }
  return el.tagName.toLowerCase();
};
const near = (list, v) => list.some((x) => Math.abs(x - v) <= LIMITS.scale_px);
const edged = (s) => ["Top", "Right", "Bottom", "Left"].some((side) => s["border" + side + "Width"] !== "0px" && s["border" + side + "Style"] !== "none" && parseFloat(s["border" + side + "Width"]) >= 1 && opaque(s["border" + side + "Color"]));
const painted = (el, s) => {
  if (s.boxShadow !== "none" || /gradient/.test(s.backgroundImage) || edged(s)) return true;
  if (s.backgroundColor === "rgba(0, 0, 0, 0)" || !opaque(s.backgroundColor)) return false;
  const up = el.parentElement && (info.get(el.parentElement) || { s: getComputedStyle(el.parentElement) }).s;
  return !up || s.backgroundColor !== up.backgroundColor;
};
const SQUARE = Object.freeze([0, 0, 0, 0].map(() => Object.freeze({ px: 0, clamped: false })));
const cornerPx = (s, b) => {
  if (s.borderTopLeftRadius === "0px" && s.borderTopRightRadius === "0px" && s.borderBottomRightRadius === "0px" && s.borderBottomLeftRadius === "0px") return SQUARE;
  const small = Math.min(b.width, b.height), half = small / 2;
  return ["TopLeft", "TopRight", "BottomRight", "BottomLeft"].map((corner) => {
    const first = s["border" + corner + "Radius"].split(" ")[0];
    const declared = first.endsWith("%") ? small * parseFloat(first) / 100 : parseFloat(first) || 0;
    return { px: px1(Math.min(declared, half)), clamped: declared > 0 && declared >= half };
  });
};
const box = new Map(), anc = new Map(), shapes = [], seenShapes = new Set(), screenParts = [];
let emptyShare = null;
for (const el of els) {
  const { s, b } = info.get(el);
  const parent = el.parentElement;
  const up = parent && (box.has(parent) ? parent : anc.get(parent));
  if (up) anc.set(el, up);
  if (!painted(el, s)) continue;
  const c = cornerPx(s, b);
  box.set(el, { b, c });
  const key = `${Math.round(b.width)}x${Math.round(b.height)}:${c.map((k) => k.px)}`;
  if (!seenShapes.has(key)) { seenShapes.add(key); shapes.push({ at: gist(el), w: Math.round(b.width), h: Math.round(b.height), corners: c.map((k) => k.px) }); }
}
const NONE = [];
const kids = new Map();
for (const el of [document.body, ...els]) kids.set(el, el.childElementCount ? [...el.children].filter((c) => info.has(c)) : NONE);
const repeated = [];
for (const [parent, own] of kids) {
  const bySign = new Map();
  for (const c of own) {
    if (!box.has(c) && kids.get(c).length < 2) continue;
    bySign.set(c.tagName, [...(bySign.get(c.tagName) || []), c]);
  }
  for (const group of bySign.values()) if (group.length > 1) repeated.push(group);
}
const firstTextOf = memo((el) => {
  const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  let n = walker.nextNode();
  for (let i = 0; n && i < 20; i++, n = walker.nextNode()) {
    const at = n.nodeValue.trim() && n.parentElement && info.get(n.parentElement);
    if (!at) continue;
    const range = document.createRange();
    range.selectNodeContents(n);
    const r = [...range.getClientRects()].find((q) => q.width > 0);
    if (r) return { left: r.left, right: r.right, top: r.top, bottom: r.bottom, s: at.s, el: n.parentElement };
  }
  return null;
});
const autoSide = (el, side) => String(el.computedStyleMap().get("margin-" + side)) === "auto";
const hasText = memo((el) => { for (const n of el.childNodes) if (n.nodeType === 3 && n.nodeValue.trim()) return true; return false; });
const LANDMARKS = "main,nav,aside,header,footer,[role=main],[role=navigation],[role=region]";
const cont = new Map();
for (const el of els) {
  const p = el.parentElement;
  cont.set(el, !p || p === document.body ? document.body : box.has(p) || p.matches(LANDMARKS) ? p : cont.get(p) || document.body);
}
const once = new Set();
const report = (item) => {
  const key = JSON.stringify(item);
  if (!once.has(key)) { once.add(key); found.push(item); }
};
"""
SHAPE_JS = r"""if (SCALE.rounded.length) {
  for (const [el, e] of box) {
    const off = e.c.filter((k) => k.px > 0 && !k.clamped && !near(SCALE.rounded, k.px));
    if (off.length) report({ rule: "off-scale-radius", at: gist(el), px: Math.max(...off.map((k) => k.px)), scale: SCALE.rounded });
  }
}
const CORNER_SIDES = [["left", "top"], ["right", "top"], ["right", "bottom"], ["left", "bottom"]];
const inset = (side, c, p) => (side === "left" ? c.left - p.left : side === "right" ? p.right - c.right : side === "top" ? c.top - p.top : p.bottom - c.bottom);
for (const [el, e] of box) {
  const outer = anc.get(el) && box.get(anc.get(el));
  if (!outer) continue;
  let worst = null;
  CORNER_SIDES.forEach(([x, y], i) => {
    const r = e.c[i], R = outer.c[i].px;
    if (r.clamped || r.px <= 0 || R <= 0) return;
    const ix = inset(x, e.b, outer.b), iy = inset(y, e.b, outer.b);
    if (ix < 0 || iy < 0 || ix >= R || iy >= R) return;
    const over = r.px - (R - Math.min(ix, iy)) - LIMITS.scale_px;
    if (over > 0 && (!worst || over > worst.over)) worst = { over, px: r.px, outer: R, inset: Math.round(Math.min(ix, iy)) };
  });
  if (worst) report({ rule: "nested-radius", at: gist(el), px: worst.px, outer: worst.outer, inset: worst.inset });
}
const radiiIn = new Map();
for (let i = els.length - 1; i >= 0; i--) {
  const el = els[i], e = box.get(el);
  let set = radiiIn.get(el);
  if (e) {
    set = set || new Set();
    for (const k of e.c) if (k.px > 0 && !k.clamped) set.add(k.px);
  }
  if (!set || !set.size) continue;
  radiiIn.set(el, set);
  const p = el.parentElement;
  if (!p) continue;
  if (!radiiIn.has(p)) radiiIn.set(p, new Set());
  for (const v of set) radiiIn.get(p).add(v);
}
for (const group of repeated) {
  for (const part of group) {
    const set = radiiIn.get(part);
    if (set && set.size > LIMITS.radius_mix) report({ rule: "radius-mix", at: gist(part), radii: [...set].sort((a, z) => a - z) });
  }
}
"""


def geometry_script(scale: dict[str, list[float]]) -> str:
    """The geometry rules of a page: the shared element pass, then each rule family."""
    wanted = {
        group: scale.get(group, [])
        for group in ("spacing", "rounded", "spacing_em", "spacing_unit")
    }
    return (
        BASE_JS.replace("SCALE_JSON", json.dumps(wanted))
        + SHAPE_JS
        + spacing_script()
        + alignment_script()
        + motion_script()
        + sprawl_script()
    )
