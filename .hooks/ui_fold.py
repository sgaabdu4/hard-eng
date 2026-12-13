"""The fold-away header probe of a capture: a toggle whose header row shows a title outside it must also open from that title. It taps each title after the picture and taps again to undo a change."""

import json
from pathlib import Path

FOLD_JS = r"""(async () => {
const CONTROLS = "a[href],button,input,select,textarea,summary,[role=button],[role=link],[role=tab],[tabindex]:not([tabindex='-1'])";
const shown = (e) => e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) && e.getBoundingClientRect().width > 0;
const ownText = (e) => [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim());
const settle = () => new Promise((done) => requestAnimationFrame(() => setTimeout(done, 50)));
const found = [];
let probed = 0;
for (const toggle of document.querySelectorAll("[aria-expanded]")) {
  if (probed >= 12) break;
  if (!shown(toggle) || toggle.matches("[aria-haspopup]:not([aria-haspopup=false]),[role=combobox]") || toggle.closest("tr,[role=row],[role=treeitem],[role=gridcell],[role=option]")) continue;
  const box = toggle.getBoundingClientRect();
  const beside = (t) => { const r = t.getBoundingClientRect(); return r.top < box.bottom && r.bottom > box.top; };
  let title = null;
  for (let row = toggle.parentElement, n = 0; row && row !== document.body && !title && n < 3; row = row.parentElement, n++) {
    if (row.getBoundingClientRect().height > 120) break;
    title = [...row.querySelectorAll("*")].find((t) => !toggle.contains(t) && !t.closest(CONTROLS) && shown(t) && ownText(t) && beside(t)) || null;
  }
  if (!title) continue;
  const before = toggle.getAttribute("aria-expanded");
  const page = [location.href, document.body.innerText.length];
  probed++;
  title.click();
  await settle();
  if (location.href !== page[0] || !toggle.isConnected) break;
  if (toggle.getAttribute("aria-expanded") === before) {
    if (document.body.innerText.length !== page[1]) break;
    found.push({ rule: "fold-header", at: title.textContent.trim().slice(0, 40), toggle: (toggle.getAttribute("aria-label") || toggle.textContent || "").trim().slice(0, 40) });
  } else {
    title.click();
    await settle();
  }
}
return JSON.stringify(found);
})()"""


def fold_findings(tool: str, folder: Path, session: str) -> list[dict[str, object]]:
    """The fold-away headers of the open page that do not open from their title; run after the picture, since the probe taps the page."""
    from browser import require, run_tool

    reply = require(run_tool(tool, folder, session, "eval", "--stdin", text=FOLD_JS))
    return json.loads(json.loads(reply))
