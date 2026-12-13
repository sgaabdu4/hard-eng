"""Page script text for the motion and shift rules of `browser measure` and the share of empty space on the first screen. It reads the shared element pass of ui_shape; a frame box (a frame the page cannot read, or capture's holder for it) runs its own motion, so it is not judged."""

import json

MOTION_LIMITS = {"max_ms": 500, "cell_px": 32, "min_region_px": 64, "press_px": 4}
MOTION_RULES = {
    "motion-limits": "Design system",
    "motion-guard": "Design system",
    "enter-motion": "Design system",
    "pressed-shift": "States",
    "hidden-size": "States",
}
MOTION_JS = r"""{
const MO = MOTION_JSON;
const LAYOUT = /^(width|height|top|left|right|bottom|margin|padding|min-|max-)/;
const ENTERS = "[role=dialog],[role=alertdialog],[role=menu],[role=tooltip],[role=alert],[role=status],[popover],dialog";
const seconds = (v) => (v.endsWith("ms") ? parseFloat(v) : parseFloat(v) * 1000);
const frameProps = new Map();
let unreadSheets = false;
const applies = (media) => !media || !media.mediaText || matchMedia(media.mediaText).matches;
const readSheet = (sheet) => { try { readFrames(sheet.cssRules); } catch { unreadSheets = true; } };
const readFrames = (rules) => {
  for (const r of rules) {
    if (r instanceof CSSKeyframesRule) frameProps.set(r.name, new Set([...r.cssRules].flatMap((k) => [...k.style])));
    else if (r.styleSheet) { if (applies(r.media)) readSheet(r.styleSheet); }
    else if (r.cssRules && applies(r.media) && !(r instanceof CSSSupportsRule && !CSS.supports(r.conditionText))) readFrames(r.cssRules);
  }
};
for (const sheet of [...document.styleSheets, ...(document.adoptedStyleSheets || [])]) if (!sheet.disabled && applies(sheet.media)) readSheet(sheet);
const listOf = (v) => v.match(/[a-z-]+(?:\([^)]*\))?/g) || [];
const META_KEY = new Set(["offset", "computedOffset", "easing", "composite"]);
const UPPER = /[A-Z]/g;
const CB_CONTAIN = /layout|paint|strict|content/;
const CB_WILL = /\b(transform|translate|scale|rotate|filter|perspective|backdrop-filter)\b/;
const FULL_CLIP = /inset\(\s*(50|100)%|circle\(\s*0|polygon\(\s*(?:0(?:px|%|em|rem)?\s+0(?:px|%|em|rem)?(?:\s*,\s*)?)+\)/;
const INSET_CLIP = /^inset\(\s*([^)]+?)(?:\s+round\b[^)]*)?\)$/;
const WS = /\s+/;
const NEG_NUM = /-\d/;
const clipBox = (up, ub, cp) => {
  const m = INSET_CLIP.exec(cp);
  if (!m) return NEG_NUM.test(cp) ? null : ub;
  const [rt, rr = rt, rb = rt, rl = rr] = m[1].trim().split(WS);
  const sx = up.offsetWidth > 0 ? ub.width / up.offsetWidth : 1;
  const sy = up.offsetHeight > 0 ? ub.height / up.offsetHeight : 1;
  const val = (p, span, scale) => (p.endsWith("%") ? parseFloat(p) * span / 100 : parseFloat(p) * scale);
  const [t, r, b, l] = [val(rt, ub.height, sy), val(rr, ub.width, sx), val(rb, ub.height, sy), val(rl, ub.width, sx)];
  return { left: ub.left + l, right: ub.right - r, top: ub.top + t, bottom: ub.bottom - b, width: ub.width - l - r, height: ub.height - t - b };
};
const kebab = (k) => k.replace(UPPER, (m) => "-" + m.toLowerCase());
const animProps = (el, name) => {
  if (unreadSheets) {
    const seen = new Set();
    for (const a of el.getAnimations()) {
      if (a.animationName !== name || !a.effect || !a.effect.getKeyframes) continue;
      for (const f of a.effect.getKeyframes()) for (const k of Object.keys(f)) if (!META_KEY.has(k)) seen.add(kebab(k));
    }
    return seen.size ? seen : (frameProps.get(name) || seen);
  }
  return frameProps.get(name) || new Set();
};
const discloses = (el) => !!el.closest("details") || (!!el.id && !!document.querySelector(`[aria-expanded][aria-controls~="${CSS.escape(el.id)}"]`));
const layoutMove = (el, property, ms, bar) => { if (LAYOUT.test(property) && !(property === "height" && discloses(el)) && !el.closest(bar)) report({ rule: "motion-limits", at: gist(el), why: property, ms }); };
let moves = false;
for (const el of els) {
  if (frameBox(el)) continue;
  const s = info.get(el).s;
  if (s.animationName !== "none") {
    const durations = s.animationDuration.split(",").map((d) => seconds(d.trim()));
    const counts = s.animationIterationCount.split(",").map((c) => c.trim());
    const busy = !!el.closest("[role=status],[role=progressbar],[aria-busy=true]");
    s.animationName.split(",").forEach((name, i) => {
      const ms = durations[i % durations.length];
      if (name.trim() === "none" || !(ms > 0)) return;
      moves = true;
      for (const property of animProps(el, name.trim())) layoutMove(el, property, ms, "[role=progressbar],progress");
      if (busy) return;
      if (counts[i % counts.length] === "infinite") report({ rule: "motion-limits", at: gist(el), why: "endless" });
      else if (ms > MO.max_ms) report({ rule: "motion-limits", at: gist(el), why: "duration", ms });
    });
  }
  if (s.transitionDuration === "0s") continue;
  const props = s.transitionProperty.split(",").map((p) => p.trim());
  const durations = s.transitionDuration.split(",").map((d) => seconds(d.trim()));
  const timings = listOf(s.transitionTimingFunction);
  props.forEach((property, i) => {
    const ms = durations[i % durations.length];
    if (!ms) return;
    const timing = timings[i % timings.length];
    moves = true;
    if (property === "all") report({ rule: "motion-limits", at: gist(el), why: "all", ms });
    layoutMove(el, property, ms, "[role=progressbar]");
    if (ms > MO.max_ms) report({ rule: "motion-limits", at: gist(el), why: "duration", ms });
    if (timing === "ease-in" && (el.matches(ENTERS) || s.position === "fixed")) report({ rule: "motion-limits", at: gist(el), why: "ease-in", ms });
  });
}
const guarded = (rules) => [...rules].some((r) => (r.media && /prefers-reduced-motion/.test(r.media.mediaText)) || (r.cssRules && guarded(r.cssRules)));
const guard = [...document.styleSheets].some((sheet) => { try { return guarded(sheet.cssRules); } catch (e) { return false; } });
if (moves && !guard) report({ rule: "motion-guard" });
const ENTRY = /^(opacity|transform|translate|scale|rotate|all)$/;
const fixedCB = (s) => s.transform !== "none" || (s.translate && s.translate !== "none") || (s.scale && s.scale !== "none") || (s.rotate && s.rotate !== "none") || s.filter !== "none" || s.perspective !== "none" || (s.backdropFilter && s.backdropFilter !== "none") || s.contentVisibility === "auto" || CB_CONTAIN.test(s.contain || "") || CB_WILL.test(s.willChange || "");
const absCB = (s) => s.position !== "static" || fixedCB(s);
const outOfBox = (nb, b) => b.width <= 1 || b.height <= 1 || nb.right <= b.left + 0.5 || nb.left >= b.right - 0.5 || nb.bottom <= b.top + 0.5 || nb.top >= b.bottom - 0.5;
const clipped = (n) => {
  if (n.matches(":modal,:popover-open")) return false;
  let pos = getComputedStyle(n).position;
  let active = pos !== "fixed" && pos !== "absolute";
  const nb = n.getBoundingClientRect();
  for (let up = n.parentElement; up && up !== document.body && up !== document.documentElement; up = up.parentElement) {
    const us = getComputedStyle(up);
    if (FULL_CLIP.test(us.clipPath || "") || (us.clip && us.clip !== "auto" && (us.position === "absolute" || us.position === "fixed"))) return true;
    if (us.clipPath && us.clipPath !== "none") {
      const cb = clipBox(up, up.getBoundingClientRect(), us.clipPath);
      if (cb && outOfBox(nb, cb)) return true;
    }
    if (!active && (pos === "fixed" ? fixedCB(us) : absCB(us))) active = true;
    if (active) {
      if (us.display !== "inline" && (us.overflowX !== "visible" || us.overflowY !== "visible")) {
        const ub = up.getBoundingClientRect();
        const sx = up.offsetWidth > 0 ? ub.width / up.offsetWidth : 1;
        const sy = up.offsetHeight > 0 ? ub.height / up.offsetHeight : 1;
        const cl = ub.left + up.clientLeft * sx, ct = ub.top + up.clientTop * sy;
        const cw = up.clientWidth * sx, ch = up.clientHeight * sy;
        if (us.overflowX !== "visible" && (cw <= 1 || nb.right <= cl + 0.5 || nb.left >= cl + cw - 0.5)) return true;
        if (us.overflowY !== "visible" && (ch <= 1 || nb.bottom <= ct + 0.5 || nb.top >= ct + ch - 0.5)) return true;
      }
      if (up.matches(":modal,:popover-open")) break;
      pos = us.position;
      active = pos !== "fixed" && pos !== "absolute";
    } else if (up.matches(":modal,:popover-open")) break;
  }
  return false;
};
const overlay = (el) => el.matches(":modal,:popover-open") || ["fixed", "absolute"].includes(getComputedStyle(el).position);
const hasMotion = (n) => {
  const s = getComputedStyle(n);
  const spans = s.animationDuration.split(",").map((d) => seconds(d.trim()));
  if (s.animationName.split(",").some((name, i) => {
    const trimmed = name.trim();
    if (trimmed === "none" || !(spans[i % spans.length] > 0)) return false;
    const props = animProps(n, trimmed);
    return [...(props.size ? props : (unreadSheets ? ["opacity"] : []))].some((p) => ENTRY.test(p));
  })) return true;
  const waits = s.transitionDuration.split(",").map((d) => seconds(d.trim()));
  if (s.transitionProperty.split(",").some((p, i) => ENTRY.test(p.trim()) && waits[i % waits.length] > 0)) return true;
  return n.style.opacity !== "";
};
const entering = (root) => [root, ...root.querySelectorAll("*")].some((n) => drawn(n) && !clipped(n) && hasMotion(n));
const nestedOverlay = (el) => {
  for (let up = el.parentElement; up; up = up.parentElement) if (up.matches(ENTERS) && overlay(up)) return true;
  return false;
};
if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
  for (const el of els) {
    if (frameBox(el) || !el.matches(ENTERS) || el.matches("[role=alert]") || !overlay(el) || clipped(el) || nestedOverlay(el)) continue;
    if (!entering(el)) report({ rule: "enter-motion", at: gist(el) });
  }
}
for (const el of document.body.querySelectorAll("*")) {
  if (framed.has(el)) continue;
  const s = info.has(el) ? info.get(el).s : getComputedStyle(el);
  if (s.contentVisibility === "auto" && !/\d/.test(s.containIntrinsicSize)) report({ rule: "hidden-size", at: gist(el) });
}
const pressed = document.activeElement;
const pinned = (node) => {
  for (let up = pressed; up && up !== node; up = up.parentElement) {
    if (getComputedStyle(up).position !== "fixed") continue;
    let trapped = false;
    for (let cb = up.parentElement; cb; cb = cb.parentElement) {
      if (fixedCB(getComputedStyle(cb))) { trapped = true; break; }
      if (cb === node) break;
    }
    if (!trapped) return true;
  }
  return false;
};
if (pressed && pressed !== document.body && (PerformanceObserver.supportedEntryTypes || []).includes("layout-shift")) {
  const after = [];
  try {
    const obs = new PerformanceObserver(() => {});
    obs.observe({ type: "layout-shift", buffered: true });
    after.push(...obs.takeRecords());
    obs.disconnect();
  } catch {}
  const lastStep = taken.length ? taken[taken.length - 1].t : 0;
  let worst = 0;
  for (const entry of after.filter((e) => e.hadRecentInput && e.startTime >= lastStep)) {
    for (const source of entry.sources || []) {
      const node = source.node && (source.node.nodeType === 1 ? source.node : source.node.parentElement);
      const px = source.currentRect.top - source.previousRect.top;
      if (node && node.contains(pressed) && !pinned(node) && Math.abs(px) > Math.abs(worst)) worst = px;
    }
  }
  if (Math.abs(worst) > MO.press_px) report({ rule: "pressed-shift", at: gist(pressed), px: Math.round(worst * 10) / 10 });
}
const main = document.querySelector("main,[role=main]");
const area = main && main.getBoundingClientRect();
const left = area ? Math.max(0, area.left) : 0, top = area ? Math.max(0, area.top) : 0;
const right = area ? Math.min(innerWidth, area.right) : 0, bottom = area ? Math.min(innerHeight, area.bottom) : 0;
if (area && right - left >= MO.min_region_px && bottom - top >= MO.min_region_px) {
  const cols = Math.ceil((right - left) / MO.cell_px), rows = Math.ceil((bottom - top) / MO.cell_px);
  const filled = new Uint8Array(cols * rows);
  const HOLDS = new Set(["A", "BUTTON", "INPUT", "SELECT", "TEXTAREA", "IMG", "SVG", "VIDEO", "CANVAS", "PICTURE"]);
  for (const el of els) {
    if (!main.contains(el) || !(HOLDS.has(el.tagName.toUpperCase()) || hasText(el))) continue;
    const b = info.get(el).b;
    const c0 = Math.max(0, Math.floor((b.left - left) / MO.cell_px)), c1 = Math.min(cols - 1, Math.floor((b.right - 1 - left) / MO.cell_px));
    const r0 = Math.max(0, Math.floor((b.top - top) / MO.cell_px)), r1 = Math.min(rows - 1, Math.floor((b.bottom - 1 - top) / MO.cell_px));
    for (let r = r0; r <= r1; r++) for (let c = c0; c <= c1; c++) filled[r * cols + c] = 1;
  }
  emptyShare = Math.round((1 - filled.reduce((sum, v) => sum + v, 0) / filled.length) * 100) / 100;
}
}
"""


def motion_script() -> str:
    """The motion rules and the empty share of a page, after the shared element pass."""
    return MOTION_JS.replace("MOTION_JSON", json.dumps(MOTION_LIMITS))
