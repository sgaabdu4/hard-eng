"""The states of a capture: the frame parts before the page's code runs, while its data requests are held and when it is loaded, the page with empty and with failed data replies, and the findings from comparing them."""

import json
import sys
from collections import Counter
from collections.abc import Callable
from pathlib import Path
from typing import cast

from ui_requests import BLANK_JS, HOLD_KEY, settle_script

BLOCK_SCRIPTS = ("network", "route", "**", "--abort", "--resource-type", "script")
FAIL_DATA = ("network", "route", "**", "--abort", "--resource-type", "xhr,fetch")
HOLD_ON = f"sessionStorage.setItem({json.dumps(HOLD_KEY)}, 'hold')"
EMPTY_ON = ("eval", f"sessionStorage.setItem({json.dumps(HOLD_KEY)}, 'empty')")
RELEASE = "window.__heRelease()"
FRAME_PARTS = (
    "header,nav,h1,[role=banner],[role=navigation],"
    ":is(header,[role=banner]) :is(a,button,[role=button])"
)
CONTENT = "article,section,aside,dialog,li,[role=dialog]"
MOVE_PX = 1
MOVES = 3
FRAME_SCRIPT = """(() => {
BLANK_JS
const VISIBLE = { checkOpacity: true, checkVisibilityCSS: true };
const NAMES = new Set(["header", "nav", "h1", "a", "button"]);
const BAR = "header,[role=banner]";
const counts = {};
const parts = {};
for (const el of document.querySelectorAll(PARTS_JSON)) {
  const box = el.getBoundingClientRect();
  if (!el.checkVisibility(VISIBLE) || box.width < 1 || box.height < 1) continue;
  const bar = el.matches(BAR) ? el : el.closest(BAR);
  const own = bar || el;
  if (el.localName !== "h1" && own.parentElement && own.parentElement.closest(CONTENT_JSON)) continue;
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
    return (
        FRAME_SCRIPT.replace("BLANK_JS", BLANK_JS)
        .replace("PARTS_JSON", json.dumps(FRAME_PARTS))
        .replace("CONTENT_JSON", json.dumps(CONTENT))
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


StatePage = tuple[str, bool, list[Finding]]


def settled(step: Callable[..., str]) -> tuple[int, bool, str, bool]:
    """The open page's HTTP status, blank flag, landing place and settle-limit flag once it is still."""
    status, blank, landed, limited = json.loads(
        json.loads(step("eval", "--stdin", text=settle_script()))
    )
    return int(status), bool(blank), str(landed), bool(limited)


def settled_after_moves(step: Callable[..., str]) -> tuple[int, bool, str, bool]:
    """`settled` for a page that may move to another page while it settles, as an app does after a failed session request."""
    for _ in range(MOVES):
        try:
            return settled(step)
        except ValueError as error:
            if "navigated" not in str(error):
                raise
            step("wait", "--load", "load")
    return settled(step)


def empty_and_error(
    step: Callable[..., str], measure: Callable[[], list[Finding]], url: str
) -> dict[str, StatePage]:
    """The page with every list in its JSON data replies emptied, then with every data request failed: where it landed, whether it is blank, and its findings."""
    pages: dict[str, StatePage] = {}
    for state, setup in (("empty", EMPTY_ON), ("error", FAIL_DATA)):
        step(*setup)
        step("open", url)
        step("wait", "--load", "load")
        _, blank, landed, _ = settled_after_moves(step)
        pages[state] = (landed, blank, measure())
    step("network", "unroute", "**")
    return pages


def state_findings(
    landed: str, pages: dict[str, StatePage], loaded: list[Finding]
) -> tuple[list[Finding], list[str]]:
    """The findings of each state page that stayed on the loaded page's place, and the states that went elsewhere, such as a sign-in page after a failed session request."""
    found: list[Finding] = []
    missed: list[str] = []
    for state, (place, blank, items) in pages.items():
        if place != landed:
            missed.append(state)
            continue
        if blank:
            found.append({"rule": "blank-state", "at": "page", "state": state})
        found += state_only(state, items, loaded)
    return found, missed


def note_missed(record: Path, missed: list[str], width: int) -> None:
    """Name in the record and on the screen each state whose page went elsewhere, so it is neither judged nor passed unseen."""
    if not missed:
        return
    payload = json.loads(record.read_text())
    payload["states_not_reached"] = missed
    record.write_text(json.dumps(payload, indent=2) + "\n")
    print(
        f"browser: the {' and '.join(missed)} state at width {width} left the page, "
        "so its faults were not measured; its record names it",
        file=sys.stderr,
    )


def state_only(
    state: str, found: list[Finding], loaded: list[Finding]
) -> list[Finding]:
    """The findings of a state page beyond the same findings of the loaded page, one for each extra copy, marked with their state."""
    seen = Counter(json.dumps(item, sort_keys=True) for item in loaded)
    extra: list[Finding] = []
    for item in found:
        key = json.dumps(item, sort_keys=True)
        if seen[key]:
            seen[key] -= 1
        else:
            extra.append({**item, "state": state})
    return extra
