"""The loading frames of a capture: the frame parts before the page's code runs, while its data requests are held and when it is loaded, and the findings from comparing them."""

import json
from typing import cast

from ui_requests import BLANK_JS, HOLD_KEY

BLOCK_SCRIPTS = ("network", "route", "**", "--abort", "--resource-type", "script")
HOLD_ON = f"sessionStorage.setItem({json.dumps(HOLD_KEY)}, '1')"
RELEASE = "window.__heRelease ? window.__heRelease() : false"
FRAME_PARTS = (
    "header,nav,h1,[role=banner],[role=navigation],"
    ":is(header,[role=banner]) :is(a,button,[role=button])"
)
MOVE_PX = 1
FRAME_SCRIPT = """(() => {
BLANK_JS
const VISIBLE = { checkOpacity: true, checkVisibilityCSS: true };
const NAMES = new Set(["header", "nav", "h1", "a", "button"]);
const counts = {};
const parts = {};
for (const el of document.querySelectorAll(PARTS_JSON)) {
  const box = el.getBoundingClientRect();
  if (!el.checkVisibility(VISIBLE) || box.width < 1 || box.height < 1) continue;
  const name = NAMES.has(el.localName) ? el.localName : el.getAttribute("role");
  counts[name] = (counts[name] || 0) + 1;
  parts[`${name} ${counts[name]}`] = [box.left, box.top + scrollY, box.right, box.bottom + scrollY].map(Math.round);
}
const ran = performance.getEntriesByType("resource").some((e) => e.initiatorType === "script" && e.responseStatus > 0);
return JSON.stringify({ blank, parts, ran });
})()"""

Finding = dict[str, object]
Frame = dict[str, object]


def frame_script() -> str:
    """The page's blank flag, the box of each visible frame part keyed by its name and order, and whether a script file loaded."""
    return FRAME_SCRIPT.replace("BLANK_JS", BLANK_JS).replace(
        "PARTS_JSON", json.dumps(FRAME_PARTS)
    )


def frame_findings(before: Frame, loading: Frame, loaded: Frame) -> list[Finding]:
    """A blank page or a missing frame part before the code runs, and a frame part that is missing or moved while the data loads."""
    parts = cast(dict[str, list[int]], loaded["parts"])
    early = cast(dict[str, list[int]], before["parts"])
    held = cast(dict[str, list[int]], loading["parts"])
    found: list[Finding] = (
        [{"rule": "blank-before-code", "at": "page"}]
        if before["blank"]
        else [
            {"rule": "frame-after-code", "at": part}
            for part in parts
            if part not in early
        ]
    )
    moved: list[Finding] = [
        {"rule": "frame-moved", "at": part}
        for part, box in parts.items()
        if part not in held
        or any(abs(a - b) > MOVE_PX for a, b in zip(box, held[part], strict=True))
    ]
    return found + moved


def loading_only(loading: list[Finding], loaded: list[Finding]) -> list[Finding]:
    """The findings of the held page that the loaded page does not have, marked with their state."""
    seen = {json.dumps([item["rule"], item.get("at")]) for item in loaded}
    return [
        {**item, "state": "loading"}
        for item in loading
        if json.dumps([item["rule"], item.get("at")]) not in seen
    ]
