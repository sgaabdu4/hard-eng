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
const CONTROLS = new Set(["BUTTON", "INPUT", "SELECT", "TEXTAREA", "SUMMARY"]);
const inline = (s) => s.display.startsWith("inline");
if (SCALE.spacing.length) {
  const flagSpace = (el, part, value, extra) => {
    const v = Math.abs(value);
    if (v > 0 && !near(SCALE.spacing, v)) report({ rule: "off-scale-space", at: gist(el), part, px: px1(v), ...extra, scale: SCALE.spacing });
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
      SIDE_NAMES.forEach((side, k) => {
        const horizontal = k % 2 === 1;
        const leading = i === 0 && (side === "top" || side === "left");
        const trailing = i === own.length - 1 && (side === "bottom" || side === "right");
        if (leading || trailing || (horizontal && inline(s))) return;
        const v = parseFloat(s["margin" + side[0].toUpperCase() + side.slice(1)]) || 0;
        if (v !== 0 && !autoSide(el, side)) flagSpace(el, "margin", v, { side });
      });
    });
  }
  for (const [el, e] of box) {
    const own = kids.get(el);
    const s = info.get(el).s;
    if (own.length < 2 || CONTROLS.has(el.tagName) || inline(s) || e.b.height < 36) continue;
    let worst = null;
    SIDE_NAMES.forEach((side) => {
      const v = parseFloat(s["padding" + side[0].toUpperCase() + side.slice(1)]) || 0;
      if (v > 0 && !near(SCALE.spacing, v) && (!worst || v > worst.v)) worst = { v, side };
    });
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
    const next = flows && prev && prev.tagName === el.tagName ? lineOf(info.get(prev).b, info.get(el).b) : "";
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
  const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  let n = walker.nextNode();
  for (let i = 0; n && i < 20; i++, n = walker.nextNode()) {
    if (!n.nodeValue.trim()) continue;
    const at = n.parentElement && (info.get(n.parentElement) || { s: getComputedStyle(n.parentElement) }).s;
    if (at && /center|right|end/.test(at.textAlign)) return null;
    const range = document.createRange();
    range.selectNodeContents(n);
    const r = range.getBoundingClientRect();
    return r.width ? r.left - contentLeft(el) : null;
  }
  return null;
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
for (const group of repeated) {
  const bySign = new Map();
  for (const part of group) bySign.set(partSign(part), [...(bySign.get(partSign(part)) || []), part]);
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
