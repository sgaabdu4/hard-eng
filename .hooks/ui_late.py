"""What a slow link does to the open page: how far its content moves when the pictures and the web fonts arrive after the text. The page plays the wait itself, with no second load and no timer: each picture turns into an empty one that keeps only the space its markup reserves, each web font goes, and both come back while the browser scores the layout shift."""

import json
from pathlib import Path

from ui_measure import LIMITS

STILL_MS = 1000
LATE_JS = r"""(async () => {
const EMPTY = "data:image/gif;base64,R0lGODlhAQABAAAAACH5BAEKAAEALAAAAAABAAEAAAICTAEAOw==";
const LINKED = /url\(\s*["']?(?!data:)/;
const frame = () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 0))));
const decoded = (pictures) => Promise.all(pictures.map((el) => el.decode().catch(() => null)));
const nameOf = (node) => {
  const el = node && node.nodeType === 3 ? node.parentElement : node;
  return el ? `${el.localName} ${[...document.getElementsByTagName(el.localName)].indexOf(el) + 1}` : "page";
};
let seen = [];
const observer = new PerformanceObserver((list) => seen.push(...list.getEntries()));
observer.observe({ type: "layout-shift" });
const shift = async () => {
  await frame();
  await frame();
  const entries = [...seen, ...observer.takeRecords()];
  seen = [];
  const largest = entries.reduce((most, entry) => (entry.value > (most ? most.value : 0) ? entry : most), null);
  return { cls: entries.reduce((sum, entry) => sum + entry.value, 0), moved: largest ? nameOf(largest.sources[0] && largest.sources[0].node) : "" };
};
const lateImages = async () => {
  const pictures = [...document.images].filter((el) => el.naturalWidth && !/^(data|blob):/.test(el.currentSrc));
  const kept = [];
  for (const el of pictures) {
    const ratio = getComputedStyle(el).aspectRatio, sources = el.parentElement.localName === "picture" ? [...el.parentElement.querySelectorAll("source")] : [];
    for (const [node, names] of [[el, ["src", "srcset", "style"]], ...sources.map((source) => [source, ["srcset"]])]) kept.push(...names.map((name) => [node, name, node.getAttribute(name)]));
    if (ratio.startsWith("auto")) el.style.setProperty("aspect-ratio", ratio === "auto" ? "100000 / 1" : ratio.slice(5), "important");
    for (const source of sources) source.removeAttribute("srcset");
    el.removeAttribute("srcset");
    el.src = EMPTY;
  }
  await decoded(pictures);
  const empty = pictures.every((el) => el.naturalWidth === 1);
  await shift();
  for (const [node, name, value] of kept) if (value === null) node.removeAttribute(name); else node.setAttribute(name, value);
  await decoded(pictures);
  return empty ? shift() : { cls: 0 };
};
const lateFonts = async () => {
  const cut = [];
  for (const sheet of document.styleSheets) {
    let rules;
    try { rules = sheet.cssRules; } catch { continue; }
    for (let at = rules.length - 1; at >= 0; at--) {
      const { style } = rules[at];
      if (!(rules[at] instanceof CSSFontFaceRule) || style.getPropertyValue("font-display") === "optional" || !LINKED.test(style.getPropertyValue("src"))) continue;
      cut.push([sheet, at, rules[at].cssText]);
      sheet.deleteRule(at);
    }
  }
  await shift();
  for (const [sheet, at, text] of cut.reverse()) sheet.insertRule(text, at);
  document.body.getBoundingClientRect();
  await document.fonts.ready;
  await frame();
  await document.fonts.ready;
  return shift();
};
const place = [scrollX, scrollY], found = [];
scrollTo(0, 0);
await shift();
for (const [rule, late] of [["late-image", lateImages], ["late-font", lateFonts]]) {
  const first = await late();
  if (first.cls <= LIMIT) continue;
  const again = await late();
  if (again.cls > LIMIT) found.push({ rule, at: "page", cls: +again.cls.toFixed(3), moved: again.moved });
}
if (found.length) {
  await new Promise((done) => setTimeout(done, STILL_MS));
  if ((await shift()).cls) found.length = 0;
}
observer.disconnect();
scrollTo(...place);
return JSON.stringify(found);
})()"""


def late_findings(tool: str, folder: Path, session: str) -> list[dict[str, object]]:
    """The pictures and the web fonts that move the open page past the layout shift limit when they arrive late; run after the picture, since it takes them away and puts them back. A shift counts only when a second try shows it too and the page then stays still for `STILL_MS`, so a page that moves by itself gives no finding."""
    from browser import require, run_tool

    script = LATE_JS.replace("LIMIT", str(LIMITS["cls"])).replace(
        "STILL_MS", str(STILL_MS)
    )
    reply = require(run_tool(tool, folder, session, "eval", "--stdin", text=script))
    return json.loads(json.loads(reply))
