"""Page script text for the page fault rules of `browser measure`: heading and action-row gaps, stuck hidden text, long lines, edge text, nested cards and broken images. It reads the shared element pass of ui_shape."""

FAULT_RULES = {
    "heading-gap": "Spacing",
    "action-row-gap": "Spacing",
    "touching-blocks": "Spacing",
    "edge-text": "Spacing",
    "stuck-hidden": "States",
    "broken-image": "States",
    "empty-busy": "States",
    "late-control": "States",
    "changed-heading": "States",
    "long-line": "Craft",
    "nested-card": "No clutter",
    "field-text": "Accessibility",
}
FAULTS_JS = r"""{
const HEADING = "h1,h2,h3,h4,h5,h6,[role=heading]";
const reportAt = (el, finding) => report({ ...finding, element_path: pathOf(el) });
const preview = (el) => info.get(el).s.pointerEvents === "none" || !!el.closest('[aria-hidden="true"],[role=img],[inert]');
const stacked = (el) => !/^(absolute|fixed)$/.test(info.get(el).s.position);
const sibling = (el, step) => { for (let n = el[step]; n; n = n[step]) if (info.has(n)) return stacked(n) ? n : null; return null; };
const textParts = (el) => [...el.querySelectorAll("*")].filter((t) => info.has(t) && hasText(t));
const textNodes = (el) => { const out = [], walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT); for (let n = walker.nextNode(); n; n = walker.nextNode()) out.push(n); return out; };
const ownText = (el) => [...el.childNodes].filter((k) => k.nodeType === 3);
const flowText = (el) => /^(inline-)?(flex|grid)$/.test(info.get(el).s.display) ? ownText(el) : textNodes(el).filter((n) => { for (let p = n.parentElement; p && p !== el; p = p.parentElement) if (!/^(inline|contents)$/.test(getComputedStyle(p).display)) return false; return true; });
const lineBoxes = (nodes) => {
  const rows = [], range = document.createRange();
  for (const n of nodes) {
    if (!n.nodeValue.trim()) continue;
    range.selectNodeContents(n);
    for (const q of range.getClientRects()) {
      if (q.width <= 0.5) continue;
      const row = rows.find((r) => q.top < r.bottom - 1 && q.bottom > r.top + 1);
      if (row) Object.assign(row, { left: Math.min(row.left, q.left), right: Math.max(row.right, q.right), top: Math.min(row.top, q.top), bottom: Math.max(row.bottom, q.bottom) });
      else rows.push({ left: q.left, right: q.right, top: q.top, bottom: q.bottom });
    }
  }
  return rows;
};
const textSize = (el) => { const t = hasText(el) ? el : textParts(el)[0]; return t ? parseFloat(info.get(t).s.fontSize) : 0; };
const largest = (el) => Math.max(0, ...[el, ...textParts(el)].filter((t) => info.has(t) && hasText(t)).map((t) => parseFloat(info.get(t).s.fontSize)));
const grouped = (el, next) => (textParts(el).length >= 2 || lineBoxes(textNodes(el)).length >= 2) && largest(el) >= textSize(next);
for (const h of els) {
  if (!h.matches(HEADING) || !stacked(h) || preview(h)) continue;
  const up = sibling(h, "previousElementSibling"), down = sibling(h, "nextElementSibling");
  if (!up || !down || up.matches(HEADING) || down.matches(HEADING) || !grouped(up, down)) continue;
  const hb = info.get(h).b, above = hb.top - info.get(up).b.bottom, below = info.get(down).b.top - hb.bottom;
  if (above >= -1 && below >= -1 && above <= below + 0.5) report({ rule: "heading-gap", at: gist(h), above: px1(above), below: px1(below) });
}
const block = (SCALE.block || [])[0];
const lastHeading = (el) => { const t = textParts(el).pop(), h = t && t.closest(HEADING); return h && el.contains(h) ? h : null; };
const FIELDS = "input:not([type=button],[type=submit],[type=reset]),select,textarea,[role=textbox],[role=combobox],[role=searchbox]";
const TYPED = "input:not([type=checkbox],[type=radio],[type=range],[type=color],[type=file],[type=image],[type=hidden]),select,textarea";
if (innerWidth < 768) for (const el of els) if (el.matches(FIELDS) && el.matches(TYPED) && !preview(el) && parseFloat(info.get(el).s.fontSize) < 16) report({ rule: "field-text", at: gist(el), px: parseFloat(info.get(el).s.fontSize) });
const nextBlock = (el) => {
  for (let n = el; n.parentElement; n = n.parentElement) {
    for (let k = n.nextElementSibling; k; k = k.nextElementSibling) if (info.has(k)) return stacked(k) ? k : null;
    if (n.parentElement.matches("body,main,[role=main]") || !info.has(n.parentElement) || box.has(n.parentElement) || !stacked(n.parentElement)) return null;
  }
  return null;
};
const actionRow = (el) => !el.matches(FIELDS) && (el.matches(CONTROLS) || ([...el.querySelectorAll(CONTROLS)].some((c) => info.has(c) && !c.matches(FIELDS)) && !hasText(el) && !el.querySelector(HEADING) && textParts(el).every((t) => t.closest(CONTROLS))));
for (const row of els) {
  if (!actionRow(row) || !stacked(row) || preview(row)) continue;
  const up = sibling(row, "previousElementSibling"), down = nextBlock(row);
  const head = up && (up.matches(HEADING) ? up : lastHeading(up));
  if (!head || !down || down.matches(HEADING)) continue;
  const parts = [row, ...row.querySelectorAll(CONTROLS)].filter((c) => info.has(c) && c.matches(CONTROLS));
  const top = Math.min(...parts.map((c) => info.get(c).b.top)), bottom = Math.max(...parts.map((c) => info.get(c).b.bottom));
  const above = top - info.get(head).b.bottom, below = info.get(down).b.top - bottom;
  if (above < -1 || below < -1) continue;
  if (above >= below - 0.5 || (block !== undefined && below < block - 0.5)) report({ rule: "action-row-gap", at: gist(row), above: px1(above), below: px1(below), block: block ?? null });
}
const GROUPS = CONTROLS + ",[role=group],[role=radiogroup],[role=toolbar],[role=tablist],[role=menu],[role=menubar],[role=listbox]";
const drawsSide = (el, side) => {
  const s = info.get(el).s, w = parseFloat(s[`border${side}Width`]) || 0;
  return s.boxShadow !== "none" || /gradient|url\(/.test(s.backgroundImage) || (s.backgroundColor !== "rgba(0, 0, 0, 0)" && opaque(s.backgroundColor)) || (w >= 1 && s[`border${side}Style`] !== "none" && opaque(s[`border${side}Color`]));
};
const TEXT_EDGED = "button,a[href],[role=button],[role=link]";
const generated = (el) => ["::before", "::after"].some((p) => !/^(none|normal)$/.test(getComputedStyle(el, p).content));
const textLines = (el, side) => {
  if (!el.matches(TEXT_EDGED) || drawsSide(el, side) || el.children.length || generated(el)) return null;
  const lines = lineBoxes(ownText(el));
  return lines.length ? lines : null;
};
const hard = (el, side) => el.matches(CONTROLS + ",img,svg,video,canvas,hr") || (box.has(el) && drawsSide(el, side));
const inkEdge = (el, bottom) => {
  let edge = null;
  const side = bottom ? "Bottom" : "Top";
  for (const n of [el, ...el.querySelectorAll("*")]) {
    if (!info.has(n) || preview(n) || (n.closest("svg") !== null && n.tagName !== "svg")) continue;
    const holder = n === el ? null : n.parentElement.closest(CONTROLS);
    if (el.contains(holder) && info.has(holder)) continue;
    const lines = n.matches(CONTROLS) ? textLines(n, side) : null, firm = !!lines || hard(n, side);
    if (!firm && !hasText(n)) continue;
    const v = lines ? (bottom ? Math.max(...lines.map((r) => r.bottom)) : Math.min(...lines.map((r) => r.top))) : bottom ? info.get(n).b.bottom : info.get(n).b.top;
    if (!edge || (bottom ? v > edge.v + 0.5 : v < edge.v - 0.5) || (Math.abs(v - edge.v) <= 0.5 && firm && !edge.firm)) edge = { v, firm, el: n };
  }
  return edge;
};
const touchStep = (el) => { const steps = [...SCALE.spacing, ...SCALE.spacing_em.map((f) => f * parseFloat(info.get(el).s.fontSize))].filter((v) => v > 0); return steps.length ? Math.min(...steps) : 0; };
const square = (el) => cornerPx(info.get(el).s, info.get(el).b).every((k) => k.px === 0);
const bandWide = (el) => info.get(el).b.width >= document.documentElement.clientWidth - 1;
for (const b of els) {
  const a = sibling(b, "previousElementSibling");
  if (!a || !stacked(b) || info.get(b).s.display.startsWith("inline") || info.get(a).s.display.startsWith("inline") || preview(b) || b.parentElement.closest(GROUPS)) continue;
  if (a.matches("label,legend") || b.matches("label,legend") || (a.tagName === b.tagName && a.className === b.className && square(a) && square(b))) continue;
  const ab = info.get(a).b, bb = info.get(b).b;
  if (Math.min(ab.right, bb.right) - Math.max(ab.left, bb.left) <= 1 || bb.top < ab.bottom - 0.5) continue;
  const up = inkEdge(a, true), down = inkEdge(b, false);
  if (!up || !down || !up.firm || !down.firm || (bandWide(up.el) && bandWide(down.el))) continue;
  const ue = info.get(up.el).b, de = info.get(down.el).b;
  if (Math.min(ue.right, de.right) - Math.max(ue.left, de.left) <= 1) continue;
  const gap = down.v - up.v;
  if (gap >= -0.5 && (gap <= 0.5 || gap < touchStep(b) - 0.5)) reportAt(b, { rule: "touching-blocks", at: gist(b), above: gist(a), above_path: pathOf(a), gap: px1(gap) });
}
const measureChars = (SCALE.measure || [])[0] || 80;
const pageWidth = document.documentElement.clientWidth;
for (const el of els) {
  if (preview(el)) continue;
  const own = hasText(el) ? lineBoxes(ownText(el)) : [];
  const side = own.some((r) => Math.abs(r.left) <= 0.5) ? "left" : own.some((r) => Math.abs(r.right - pageWidth) <= 0.5) ? "right" : "";
  if (side) report({ rule: "edge-text", at: gist(el), side });
  if (!el.matches("p,li,dd,blockquote") || el.closest("table,pre,code,nav," + CONTROLS)) continue;
  const flow = flowText(el), rows = lineBoxes(flow);
  const total = rows.reduce((sum, r) => sum + r.right - r.left, 0), chars = flow.map((n) => n.nodeValue).join("").replace(/\s+/g, " ").trim().length;
  if (!total || !chars) continue;
  if (Math.max(...rows.map((r) => r.right - r.left)) * chars / total <= measureChars * 0.85) continue;
  const counts = new Map(), range = document.createRange();
  for (const n of flow) for (let i = 0; i < n.nodeValue.length; i++) {
    range.setStart(n, i);
    range.setEnd(n, i + 1);
    const q = range.getClientRects()[0], row = q && q.width > 0 && rows.find((r) => q.top < r.bottom - 1 && q.bottom > r.top + 1);
    if (row) counts.set(row, (counts.get(row) || 0) + 1);
  }
  const longest = Math.max(0, ...counts.values());
  if (longest > measureChars) reportAt(el, { rule: "long-line", at: gist(el), chars: longest, measure: measureChars });
}
const NOT_CARD = CONTROLS + ",img,svg,video,canvas,picture,pre,code,hr,[role=alert],[role=status]";
const card = memo((el) => {
  const s = info.get(el).s;
  if (el.matches(NOT_CARD) || !(edged(s) || s.boxShadow !== "none") || cornerPx(s, info.get(el).b).every((k) => k.px === 0)) return false;
  const parts = textParts(el).filter((t) => !t.closest(CONTROLS) && !preview(t));
  return parts.length >= 2 || parts.some((t) => t.closest(HEADING));
});
for (const el of els) {
  if (!card(el) || preview(el)) continue;
  let outer = el.parentElement;
  while (outer && !(info.has(outer) && card(outer))) outer = outer.parentElement;
  if (outer) reportAt(el, { rule: "nested-card", at: gist(el), outer: gist(outer) });
}
for (const img of document.images) {
  if (framed.has(img) || !img.checkVisibility()) continue;
  const src = (img.getAttribute("src") || "").trim(), set = (img.getAttribute("srcset") || "").trim();
  const empty = !src && !set && !(img.parentElement && img.parentElement.matches("picture") && img.parentElement.querySelector("source[srcset]"));
  const status = (performance.getEntriesByName(img.currentSrc)[0] || {}).responseStatus || 0;
  const failed = !empty && img.complete && img.naturalWidth === 0 && img.naturalHeight === 0 && (status >= 400 || !/^data:image\/svg|\.svg([?#]|$)/i.test(img.currentSrc || src));
  if (empty || failed) report({ rule: "broken-image", at: firstChars(hide(img.getAttribute("alt") || "img")), why: empty ? "no source" : "load failed" });
}
const main = document.querySelector("main,[role=main]") || document.body;
const named = [];
for (const c of document.querySelectorAll("[aria-controls]")) for (const id of c.getAttribute("aria-controls").split(/\s+/)) { const t = id && document.getElementById(id); if (t) named.push(t); }
const veiled = (el) => el.checkVisibility() && !el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true });
const hiders = new Set();
for (const el of main.querySelectorAll("*")) {
  if (framed.has(el) || !hasText(el) || !veiled(el) || el.closest(CONTROLS + ",nav,dialog,[popover],[role=tooltip],[role=menu],[role=listbox]")) continue;
  const b = el.getBoundingClientRect();
  if (b.width <= 1 || b.height <= 1 || b.bottom <= 0 || b.top >= innerHeight || named.some((t) => t.contains(el))) continue;
  let hider = el;
  while (hider.parentElement && hider.parentElement !== main && veiled(hider.parentElement)) hider = hider.parentElement;
  const twin = hider.parentElement && [...hider.parentElement.children].some((k) => k !== hider && k.tagName === hider.tagName && k.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }));
  if (!twin && !hiders.has(hider)) { hiders.add(hider); report({ rule: "stuck-hidden", at: gist(hider) }); }
}
}
"""


def faults_script() -> str:
    """The page fault rules of a page, after the shared element pass."""
    return FAULTS_JS
