"""Page script text for the chosen-row check: a chosen or hovered list row is filled whole, and no divider line touches its fill."""

import json

ROWS = "li,[role=listitem],[role=option],[role=treeitem]"
MARKED = '[aria-pressed=true],[aria-selected=true],[aria-current]:not([aria-current=false],[aria-current=""])'
CHOSEN_ROW_JS = r"""const ROWS = ROWS_JSON;
const MARKED = MARKED_JSON;
const chosenRows = new Set();
for (const mark of document.querySelectorAll(MARKED)) {
  const row = mark.closest(ROWS);
  if (row && visible(mark)) chosenRows.add(row);
}
const hovered = [...document.querySelectorAll(":hover")].pop();
const hoveredRow = hovered && hovered.closest(ROWS);
if (hoveredRow && visible(hoveredRow)) chosenRows.add(hoveredRow);
const bgOf = (e) => getComputedStyle(e).backgroundColor;
const mates = (a, b, out) => {
  out.push([a, b]);
  for (let i = 0; i < a.children.length; i++) {
    const c = b && b.children[i];
    mates(a.children[i], c && c.tagName === a.children[i].tagName ? c : null, out);
  }
};
const referencesOf = (row) => {
  const refs = [];
  for (const side of ["previousElementSibling", "nextElementSibling"]) {
    let taken = 0;
    for (let n = row[side], steps = 0; n && taken < 2 && steps < 20; n = n[side], steps++) {
      if (n.matches(ROWS) && n.tagName === row.tagName && !chosenRows.has(n) && visible(n)) { refs.push(n); taken++; }
    }
  }
  return refs;
};
const stateFills = (row) => {
  const refs = referencesOf(row);
  const seen = new Map();
  for (const ref of refs) {
    const pairs = [];
    mates(row, ref, pairs);
    for (const [a, b] of pairs) if (b) { if (!seen.has(a)) seen.set(a, []); seen.get(a).push(bgOf(b)); }
  }
  const width = row.getBoundingClientRect().width * LIMITS.row_fill_share;
  return [row, ...row.querySelectorAll("*")].filter((e) => {
    const same = seen.get(e);
    return same && new Set(same).size === 1 && same[0] !== bgOf(e) && opaque(bgOf(e)) && e.closest(ROWS) === row && visible(e) && e.getBoundingClientRect().width >= width;
  });
};
const edgeOf = (r, side) => {
  const s = getComputedStyle(r), w = parseFloat(s["border" + side + "Width"]);
  const b = r.getBoundingClientRect();
  if (!(w > 0) || s["border" + side + "Style"] === "none" || !opaque(s["border" + side + "Color"])) return null;
  return side === "Top" ? { left: b.left, right: b.right, top: b.top, bottom: b.top + w } : { left: b.left, right: b.right, top: b.bottom - w, bottom: b.bottom };
};
const ruleOf = (bar) => bar && bar.matches("hr,[role=separator]") ? edgeOf(bar, "Top") || edgeOf(bar, "Bottom") || (opaque(bgOf(bar)) ? bar.getBoundingClientRect() : null) : null;
const rendered = (row, side) => { let n = row[side]; while (n && getComputedStyle(n).display === "none") n = n[side]; return n; };
const ownControls = new Map();
for (const c of controls) {
  const row = c.closest(ROWS);
  if (!row) continue;
  if (!ownControls.has(row)) ownControls.set(row, []);
  ownControls.get(row).push(c);
}
const within = (f, b) => b.left >= f.left - 1 && b.right <= f.right + 1 && b.top >= f.top - 1 && b.bottom <= f.bottom + 1;
for (const row of chosenRows) {
  const fills = stateFills(row).map((e) => e.getBoundingClientRect());
  if (!fills.length) continue;
  const own = ownControls.get(row) || [];
  const why = [];
  if (!fills.some((f) => own.every((c) => within(f, c.getBoundingClientRect())))) {
    const widest = fills.reduce((a, b) => (b.width > a.width ? b : a));
    why.push("fill misses " + name(own.find((c) => !within(widest, c.getBoundingClientRect()))));
  }
  const before = rendered(row, "previousElementSibling"), after = rendered(row, "nextElementSibling");
  const lines = [edgeOf(row, "Top"), edgeOf(row, "Bottom"), before && edgeOf(before, "Bottom"), after && edgeOf(after, "Top"), ruleOf(before), ruleOf(after)].filter(Boolean);
  if (fills.some((f) => lines.some((l) => l.left < f.right + 1 && f.left < l.right + 1 && l.top <= f.bottom + 1 && f.top <= l.bottom + 1))) why.push("divider touches the fill");
  if (why.length) found.push({ rule: "chosen-row", at: name(row.querySelector(MARKED) || row), why });
}
"""


def chosen_row_script() -> str:
    return CHOSEN_ROW_JS.replace("ROWS_JSON", json.dumps(ROWS)).replace(
        "MARKED_JSON", json.dumps(MARKED)
    )
