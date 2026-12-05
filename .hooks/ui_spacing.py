"""Page script text for the spacing rules of `browser measure`: gaps and padding against the DESIGN.md scale, equal gaps between equal siblings, and repeated parts that drift. It reads the shared element pass of ui_shape."""

import json

SIDES = ("top", "right", "bottom", "left")
SPACING_RULES = {
    "off-scale-space": "Spacing",
    "uneven-gap": "Spacing",
    "part-drift": "Spacing",
}
SPACING_JS = r"""{
const autoSide = (el, side) => String(el.computedStyleMap().get("margin-" + side)) === "auto";
const SIDE_NAMES = SIDES_JSON;
const MARGIN_KEYS = SIDE_NAMES.map((side) => "margin" + side[0].toUpperCase() + side.slice(1));
const PADDING_KEYS = SIDE_NAMES.map((side) => "padding" + side[0].toUpperCase() + side.slice(1));
const CONTROLS = new Set(["BUTTON", "INPUT", "SELECT", "TEXTAREA", "SUMMARY"]);
const inline = (s) => s.display.startsWith("inline");
if (SCALE.spacing.length) {
  const offScale = (v) => v > 0 && !near(SCALE.spacing, v);
  const flagSpace = (el, part, value, extra) => {
    const v = Math.abs(value);
    if (offScale(v)) report({ rule: "off-scale-space", at: gist(el), part, px: px1(v), ...extra, scale: SCALE.spacing });
  };
  for (const [parent, own] of kids) {
    if (own.length < 2) continue;
    const ps = parent === document.body ? getComputedStyle(parent) : info.get(parent).s;
    if (/flex|grid/.test(ps.display)) {
      flagSpace(parent, "gap", parseFloat(ps.rowGap) || 0);
      flagSpace(parent, "gap", parseFloat(ps.columnGap) || 0);
    }
    own.forEach((el, i) => {
      const s = info.get(el).s;
      for (let k = 0; k < 4; k++) {
        const side = SIDE_NAMES[k];
        const leading = i === 0 && (side === "top" || side === "left");
        const trailing = i === own.length - 1 && (side === "bottom" || side === "right");
        if (leading || trailing || (k % 2 === 1 && inline(s))) continue;
        const v = Math.abs(parseFloat(s[MARGIN_KEYS[k]]) || 0);
        if (offScale(v) && !autoSide(el, side)) flagSpace(el, "margin", v, { side });
      }
    });
  }
  for (const [el, e] of box) {
    const own = kids.get(el);
    const s = info.get(el).s;
    if (own.length < 2 || CONTROLS.has(el.tagName) || inline(s) || e.b.height < 36) continue;
    let worst = null;
    for (let k = 0; k < 4; k++) {
      const v = parseFloat(s[PADDING_KEYS[k]]) || 0;
      if (offScale(v) && (!worst || v > worst.v)) worst = { v, side: SIDE_NAMES[k] };
    }
    if (worst) flagSpace(el, "padding", worst.v, { side: worst.side });
  }
}
const lineOf = (a, b) => (b.top >= a.bottom - 0.5 && Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 ? "column" : b.left >= a.right - 0.5 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1 ? "row" : "");
for (const [parent, own] of kids) {
  if (own.length < 3) continue;
  let run = [], axis = "";
  const close = () => {
    if (run.length > 2) {
      const gaps = run.slice(1).map((el, i) => {
        const a = info.get(run[i]).b, b = info.get(el).b;
        return axis === "column" ? b.top - a.bottom : b.left - a.right;
      });
      if (Math.max(...gaps) - Math.min(...gaps) > LIMITS.scale_px && !run.some((el) => SIDE_NAMES.some((side) => autoSide(el, side)))) {
        report({ rule: "uneven-gap", at: gist(run[0]), axis, gaps: gaps.map((g) => Math.round(g)) });
      }
    }
  };
  for (const el of parent.children) {
    if (!info.has(el)) {
      const r = el.getBoundingClientRect();
      if (r.width > 0 && r.height > 0) { close(); run = []; axis = ""; }
      continue;
    }
    const s = info.get(el).s;
    const flows = !inline(s) && s.position !== "absolute" && s.position !== "fixed" && s.float === "none";
    const prev = run[run.length - 1];
    const like = prev && prev.tagName === el.tagName && ["fontSize", "fontWeight"].every((k) => info.get(prev).s[k] === s[k]);
    const next = flows && like ? lineOf(info.get(prev).b, info.get(el).b) : "";
    if (next && (!axis || axis === next)) {
      axis = next;
      run.push(el);
      continue;
    }
    close();
    run = flows ? [el] : [];
    axis = "";
  }
  close();
}
const partSign = (el) => el.tagName + ":" + kids.get(el).map((c) => c.tagName).join(",");
const contentLeft = (el) => { const { s, b } = info.get(el); return b.left + (parseFloat(s.borderLeftWidth) || 0) + (parseFloat(s.paddingLeft) || 0); };
const contentRight = (el) => { const { s, b } = info.get(el); return b.right - (parseFloat(s.borderRightWidth) || 0) - (parseFloat(s.paddingRight) || 0); };
const leftEdgeText = (el) => {
  const t = firstTextOf(el);
  return t && !/center|right|end/.test(t.s.textAlign) ? t.left - contentLeft(el) : null;
};
const dividerOf = (el) => {
  const line = el.querySelector("hr");
  const d = line && line.getBoundingClientRect();
  return d && d.width > 0 ? { left: d.left - contentLeft(el), right: contentRight(el) - d.right } : null;
};
const PART_VALUES = [
  ...SIDE_NAMES.map((side) => ({ what: "padding", side, of: (el) => parseFloat(info.get(el).s["padding" + side[0].toUpperCase() + side.slice(1)]) || 0 })),
  { what: "gap", of: (el) => { const s = info.get(el).s; return /flex|grid/.test(s.display) && kids.get(el).length > 1 ? Math.max(parseFloat(s.rowGap) || 0, parseFloat(s.columnGap) || 0) : null; } },
  { what: "radius", of: (el) => { const e = box.get(el); return e ? Math.max(...e.c.map((k) => k.px)) : null; } },
  { what: "text offset", of: leftEdgeText },
  { what: "divider", side: "left", of: (el) => { const d = dividerOf(el); return d && d.left; } },
  { what: "divider", side: "right", of: (el) => { const d = dividerOf(el); return d && d.right; } },
];
const regionOf = (el) => { const r = el.closest(LANDMARKS); return r ? r.tagName.toLowerCase() : "body"; };
const linesOf = (el) => {
  const t = firstTextOf(el), { s, b } = info.get(el);
  if (!t) return 0;
  const vertical = ["borderTopWidth", "borderBottomWidth", "paddingTop", "paddingBottom"].reduce((sum, k) => sum + (parseFloat(s[k]) || 0), 0);
  return Math.max(1, Math.round((b.height - vertical) / (parseFloat(t.s.lineHeight) || parseFloat(t.s.fontSize) * 1.2)));
};
const seenParts = new Set();
const rounded = (v) => (v === null ? null : Math.round(v));
for (const group of repeated) {
  for (const el of group) {
    if (screenParts.length >= 60 || inline(info.get(el).s)) continue;
    const lead = kids.get(el)[0];
    const part = {
      key: [regionOf(el), el.tagName.toLowerCase() + (el.getAttribute("role") || ""), el.parentElement.tagName.toLowerCase(), lead && !firstTextOf(lead) ? Math.round(info.get(lead).b.width / 4) * 4 : 0, linesOf(el), el.querySelectorAll("a,button,input,select,textarea,[role=button]").length],
      at: gist(el),
      padding: PART_VALUES.slice(0, 4).map((spec) => rounded(spec.of(el))),
      gap: rounded(PART_VALUES[4].of(el)),
      radius: rounded(PART_VALUES[5].of(el)),
      offset: rounded(PART_VALUES[6].of(el)),
    };
    const sign = JSON.stringify([part.key, part.padding, part.gap, part.radius, part.offset]);
    if (!seenParts.has(sign)) { seenParts.add(sign); screenParts.push(part); }
  }
}
for (const group of repeated) {
  const bySign = new Map();
  for (const part of group) if (!inline(info.get(part).s)) bySign.set(partSign(part), [...(bySign.get(partSign(part)) || []), part]);
  for (const parts of bySign.values()) {
    if (parts.length < 2) continue;
    const best = new Map();
    for (const spec of PART_VALUES) {
      const values = parts.map(spec.of).filter((v) => v !== null);
      if (values.length < 2) continue;
      const spread = Math.max(...values) - Math.min(...values);
      if (spread > LIMITS.scale_px && (!best.has(spec.what) || spread > best.get(spec.what).spread)) best.set(spec.what, { spread, side: spec.side, values: values.map((v) => Math.round(v)) });
    }
    for (const [what, hit] of best) report({ rule: "part-drift", at: gist(parts[0]), what, ...(hit.side ? { side: hit.side } : {}), values: hit.values });
  }
}
}
"""


def spacing_script() -> str:
    """The spacing rules of a page, after the shared element pass."""
    return SPACING_JS.replace("SIDES_JSON", json.dumps(SIDES))
