"""Page script text for the motion and shift rules of `browser measure` and the share of empty space on the first screen. It reads the shared element pass of ui_shape; a frame box (a frame the page cannot read, or capture's holder for it) runs its own motion, so it is not judged."""

import json
from pathlib import Path

MOTION_LIMITS = {"max_ms": 500, "cell_px": 32, "min_region_px": 64, "press_px": 4}
MOTION_RULES = {
    "motion-limits": "Design system",
    "motion-guard": "Design system",
    "enter-motion": "Design system",
    "pressed-shift": "States",
    "hidden-size": "States",
}
KEYFRAMES_JS = r"""const seconds = (v) => (v.endsWith("ms") ? parseFloat(v) : parseFloat(v) * 1000);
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
"""
MEDIA_STATE = r"""(() => {
const state = [matchMedia("(prefers-color-scheme: dark)").matches, matchMedia("(prefers-reduced-motion: reduce)").matches];
if (!state[1]) { const veil = document.createElement("style"); veil.id = "hard-eng-veil"; veil.textContent = "html{clip-path:inset(50%)!important}*,*::before,*::after{transition:none!important}"; document.head.append(veil); }
return JSON.stringify(state);
})()"""
UNVEIL = 'document.getElementById("hard-eng-veil").remove()'
REDUCED_JS = r"""(() => {
const veil = document.getElementById("hard-eng-veil");
if (veil) veil.remove();
try {
HIDE_JS
SHOWN_JS
KEYFRAMES_JS
const MOVES = /^(transform|translate|scale|rotate)$/;
const found = [], seen = new Set();
const judged = (el) => shown(el) && !frameBox(el) && !el.closest("[role=status],[role=progressbar],[aria-busy=true]");
const nameOf = (el) => { const t = (el.innerText || el.textContent || "").trim().replace(/\s+/g, " "); return t ? Array.from(hide(t).slice(0, 60)).slice(0, 30).join("") : el.tagName.toLowerCase(); };
const report = (el) => { const at = nameOf(el); if (!seen.has(at)) { seen.add(at); found.push({ rule: "motion-guard", at, why: "reduced" }); } };
for (const el of document.body.querySelectorAll("*")) {
  const s = getComputedStyle(el);
  if (s.animationName === "none" || !judged(el)) continue;
  const durations = s.animationDuration.split(",").map((d) => seconds(d.trim()));
  const states = s.animationPlayState.split(",").map((p) => p.trim());
  s.animationName.split(",").forEach((name, i) => { const props = frameProps.get(name.trim()); if (durations[i % durations.length] > 0 && states[i % states.length] !== "paused" && props && [...props].some((p) => MOVES.test(p))) report(el); });
}
for (const a of document.getAnimations()) {
  if (a.playState !== "running" || a instanceof CSSAnimation || a instanceof CSSTransition) continue;
  const el = a.effect && a.effect.target;
  if (el && judged(el) && a.effect.getKeyframes().some((k) => Object.keys(k).some((p) => MOVES.test(p)))) report(el);
}
return JSON.stringify(found);
} finally { if (veil) document.head.append(veil); }
})()"""
MOTION_JS = r"""{
const MO = MOTION_JSON;
const LAYOUT = /^(width|height|top|left|right|bottom|margin|padding|min-|max-)/;
const ENTERS = "[role=dialog],[role=alertdialog],[role=menu],[role=tooltip],[role=alert],[role=status],[popover],dialog";
KEYFRAMES_JS
const listOf = (v) => v.match(/[a-z-]+(?:\([^)]*\))?/g) || [];
const discloses = (el) => !!el.closest("details") || (!!el.id && !!document.querySelector(`[aria-expanded][aria-controls~="${CSS.escape(el.id)}"]`));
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
      for (const property of frameProps.get(name.trim()) || []) {
        if (LAYOUT.test(property) && !(property === "height" && discloses(el)) && !el.closest("[role=progressbar]")) report({ rule: "motion-limits", at: gist(el), why: property, ms });
      }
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
const ENTRY = /^(opacity|transform|translate|scale|rotate|all)$/;
const entering = (root) => [root, ...root.querySelectorAll("*")].some((n) => {
  if (!alive(n)) return false;
  const s = getComputedStyle(n);
  const spans = s.animationDuration.split(",").map((d) => seconds(d.trim()));
  if (s.animationName.split(",").some((name, i) => name.trim() !== "none" && spans[i % spans.length] > 0 && [...(frameProps.get(name.trim()) || (unreadSheets ? ["opacity"] : []))].some((p) => ENTRY.test(p)))) return true;
  const waits = s.transitionDuration.split(",").map((d) => seconds(d.trim()));
  if (s.transitionProperty.split(",").some((p, i) => ENTRY.test(p.trim()) && waits[i % waits.length] > 0)) return true;
  return n.style.opacity !== "";
});
if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
  for (const el of els) {
    if (frameBox(el) || !el.matches(ENTERS) || el.matches("[role=alert]") || (el.parentElement && el.parentElement.closest(ENTERS))) continue;
    if (!el.matches(":modal,:popover-open") && !["fixed", "absolute"].includes(info.get(el).s.position)) continue;
    if (!entering(el)) report({ rule: "enter-motion", at: gist(el) });
  }
}
for (const el of document.body.querySelectorAll("*")) {
  if (framed.has(el)) continue;
  const s = info.has(el) ? info.get(el).s : getComputedStyle(el);
  if (s.contentVisibility === "auto" && !/\d/.test(s.containIntrinsicSize)) report({ rule: "hidden-size", at: gist(el) });
}
const pressed = document.activeElement;
if (pressed && pressed !== document.body && (PerformanceObserver.supportedEntryTypes || []).includes("layout-shift")) {
  const after = [];
  await new Promise((resolve) => {
    try {
      const obs = new PerformanceObserver((list) => after.push(...list.getEntries()));
      obs.observe({ type: "layout-shift", buffered: true });
      setTimeout(() => { after.push(...obs.takeRecords()); obs.disconnect(); resolve(); }, 0);
    } catch { resolve(); }
  });
  const lastStep = taken.length ? taken[taken.length - 1].t : 0;
  for (const entry of after.filter((e) => e.hadRecentInput && e.startTime >= lastStep)) {
    for (const source of entry.sources || []) {
      const node = source.node && (source.node.nodeType === 1 ? source.node : source.node.parentElement);
      const px = source.currentRect.top - source.previousRect.top;
      if (node && node.contains(pressed) && Math.abs(px) > MO.press_px) report({ rule: "pressed-shift", at: gist(pressed), px: Math.round(px * 10) / 10 });
    }
  }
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
    return MOTION_JS.replace("MOTION_JSON", json.dumps(MOTION_LIMITS)).replace(
        "KEYFRAMES_JS", KEYFRAMES_JS
    )


def reduced_motion(tool: str, folder: Path, session: str) -> list[dict[str, object]]:
    """The elements that still move with reduced motion on; the page keeps its colour scheme, and a page that has reduced motion on already is read as it is. It runs before the measure script, whose wait lets an animation that the restored setting starts again end before the page is read and shot."""
    from browser import HIDE_JS, eval_flags, require, run_tool
    from ui_measure import SHOWN_JS

    dark, already = eval_flags(tool, folder, session, MEDIA_STATE)
    scheme = ["dark"] if dark else []
    script = (
        REDUCED_JS.replace("HIDE_JS", HIDE_JS)
        .replace("SHOWN_JS", SHOWN_JS)
        .replace("KEYFRAMES_JS", KEYFRAMES_JS)
    )
    if not already:
        require(
            run_tool(tool, folder, session, "set", "media", *scheme, "reduced-motion")
        )
    try:
        reply = require(run_tool(tool, folder, session, "eval", "--stdin", text=script))
    finally:
        if not already:
            require(run_tool(tool, folder, session, "set", "media", *scheme))
            require(run_tool(tool, folder, session, "eval", UNVEIL))
    return json.loads(json.loads(reply))
