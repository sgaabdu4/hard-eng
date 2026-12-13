"""The fold-away header probe of a capture: a toggle whose header row shows a title outside it, and which folds the content under that row, must also open from that title. It taps each title after the picture and undoes each change; `capture` runs it, since it reopens the page for each width."""

import json
from pathlib import Path

CANDIDATES_JS = r"""const foldCandidates = () => {
const CONTROLS = "a[href],button,input,select,textarea,summary,[role=button],[role=link],[role=tab],[tabindex]:not([tabindex='-1'])";
const shown = (e) => e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) && e.getBoundingClientRect().width > 0;
const ownText = (e) => [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim());
const out = [];
for (const toggle of document.querySelectorAll("[aria-expanded]")) {
  if (out.length >= 12) break;
  if (!shown(toggle) || toggle.matches("[aria-haspopup]:not([aria-haspopup=false]),[role=combobox]") || toggle.closest("tr,[role=row],[role=treeitem],[role=gridcell],[role=option]")) continue;
  const box = toggle.getBoundingClientRect();
  const beside = (t) => { const r = t.getBoundingClientRect(); return r.top < box.bottom && r.bottom > box.top; };
  let title = null, row = toggle.parentElement;
  for (let n = 0; row && row !== document.body && n < 3; row = row.parentElement, n++) {
    if (row.getBoundingClientRect().height > 120) break;
    title = [...row.querySelectorAll("*")].find((t) => !toggle.contains(t) && !t.closest(CONTROLS) && shown(t) && ownText(t) && beside(t)) || null;
    if (title) break;
  }
  if (!title) continue;
  const named = (toggle.getAttribute("aria-controls") || "").split(/\s+/).filter(Boolean)[0];
  const region = named ? document.getElementById(named) : row.nextElementSibling;
  if (region && !region.contains(row) && !region.matches("nav,[role=navigation],dialog,[role=dialog],[role=menu],[role=listbox],[popover]")) out.push({ toggle, title, region });
}
return out;
};
"""
PROBE_JS = r"""const frame = () => new Promise((done) => requestAnimationFrame(() => done()));
const tap = (el) => {
  el.scrollIntoView({ block: "center" });
  const r = el.getBoundingClientRect();
  (document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2) || el).click();
};
const fold = (region) => [region.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }), Math.round(region.getBoundingClientRect().height)].join();
const start = performance.now(), scrolled = [scrollX, scrollY], found = [];
for (const { toggle, title, region } of foldCandidates()) {
  if (performance.now() - start > 1500) break;
  const before = toggle.getAttribute("aria-expanded");
  const page = [location.href, document.body.innerText.length];
  tap(title);
  await frame();
  if (location.href !== page[0] || !toggle.isConnected) break;
  if (toggle.getAttribute("aria-expanded") !== before) {
    tap(title);
    await frame();
    continue;
  }
  if (document.body.innerText.length !== page[1]) break;
  const closed = fold(region);
  toggle.click();
  await frame();
  const folds = fold(region) !== closed;
  toggle.click();
  await frame();
  if (folds) found.push({ rule: "fold-header", at: hide(title.textContent.trim()).slice(0, 40), toggle: hide((toggle.getAttribute("aria-label") || toggle.textContent || "").trim()).slice(0, 40), why: "a fold-away header opens only from its small button; make the whole header the button" });
}
scrollTo(scrolled[0], scrolled[1]);
return JSON.stringify(found);
})()"""


def fold_findings(tool: str, folder: Path, session: str) -> list[dict[str, object]]:
    """The fold-away headers of the open page that do not open from their title; run after the picture, since the probe taps the page."""
    from browser import HIDE_JS, require, run_tool

    script = "(async () => {\n" + HIDE_JS + CANDIDATES_JS + PROBE_JS
    reply = require(run_tool(tool, folder, session, "eval", "--stdin", text=script))
    return json.loads(json.loads(reply))
