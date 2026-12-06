"""Page script text for the alignment rules of `browser measure`: shared edges, column starts, baselines, list headers, leads, stacked cards, cut labels, the type scale and corner stripes. It reads the shared element pass of ui_shape."""

import json

ALIGNMENT_LIMITS = {
    "edge_min": 0.5,
    "edge_max": 16,
    "column_px": 1,
    "baseline_px": 1,
    "lead_px": 2,
    "lead_max": 96,
    "stripe_px": 3,
    "type_sizes": 9,
    "desktop_px": 1024,
    "card_px": 60,
}
ALIGNMENT_RULES = {
    "near-edge": "Alignment",
    "column-edge": "Alignment",
    "cell-baseline": "Alignment",
    "list-header-edge": "Alignment",
    "leading-align": "Alignment",
    "stacked-card-edges": "Alignment",
    "same-style-facts": "Craft",
    "type-scale": "Craft",
    "corner-stripe": "Craft",
}
ALIGNMENT_JS = r"""{
const AL = ALIGN_JSON;
const round = (v) => Math.round(v);
const cutAlign = (s) => /center|right|end/.test(s.textAlign);
const CELLS = "td,th,[role=cell],[role=gridcell],[role=columnheader],[role=rowheader]";
const CONTROLISH = "button,select,input,[role=button]";
const overlapY = (a, z) => Math.min(a.bottom, z.bottom) - Math.max(a.top, z.top);
const overlapX = (a, z) => Math.min(a.right, z.right) - Math.max(a.left, z.left);
const fonts = new Map();
let canvas = null;
const fontOf = (s) => {
  const font = `${s.fontStyle} ${s.fontWeight} ${s.fontSize} ${s.fontFamily}`;
  if (!fonts.has(font)) {
    canvas = canvas || document.createElement("canvas").getContext("2d");
    canvas.font = font;
    const m = canvas.measureText("Hx");
    fonts.set(font, { ascent: m.fontBoundingBoxAscent, cap: m.actualBoundingBoxAscent });
  }
  return fonts.get(font);
};
const lineHeightOf = (s) => parseFloat(s.lineHeight) || parseFloat(s.fontSize) * 1.2;

const CELL_TAGS = new Set(["TD", "TH"]);
const isCell = (el) => CELL_TAGS.has(el.tagName) || (el.hasAttribute("role") && el.matches(CELLS));
const LIST_TAGS = new Set(["UL", "OL"]);
const cellOf = new Map(), nest = new Map();
for (const el of els) {
  const p = el.parentElement;
  cellOf.set(el, isCell(el) ? el : (p && cellOf.get(p)) || null);
  const up = (p && nest.get(p)) || 0;
  const li = Math.min(7, (up & 7) + (el.tagName === "LI" ? 1 : 0));
  const lists = Math.min(7, ((up >> 3) & 7) + (LIST_TAGS.has(el.tagName) ? 1 : 0));
  const tree = up >> 6 || (el.hasAttribute("aria-level") || el.getAttribute("role") === "tree" ? 1 : 0);
  nest.set(el, li | (lists << 3) | (tree << 6));
}
const nested = (el) => { const n = nest.get(el); return (n & 7) > 1 || ((n >> 3) & 7) > 1 || n >> 6 > 0; };
const inlineOf = (el) => !!info.get(el) && info.get(el).s.display === "inline";
const blockOf = (el) => { let p = el; while (p && inlineOf(p)) p = p.parentElement; return p; };
const startsItsBlock = (el) => {
  const cell = cellOf.get(el);
  const owner = cell && cell !== el ? cell : inlineOf(el) ? blockOf(el.parentElement || el) : null;
  if (!owner || owner === document.body || !info.has(owner)) return true;
  const first = firstTextOf(owner), mine = firstTextOf(el);
  return !!first && !!mine && first.el === mine.el;
};
const CENTRE = /center/;
const centresKids = (s) => {
  const d = s.display;
  if (/grid/.test(d)) return CENTRE.test(s.justifyItems) || CENTRE.test(s.justifyContent);
  return /flex/.test(d) && CENTRE.test(s.flexDirection.startsWith("row") ? s.justifyContent : s.alignItems);
};
const middleOf = (el, r) => {
  const { s, b } = info.get(el);
  const left = b.left + (parseFloat(s.borderLeftWidth) || 0) + (parseFloat(s.paddingLeft) || 0);
  const right = b.right - (parseFloat(s.borderRightWidth) || 0) - (parseFloat(s.paddingRight) || 0);
  return Math.abs(r.left + r.right - left - right) <= 2;
};
const centredItem = (h, t) => {
  let p = h.parentElement;
  while (p && !info.has(p)) p = p.parentElement;
  if (!p) return false;
  const ps = info.get(p).s, d = ps.display, grid = /grid/.test(d);
  if (!grid && !/flex/.test(d)) return false;
  const hs = info.get(h).s;
  if (!(grid ? CENTRE.test(ps.justifyContent) || CENTRE.test(hs.justifySelf === "auto" ? ps.justifyItems : hs.justifySelf) : ps.flexDirection.startsWith("row") ? CENTRE.test(ps.justifyContent) : CENTRE.test(hs.alignSelf === "auto" ? ps.alignItems : hs.alignSelf))) {
    const ml = parseFloat(hs.marginLeft) || 0;
    if (ml <= AL.edge_min || Math.abs(ml - (parseFloat(hs.marginRight) || 0)) > AL.edge_min || !autoSide(h, "left") || !autoSide(h, "right")) return false;
  }
  const r = t || firstTextOf(h);
  return !!r && middleOf(p, r);
};
const centredIn = (owner, t) => {
  if (centresKids(t.s) && middleOf(t.el, t)) return true;
  for (let h = t.el; h && h !== owner; h = h.parentElement) if (info.has(h) && centredItem(h, t)) return true;
  return false;
};
const centredText = (el) => {
  const r = centresKids(info.get(el).s) && firstTextOf(el);
  if (r && middleOf(el, r)) return true;
  for (let h = el; h; h = h.parentElement) {
    if (!info.has(h)) continue;
    if (centredItem(h, null)) return true;
    if (!inlineOf(h)) return false;
  }
  return false;
};
const FIELDS = new Set(["INPUT", "SELECT", "TEXTAREA"]);
const FLOWS = new Set(["block", "table-cell", "list-item"]);
const textStart = (el, s, b) => {
  if (!FLOWS.has(s.display) || s.direction !== "ltr" || s.float !== "none" || s.listStylePosition === "inside") return firstTextOf(el);
  const top = b.top + (parseFloat(s.borderTopWidth) || 0) + (parseFloat(s.paddingTop) || 0);
  const left = b.left + (parseFloat(s.borderLeftWidth) || 0) + (parseFloat(s.paddingLeft) || 0) + (parseFloat(s.textIndent) || 0);
  return { left, right: b.right - (parseFloat(s.borderRightWidth) || 0) - (parseFloat(s.paddingRight) || 0), top, bottom: top + Math.min(lineHeightOf(s), b.height) };
};
const itemsIn = new Map();
const addItem = (c, item) => { if (!itemsIn.has(c)) itemsIn.set(c, []); itemsIn.get(c).push(item); };
const widthOf = (c) => (info.get(c) || { b: { width: innerWidth } }).b.width;
for (const el of els) {
  const { s, b } = info.get(el);
  if (s.position === "absolute" || s.position === "fixed") continue;
  const c = cont.get(el);
  const blockButton = !box.has(el) && (el.tagName === "BUTTON" || el.getAttribute("role") === "button") && b.width >= widthOf(c) / 2;
  const isBox = box.has(el) || blockButton;
  const t = !isBox && hasText(el) && !cutAlign(s) ? textStart(el, s, b) : null;
  if (!isBox && !t) continue;
  if (nested(el)) continue;
  if (t) {
    if (!startsItsBlock(el)) continue;
    addItem(c, { el, kind: "text", left: t.left, right: t.right, top: t.top, bottom: t.bottom });
    continue;
  }
  const field = FIELDS.has(el.tagName) ? b.left + (parseFloat(s.borderLeftWidth) || 0) + (parseFloat(s.paddingLeft) || 0) : null;
  addItem(c, { el, kind: "box", left: b.left, right: b.right, top: b.top, bottom: b.bottom, field, first: field === null ? firstTextOf(el) : null });
}
const edgePairs = (entries, group) => {
  entries.sort((a, z) => a.v - z.v);
  let last = null, rep = null;
  for (const entry of entries) {
    if (last === null || entry.v - last >= AL.edge_min) {
      if (rep !== null) {
        const gap = entry.v - rep.v;
        if (gap >= AL.edge_min && gap <= AL.edge_max) report({ rule: "near-edge", group, edges: [round(rep.v), round(entry.v)], at: gist(entry.el) });
      }
      rep = entry;
    }
    last = entry.v;
  }
};
for (const items of itemsIn.values()) {
  if (items.length < 2) continue;
  items.sort((a, z) => a.left - z.left);
  const starts = items.filter((it, i) => {
    for (let j = 0; j < i; j++) if (items[j].right <= it.left && overlapY(items[j], it) > 0.5) return false;
    return true;
  });
  const lefts = [], inners = [];
  for (const it of starts) {
    if (it.kind === "text") {
      if (!centredText(it.el)) lefts.push({ v: it.left, el: it.el });
      continue;
    }
    lefts.push({ v: it.left, el: it.el });
    const v = it.field !== null ? it.field : it.first && !cutAlign(it.first.s) && !centredIn(it.el, it.first) ? it.first.left : null;
    if (v !== null) inners.push({ v, el: it.el });
  }
  edgePairs(lefts, "box");
  edgePairs(inners, "text");
}

const tables = [...document.querySelectorAll("table,[role=grid]")].filter((t) => info.has(t));
for (const table of tables) {
  const rows = [...table.querySelectorAll("tr,[role=row]")].filter((r) => info.has(r) && r.closest("table,[role=grid]") === table);
  const columns = new Map();
  for (const row of rows) {
    const cells = [...row.children].filter((c) => info.has(c) && c.matches(CELLS));
    const baselines = [];
    cells.forEach((cell, i) => {
      const t = firstTextOf(cell);
      if (!t) return;
      const align = cutAlign(t.s) ? (/center/.test(t.s.textAlign) ? "center" : "end") : "start";
      if (align !== "center") {
        if (!columns.has(i + 1)) columns.set(i + 1, []);
        columns.get(i + 1).push({ cell, t, align, v: align === "end" ? t.right : t.left });
      }
      if (!t.el.closest(CONTROLISH)) baselines.push(t.top + fontOf(t.s).ascent);
    });
    if (baselines.length > 1) {
      const off = Math.max(...baselines) - Math.min(...baselines);
      if (off > AL.baseline_px) report({ rule: "cell-baseline", at: gist(row), off: Math.round(off * 10) / 10 });
    }
  }
  const offColumn = (entries) => new Set(entries.map((e) => e.align)).size > 1 || Math.max(...entries.map((e) => e.v)) - Math.min(...entries.map((e) => e.v)) > AL.column_px;
  for (const [column, all] of columns) {
    if (!offColumn(all)) continue;
    const entries = all.filter((e) => !centredIn(e.cell, e.t));
    if (!entries.length || !offColumn(entries)) continue;
    const edges = [...new Set(entries.map((e) => round(e.v)))].sort((a, z) => a - z);
    report({ rule: "column-edge", at: gist(entries[0].cell), column, edges });
  }
}

const sameLine = (list) => list.every((it) => overlapY(it.t, list[0].t) > 0);
const headerOf = (h) => {
  const all = (kids.get(h) || []).map((c) => ({ c, t: firstTextOf(c) })).filter((it) => it.t && !it.t.el.closest(CONTROLISH));
  if (all.some((it) => it.t.el.closest("h1,h2,h3,h4,h5,h6,[role=heading]"))) return null;
  const plain = all.filter((it) => !it.t.el.closest("a[href],[role=link]"));
  const items = plain.length && plain.length < all.length ? plain : all;
  return items.length > 1 && sameLine(items) ? items : null;
};
const END = /right|end/;
const sign = (el) => el.tagName + ":" + kids.get(el).map((c) => c.tagName).join(",");
for (const group of repeated) {
  const list = group[0].parentElement;
  if (!list || group[0].closest("table,[role=grid]")) continue;
  const around = kids.get(list.parentElement || document.body) || [];
  const index = around.indexOf(list);
  const before = index > 0 ? around[index - 1] : null;
  const first = (kids.get(list) || [])[0];
  let items = before && headerOf(before), rows = group;
  if (!items && first && first !== group[0]) items = headerOf(first);
  if (!items && group.length > 2 && sign(group[0]) !== sign(group[1])) { items = headerOf(group[0]); rows = group.slice(1); }
  if (!items) continue;
  for (const { c, t } of items) {
    const match = kids.get(rows[0]).find((rc) => info.get(rc).b.left <= t.left + AL.edge_min && info.get(rc).b.right > t.left + AL.edge_min);
    const text = match && firstTextOf(match);
    if (!text || text.el.closest(CONTROLISH)) continue;
    const end = END.test(t.s.textAlign) && END.test(text.s.textAlign);
    const head = end ? t.right : t.left;
    if (Math.abs(head - (end ? text.right : text.left)) <= LIMITS.scale_px) continue;
    const row = end ? text.right : centredIn(match, text) ? info.get(match).b.left : text.left;
    if (Math.abs(head - row) > LIMITS.scale_px) report({ rule: "list-header-edge", at: gist(c), header: round(head), row: round(row) });
  }
}

const MEDIA = new Set(["IMG", "SVG", "VIDEO", "CANVAS", "PICTURE"]);
for (const [parent, own] of kids) {
  if (own.length < 2 || parent === document.body) continue;
  const ps = info.get(parent).s;
  if (!/flex/.test(ps.display) || !ps.flexDirection.startsWith("row")) continue;
  const lead = own[0], block = own[1];
  const lb = info.get(lead).b, bb = info.get(block).b;
  const isMedia = MEDIA.has(lead.tagName.toUpperCase()) || lead.getAttribute("role") === "img" || (box.has(lead) && !firstTextOf(lead));
  if (!isMedia || lb.width > AL.lead_max || lb.height > AL.lead_max) continue;
  const t = firstTextOf(block);
  if (!t) continue;
  const lh = lineHeightOf(t.s);
  if (bb.height < lh * 1.8) continue;
  const font = fontOf(t.s);
  const lineTop = t.top - (lh - (t.bottom - t.top)) / 2;
  const reach = [lineTop, t.top + font.ascent - font.cap];
  const centre = (lb.top + lb.bottom) / 2;
  const meets = reach.some((y) => Math.abs(lb.top - y) <= AL.lead_px)
    || Math.abs(centre - (lineTop + lh / 2)) <= AL.lead_px
    || Math.abs(centre - (bb.top + bb.bottom) / 2) <= AL.lead_px
    || Math.abs(lb.bottom - (t.top + font.ascent)) <= AL.lead_px;
  if (!meets) report({ rule: "leading-align", at: gist(block), lead: gist(lead), top: round(lb.top - lineTop) });
}

if (innerWidth >= AL.desktop_px) {
  for (const el of els) {
    const s = info.get(el).s;
    if (s.textOverflow !== "ellipsis" || el.scrollWidth <= el.clientWidth + 1) continue;
    if (el.closest("nav,aside,[role=navigation]") && el.closest("a,button,[role=button],[role=link],[role=tab],[role=menuitem]")) report({ rule: "cut-label", at: gist(el) });
  }
}

const sizes = new Set();
for (const el of els) if (hasText(el) && visible(el)) sizes.add(px1(parseFloat(info.get(el).s.fontSize)));
if (sizes.size >= AL.type_sizes) report({ rule: "type-scale", count: sizes.size, sizes: [...sizes].sort((a, z) => a - z) });

const SIDE_KEYS = ["Top", "Right", "Bottom", "Left"];
for (const [el, e] of box) {
  if (e.c === SQUARE) continue;
  const s = info.get(el).s;
  const widths = SIDE_KEYS.map((side) => (s["border" + side + "Style"] === "none" ? 0 : parseFloat(s["border" + side + "Width"]) || 0));
  const thick = widths.filter((w) => w >= AL.stripe_px);
  const radius = Math.max(...e.c.map((k) => k.px));
  if (thick.length === 1 && widths.filter((w) => w < LIMITS.scale_px).length === 3 && radius > 0) {
    report({ rule: "corner-stripe", at: gist(el), side: SIDE_KEYS[widths.indexOf(thick[0])].toLowerCase(), width: round(thick[0]), radius });
  }
}

const PAGE_MARKS = "nav,aside,main,[role=banner],[role=contentinfo],[role=navigation],[role=complementary],[role=main]";
const pageMark = (el) => el.matches(PAGE_MARKS) || ((el.tagName === "HEADER" || el.tagName === "FOOTER") && !el.parentElement.closest("article,aside,main,nav,section"));
const cardsIn = new Map();
for (const [el, e] of box) {
  if (e.b.height < AL.card_px) continue;
  const s = info.get(el).s;
  if (s.display.startsWith("inline") || FIELDS.has(el.tagName) || el.tagName === "BUTTON") continue;
  const up = el.parentElement && info.get(el.parentElement);
  if (!edged(s) && !(opaque(s.backgroundColor) && (!up || s.backgroundColor !== up.s.backgroundColor))) continue;
  if (pageMark(el)) continue;
  const c = cont.get(el);
  if (!cardsIn.has(c)) cardsIn.set(c, []);
  cardsIn.get(c).push({ el, ...e.b.toJSON() });
}
for (const cards of cardsIn.values()) {
  if (cards.length < 2 || cards.length > 200) continue;
  const alone = cards.filter((a) => !cards.some((z) => z !== a && overlapY(a, z) > LIMITS.scale_px)).sort((a, z) => a.top - z.top);
  for (let i = 1; i < alone.length; i++) {
    const a = alone[i - 1], z = alone[i];
    if (overlapX(a, z) <= LIMITS.scale_px) continue;
    const left = Math.abs(a.left - z.left), right = Math.abs(a.right - z.right);
    if (left > LIMITS.scale_px || right > LIMITS.scale_px) report({ rule: "stacked-card-edges", at: gist(z.el), above: gist(a.el), left: round(left), right: round(right) });
  }
}

const owned = new Set(repeated.flat());
const ownerOf = new Map();
for (const el of els) {
  const p = el.parentElement;
  ownerOf.set(el, owned.has(el) || cellOf.get(el) === el ? el : (p && ownerOf.get(p)) || null);
}
const leaves = new Map();
for (const el of els) {
  const owner = ownerOf.get(el);
  if (!owner || !hasText(el) || !visible(el)) continue;
  const { s, b } = info.get(el);
  const t = firstTextOf(el);
  const pad = (parseFloat(s.paddingTop) || 0) + (parseFloat(s.paddingBottom) || 0);
  if (!t || b.height > lineHeightOf(s) * 1.5 + pad) continue;
  if (!leaves.has(owner)) leaves.set(owner, []);
  leaves.get(owner).push({ el, s, t });
}
for (const [owner, list] of leaves) {
  for (let i = 1; i < list.length; i++) {
    const a = list[i - 1], z = list[i];
    const stacked = z.t.top >= a.t.bottom - LIMITS.scale_px && overlapX(a.t, z.t) > 0;
    if (stacked && ["fontSize", "fontWeight", "color"].every((k) => a.s[k] === z.s[k])) {
      report({ rule: "same-style-facts", at: gist(owner), size: round(parseFloat(z.s.fontSize)), weight: Number(z.s.fontWeight), color: z.s.color });
      break;
    }
  }
}
}
"""


def alignment_script() -> str:
    """The alignment rules of a page, after the shared element pass."""
    return ALIGNMENT_JS.replace("ALIGN_JSON", json.dumps(ALIGNMENT_LIMITS))
