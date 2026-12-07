"""Page script text for the motion rules of `browser measure` and the share of empty space on the first screen. It reads the shared element pass of ui_shape; a frame the page cannot read runs its own motion, so it is not judged."""

import json

MOTION_LIMITS = {"max_ms": 500, "cell_px": 32, "min_region_px": 64}
MOTION_RULES = {"motion-limits": "Design system", "motion-guard": "Design system"}
MOTION_JS = r"""{
const MO = MOTION_JSON;
const LAYOUT = /^(width|height|top|left|right|bottom|margin|padding|min-|max-)/;
const ENTERS = "[role=dialog],[role=alertdialog],[role=menu],[role=tooltip],[role=alert],[role=status],[popover],dialog";
const seconds = (v) => (v.endsWith("ms") ? parseFloat(v) : parseFloat(v) * 1000);
const listOf = (v) => v.match(/[a-z-]+(?:\([^)]*\))?/g) || [];
const discloses = (el) => !!el.closest("details") || (!!el.id && !!document.querySelector(`[aria-expanded][aria-controls~="${CSS.escape(el.id)}"]`));
const opaqueFrame = (el) => { if (!el.matches("iframe,frame")) return false; try { return !el.contentDocument; } catch { return true; } };
let moves = false;
for (const el of els) {
  if (opaqueFrame(el)) continue;
  const s = info.get(el).s;
  if (s.animationName !== "none") {
    const durations = s.animationDuration.split(",").map((d) => seconds(d.trim()));
    const counts = s.animationIterationCount.split(",").map((c) => c.trim());
    const busy = !!el.closest("[role=status],[role=progressbar],[aria-busy=true]");
    s.animationName.split(",").forEach((name, i) => {
      const ms = durations[i % durations.length];
      if (name.trim() === "none" || !(ms > 0)) return;
      moves = true;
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
    if (LAYOUT.test(property) && !(property === "height" && discloses(el)) && !el.closest("[role=progressbar]")) report({ rule: "motion-limits", at: gist(el), why: property, ms });
    if (ms > MO.max_ms) report({ rule: "motion-limits", at: gist(el), why: "duration", ms });
    if (timing === "ease-in" && (el.matches(ENTERS) || s.position === "fixed")) report({ rule: "motion-limits", at: gist(el), why: "ease-in", ms });
  });
}
const guarded = (rules) => [...rules].some((r) => (r.media && /prefers-reduced-motion/.test(r.media.mediaText)) || (r.cssRules && guarded(r.cssRules)));
const guard = [...document.styleSheets].some((sheet) => { try { return guarded(sheet.cssRules); } catch (e) { return false; } });
if (moves && !guard) report({ rule: "motion-guard" });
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
