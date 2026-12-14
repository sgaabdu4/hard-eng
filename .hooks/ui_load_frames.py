"""The states of a capture: the frame parts before the page's code runs, while its data requests are held and when it is loaded, the page with empty and with failed data replies, and the findings from comparing them."""

import json
import sys
from collections import Counter
from collections.abc import Callable
from pathlib import Path
from typing import cast

from ui_requests import BLANK_JS, HOLD_KEY, PLACE_JS, settle_script

BLOCK_SCRIPTS = ("network", "route", "**", "--abort", "--resource-type", "script")
FAIL_DATA = ("network", "route", "**", "--abort", "--resource-type", "xhr,fetch")
HOLD_ON = f"sessionStorage.setItem({json.dumps(HOLD_KEY)}, 'hold')"
EMPTY_ON = ("eval", f"sessionStorage.setItem({json.dumps(HOLD_KEY)}, 'empty')")
MODE = "window.__heMode || ''"
PAGE_TEXT = "document.body ? document.body.innerText : ''"
TEXT_AND_REQUESTS = f"[{PAGE_TEXT}, (window.__heRequests || []).filter((entry) => !entry.prefetch).length]"
RETRY_WAITS = 8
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
  if (el.localName !== "h1" && own.closest("main") && !own.querySelector("h1")) continue;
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


def page_frame(step: Callable[..., str]) -> Frame:
    return json.loads(json.loads(step("eval", "--stdin", text=frame_script())))


def frames_before_code(
    step: Callable[..., str], url: str, state: str | None, session: str
) -> dict[int, Frame]:
    """The page at each width with every script request blocked, taken before any open that lets the browser keep a script file, since a kept file runs past the block."""
    from browser import WIDTHS

    saved = ["--state", state] if state else []
    frames: dict[int, Frame] = {}
    for width in WIDTHS:
        first = width == WIDTHS[0]
        for arguments in (
            (*(saved if first else []), "set", "viewport", str(width), "900"),
            *([BLOCK_SCRIPTS] if first else []),
            ("open", url),
            ("wait", "--load", "load"),
        ):
            step(*arguments)
        frames[width] = page_frame(step)
        if frames[width]["ran"]:
            raise ValueError(
                f"a script file of the page ran at width {width} although the capture blocked "
                f"script requests, because the browser kept it from an earlier open; close session "
                f"{session} and capture again"
            )
    step("network", "unroute", "**")
    return frames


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


StatePage = tuple[bool, list[Finding]]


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


def measured_in_place(
    step: Callable[..., str],
    measure: Callable[[], tuple[list[Finding], bool]],
    landed: str,
    probe: Callable[[], list[Finding]],
) -> list[Finding] | None:
    """The open page's findings, or None when it leaves `landed` during or right after the measure, as an app does after a failed session request."""
    try:
        found, has_folds = measure()
        if json.loads(step("eval", PLACE_JS)) != landed:
            return None
        return found + (probe() if has_folds else [])
    except ValueError as error:
        if "navigated" not in str(error):
            raise
        return None


def state_open(
    step: Callable[..., str], url: str, setup: tuple[str, ...], mode: str
) -> tuple[bool, str] | None:
    """Open the page after `setup` and return its blank flag and landing place; the mode key lives on the current page's origin, so a page that moved to another origin takes it on a second try, and None means the key never reached the page."""
    for _ in range(2):
        if setup:
            step(*setup)
        step("open", url)
        step("wait", "--load", "load")
        _, blank, landed, _ = settled_after_moves(step)
        if not mode or json.loads(step("eval", MODE)) == mode:
            return blank, landed
    return None


def held_page(
    step: Callable[..., str],
    measure: Callable[[], list[Finding]],
    url: str,
    width: int,
    session: str,
) -> tuple[bool, Frame, list[Finding], str]:
    """Open the page with its data requests held; its blank flag, frame parts, findings and text."""
    held = state_open(step, url, ("eval", HOLD_ON), "hold")
    if held is None:
        raise ValueError(
            f"the capture could not hold the page's data requests at width {width}; "
            f"close session {session} and capture again"
        )
    loading, found = page_frame(step), measure()
    return held[0], loading, found, json.loads(step("eval", PAGE_TEXT))


def check_settled(step: Callable[..., str], width: int) -> tuple[str, bool]:
    """Wait for the open page to settle; where it landed and whether the settle limit ended first; an error or blank page keeps no image."""
    status, blank, landed, limited = settled_after_moves(step)
    if status >= 400:
        raise ValueError(
            f"the page answered HTTP {status} at width {width}, so no image was kept"
        )
    if blank:
        raise ValueError(
            f"the page is blank at width {width}: it shows no text and draws nothing, "
            "so no image was kept"
        )
    return landed, limited


def loaded_open(step: Callable[..., str], url: str, width: int) -> tuple[str, bool]:
    """Open the page and wait for its load event and a still layout, not for network idle: a payment, chat or analytics frame keeps a connection open."""
    step("open", url)
    step("wait", "--load", "load")
    return check_settled(step, width)


def past_held(
    step: Callable[..., str], opened: tuple[bool, str] | None, held: str
) -> tuple[bool, str] | None:
    """Wait while the page still shows the held page's text, as an app that retries a failed request does, and return its blank flag and landing place; None when it never moved past it. A held page with no text, or a page that sent no data request, is not waited on, so a blank state page is judged as blank and a static page costs no wait."""
    for _ in range(RETRY_WAITS):
        if not still_held(step, opened, held):
            return opened
        step("wait", "1000")
        _, blank, landed, _ = settled_after_moves(step)
        opened = (blank, landed)
    return None if still_held(step, opened, held) else opened


def still_held(
    step: Callable[..., str], opened: tuple[bool, str] | None, held: str
) -> bool:
    if opened is None or not held:
        return False
    text, requests = json.loads(step("eval", TEXT_AND_REQUESTS))
    return text == held and requests > 0


def state_pages(
    step: Callable[..., str],
    measure: Callable[[], tuple[list[Finding], bool]],
    url: str,
    places: dict[int, tuple[Path, str, str]],
    probe: Callable[[], list[Finding]],
) -> dict[int, dict[str, StatePage | None]]:
    """At each width, the page with every data request failed, then with every list in its JSON data replies emptied; taken after every loaded capture, so a page that signs out or keeps the empty list cannot change them, and the error first, so a kept empty list cannot show in it. A page that lands elsewhere than the loaded page, never moves past the held page or leaves while it is measured is None."""
    pages: dict[int, dict[str, StatePage | None]] = {width: {} for width in places}
    step(*FAIL_DATA)
    for state, setup in (("error", ()), ("empty", EMPTY_ON)):
        for width, (_, landed, held) in places.items():
            step("set", "viewport", str(width), "900")
            opened = state_open(step, url, setup, state if setup else "")
            page = past_held(step, opened, held)
            pages[width][state] = None
            if page is not None and page[1] == landed:
                found = measured_in_place(step, measure, landed, probe)
                if found is not None:
                    pages[width][state] = (page[0], found)
        if not setup:
            step("network", "unroute", "**")
    return pages


def state_extra(
    state: str, blank: bool, found: list[Finding], loaded: list[Finding]
) -> list[Finding]:
    """A blank state page, and the state page's findings beyond the loaded page's."""
    marked: list[Finding] = (
        [{"rule": "blank-state", "at": "page", "state": state}] if blank else []
    )
    return marked + state_only(state, found, loaded)


def add_states(
    pages: dict[int, dict[str, StatePage | None]],
    places: dict[int, tuple[Path, str, str]],
) -> None:
    """Add each reached state page's findings to the record of its width; name in the record and on the screen each state not reached, such as a sign-in page after a failed session request, so it is neither judged nor passed unseen."""
    for width, (record, _, _) in places.items():
        payload = json.loads(record.read_text())
        loaded = [item for item in payload["findings"] if "state" not in item]
        missed: list[str] = []
        for state, page in pages[width].items():
            if page is None:
                missed.append(state)
            else:
                payload["findings"] += state_extra(state, *page, loaded)
        if missed:
            payload["states_not_reached"] = missed
            print(
                f"browser: the {' and '.join(missed)} state at width {width} left the page "
                "or never moved past the held page, so its faults were not measured; "
                "its record names it",
                file=sys.stderr,
            )
        record.write_text(json.dumps(payload, indent=2) + "\n")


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
