"""The states of a capture: the frame parts before the page's code runs, while its data requests are held and when it is loaded, the page with empty and with failed data replies, and the findings from comparing them."""

import json
import sys
from collections import Counter
from collections.abc import Callable, Sequence
from pathlib import Path
from typing import TypedDict, cast

from ui_requests import (
    BLANK_JS,
    CONTROLS,
    HOLD_KEY,
    PLACE_JS,
    VISIBLE,
    WORDS_JS,
    settle_script,
)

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
WAIT_READY_JS = """(async () => {
const sel = SEL_JSON;
const stopBy = performance.now() + WAIT_MS;
const ready = () => {
  try {
    const el = document.querySelector(sel);
    if (!el || !el.checkVisibility({ checkVisibilityCSS: true })) return false;
    const box = el.getBoundingClientRect();
    return box.width > 0 || box.height > 0;
  } catch { return false; }
};
while (!ready() && performance.now() < stopBy) await new Promise((done) => setTimeout(done, 50));
return ready();
})()"""
FRAME_SCRIPT = """(() => {
BLANK_JS
const VISIBLE = VISIBLE_OPTIONS;
const NAMES = new Set(["header", "nav", "h1", "a", "button"]);
const BAR = "header,[role=banner]";
const counts = {};
const parts = {};
const framed = new Set();
for (const el of document.querySelectorAll(PARTS_JSON)) {
  const box = el.getBoundingClientRect();
  if (!el.checkVisibility(VISIBLE) || box.width < 1 || box.height < 1) continue;
  const bar = el.matches(BAR) ? el : el.closest(BAR);
  const own = bar || el;
  if (el.localName !== "h1" && own.parentElement && own.parentElement.closest(CONTENT_JSON)) continue;
  if (el.localName !== "h1" && own.closest("main") && !own.querySelector("h1")) continue;
  const name = NAMES.has(el.localName) ? el.localName : el.getAttribute("role");
  counts[name] = (counts[name] || 0) + 1;
  framed.add(el);
  parts[`${name} ${counts[name]}`] = [box.left, box.top + scrollY, box.right, box.bottom + scrollY].map(Math.round);
}
const ran = performance.getEntriesByType("resource").some((e) => e.initiatorType === "script" && e.responseStatus > 0);
const asked = (window.__heRequests || []).filter((entry) => !entry.prefetch);
const holds = asked.some((entry) => entry.held), failed = asked.some((entry) => Boolean(entry.failed));
SEEN_JS
return JSON.stringify({ blank, parts, ran, holds, failed, busy, shapes, controls, headings, marks: first.marks });
})()""".replace("VISIBLE_OPTIONS", VISIBLE)
SEEN_JS = """const edged = (s) => ["Top", "Right", "Bottom", "Left"].some((side) => parseFloat(s[`border${side}Width`]) > 0 && !CLEAR.test(s[`border${side}Color`]));
const drawsPart = (el) => ["::before", "::after"].some((part) => { const s = getComputedStyle(el, part); return !/^(none|normal)$/.test(s.content) && parseFloat(s.width) > 0 && parseFloat(s.height) > 0 && (inked(s) || edged(s)); });
const drawnBox = (el, s) => inked(s) || edged(s) || drawsPart(el);
const isMedia = (el) => el.localName.includes("-") || el.matches("img,svg,canvas,video,picture,iframe,object,embed,input,select,textarea,progress,meter");
const climb = (set, el) => { for (let n = el; n && !set.has(n); n = n.parentElement) set.add(n); };
const boxOf = (el) => { const b = el.getBoundingClientRect(); return [b.left, b.top + scrollY, b.right, b.bottom + scrollY].map(Math.round); };
const filled = new Set(), worded = new Set(), boxes = [];
for (const el of document.querySelectorAll("body *")) {
  if (!seen(el)) continue;
  const s = getComputedStyle(el);
  const drawn = drawnBox(el, s);
  if (readable(el, s)) climb(worded, el);
  if (drawn) boxes.push(el);
  if (drawn || isMedia(el)) climb(filled, el);
}
const shapes = boxes.filter((el) => !worded.has(el) && inFirst(el)).map(boxOf);
const busy = {}, busyCounts = {};
for (const el of [...document.querySelectorAll('[aria-busy="true"]')].filter(seen)) {
  const count = (busyCounts[el.localName] = (busyCounts[el.localName] || 0) + 1);
  if (inFirst(el)) busy[`${el.localName} ${count}`] = filled.has(el) || worded.has(el);
}
const first = window.__heFirst || { marks: null, words: new WeakMap() };
const headings = {}, headingCounts = {};
for (const el of [...document.querySelectorAll("h1,h2")].filter(seen)) {
  const count = (headingCounts[el.localName] = (headingCounts[el.localName] || 0) + 1);
  const words = wordsOf(el), was = first.words.get(el) || "";
  if (inFirst(el)) headings[`${el.localName} ${count}`] = { words, shown: hide(words), was, was_shown: hide(was) };
}
const labelOf = (el) => (el.innerText || el.value || el.getAttribute("aria-label") || "").replace(/\\s+/g, " ").trim();
const controls = [...document.querySelectorAll(CONTROLS_JSON)].filter(seen).map((el) => ({ kind: /^(button|link)$/.test(el.getAttribute("role")) ? el.getAttribute("role") : el.localName === "a" ? "link" : "button", framed: framed.has(el), words: labelOf(el), at: hide(labelOf(el)) || el.localName, box: boxOf(el), first: inFirst(el), early: first.words.has(el) }));"""

Finding = dict[str, object]
Frame = dict[str, object]
type StateMeasure = Callable[[], tuple[list[Finding], bool]]
type Findings = Callable[[], list[Finding]]


class Control(TypedDict):
    kind: str
    framed: bool
    words: str
    at: str
    box: list[int]
    first: bool
    early: bool


def tool_steps(
    tool: str, root: Path, session: str, check_folds: bool = False
) -> tuple[Callable[..., str], StateMeasure, Findings]:
    """A step of the capture's session that fails on a tool error, its page measure, and its fold probe."""
    from browser import measure_page, output_folder, require, run_tool
    from ui_scale import design_scale

    folder = output_folder(root)

    def step(*arguments: str, text: str | None = None) -> str:
        return require(run_tool(tool, folder, session, *arguments, text=text))

    def measure() -> tuple[list[Finding], bool]:
        found, _, has_folds = measure_page(
            tool, folder, session, design_scale(root), check_folds=check_folds
        )
        return found, has_folds

    def probe() -> list[Finding]:
        from ui_fold import fold_findings

        return fold_findings(tool, folder, session)

    return step, measure, probe


def frame_script() -> str:
    """The page's blank flag, the box of each visible frame part keyed by its name and order, whether a script file loaded, whether a data request is held, whether one failed, whether each busy region of the first screen shows anything, the painted boxes with no words there, each button and link, and the words of each h1 and h2 of the first screen, now and before the first data reply."""
    from browser import HIDE_JS

    return (
        FRAME_SCRIPT.replace("SEEN_JS", f"{HIDE_JS}{WORDS_JS}\n{SEEN_JS}")
        .replace("CONTROLS_JSON", json.dumps(CONTROLS))
        .replace("BLANK_JS", BLANK_JS)
        .replace("PARTS_JSON", json.dumps(FRAME_PARTS))
        .replace("CONTENT_JSON", json.dumps(CONTENT))
    )


def page_frame(step: Callable[..., str]) -> Frame:
    return json.loads(json.loads(step("eval", "--stdin", text=frame_script())))


def set_viewport(
    step: Callable[..., str], width: int, state: str | None, *, close: bool = False
) -> None:
    command = ("set", "viewport", str(width), "900")
    if state:
        from browser_indexed_db import CaptureState, try_restore

        if not isinstance(state, CaptureState):
            state = CaptureState(state)
        if close or state.copy is not None:
            step("close")
            state.replaced = True
        if state.copy is None or not try_restore(step, state, state.copy):
            step("--state", state, *command)
            return
    elif close:
        step("close")
    step(*command)


def fresh_open(
    step: Callable[..., str],
    width: int,
    state: str | None,
    origin_url: str | None = None,
) -> None:
    """Start a fresh session at `width` with `--state` reloaded; when `origin_url` is given, land on it with scripts blocked and follow its redirects, then clear what inline code stored in sessionStorage, so the next open runs on the app's origin as a first visit."""
    set_viewport(step, width, state, close=True)
    if origin_url is not None:
        step(*BLOCK_SCRIPTS)
        step("open", origin_url)
        step("wait", "--load", "load")
        step("eval", "sessionStorage.clear()")
        step("network", "unroute", "**")


def frames_before_code(
    step: Callable[..., str],
    url: str,
    state: str | None,
    session: str,
    fresh_widths: bool,
) -> dict[int, Frame]:
    """The page at each width with every script request blocked, taken before any open that lets the browser keep a script file, since a kept file runs past the block."""
    from browser import WIDTHS

    frames: dict[int, Frame] = {}
    for width in WIDTHS:
        fresh = width == WIDTHS[0] or fresh_widths
        set_viewport(
            step,
            width,
            state if fresh else None,
            close=fresh_widths and width != WIDTHS[0],
        )
        if fresh:
            step(*BLOCK_SCRIPTS)
        step("open", url)
        step("wait", "--load", "load")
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
    """A blank page or a missing frame part before the code runs, a frame part that is missing or moved while the data loads, a busy region that shows nothing then, and a heading that shows other words then."""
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
    return found + moved + empty_busy(loading) + changed_headings(loading, loaded)


def empty_busy(held: Frame) -> list[Finding]:
    """Each busy region of the held page's first screen that paints nothing."""
    if not held.get("holds"):
        return []
    busy = cast(dict[str, bool], held["busy"])
    return [{"rule": "empty-busy", "at": at} for at, shows in busy.items() if not shows]


def content_controls(frame: Frame) -> list[Control]:
    """The buttons and links that are no frame part."""
    return [
        item for item in cast(list[Control], frame["controls"]) if not item["framed"]
    ]


def has_first_frame(held: Frame, loaded: Frame) -> bool:
    """Whether the loaded page marked its elements before its first data reply; a reply that came before the page drew anything that the held page shows gives no first frame."""
    marks = loaded.get("marks")
    if not held.get("holds") or marks is None:
        return False
    return bool(marks or not (held["headings"] or content_controls(held)))


def loaded_cause(held: Frame, loaded: Frame) -> str:
    """Why the loaded page is not the page that a rule on it names, or an empty text."""
    if not has_first_frame(held, loaded):
        return "no-first-frame"
    return "failed-reply" if loaded.get("failed") else ""


def late_cause(held: Frame, loaded: Frame, empty: Frame | None) -> str:
    """Why `late_controls` cannot judge these pages, or an empty text; `empty` is None when the emptied page was not reached."""
    if cause := loaded_cause(held, loaded):
        return cause
    if empty is None:
        return "empty-not-reached"
    words = {item["words"] for item in content_controls(loaded) if item["first"]}
    fixed = {item["words"] for item in content_controls(empty)}
    return "no-shared-control" if words and not words & fixed else ""


def rules_not_judged(held: Frame, loaded: Frame, empty: Frame | None) -> dict[str, str]:
    """Each rule that reads a page other than the one it names, with the cause; a page with no held data request gives none."""
    if not held.get("holds"):
        return {}
    causes = {
        "changed-heading": loaded_cause(held, loaded),
        "late-control": late_cause(held, loaded, empty),
    }
    return {rule: cause for rule, cause in causes.items() if cause}


def changed_headings(held: Frame, loaded: Frame) -> list[Finding]:
    """Each h1 and h2 element that shows words before the first data reply and other words on the loaded page; a heading with no words is a placeholder."""
    if loaded_cause(held, loaded):
        return []
    headings = cast(dict[str, dict[str, str]], loaded["headings"])
    return [
        {
            "rule": "changed-heading",
            "at": at,
            "held": heading["was_shown"][:30],
            "loaded": heading["shown"][:30],
        }
        for at, heading in headings.items()
        if heading["was"] and heading["words"] not in ("", heading["was"])
    ]


def overlaps(a: Sequence[int], b: Sequence[int]) -> bool:
    return a[0] < b[2] and b[0] < a[2] and a[1] < b[3] and b[1] < a[3]


def was_in_place(control: Control, held: Frame) -> bool:
    """Whether the control is an element of the first frame, or the held page shows a painted box with no words or a control of its kind in its place."""
    boxes = cast(list[list[int]], held["shapes"]) + [
        old["box"]
        for old in cast(list[Control], held["controls"])
        if old["kind"] == control["kind"]
    ]
    return control["early"] or any(overlaps(box, control["box"]) for box in boxes)


def late_controls(held: Frame, loaded: Frame, empty: Frame) -> list[Finding]:
    """Each button and link of the loaded page's first screen that the page with emptied lists shows too, and that had nothing in its place before (`was_in_place`); a frame part is left to `frame_findings`, and controls with the same words are counted."""
    if late_cause(held, loaded, empty):
        return []
    last, fixed = content_controls(loaded), content_controls(empty)
    groups: dict[str, list[Control]] = {}
    for control in last:
        if control["first"]:
            groups.setdefault(control["words"], []).append(control)
    found: list[Finding] = []
    for words, group in groups.items():
        kept = sum(was_in_place(control, held) for control in group)
        shown = min(len(group), sum(control["words"] == words for control in fixed))
        finding: Finding = {"rule": "late-control", "at": group[0]["at"][:30]}
        found += [finding] * (shown - kept)
    return found


StatePage = tuple[bool, list[Finding], Frame]


def settled(
    step: Callable[..., str], storage: bool = False
) -> tuple[int, bool, str, bool]:
    """The open page's HTTP status, blank flag, landing place and settle-limit flag once it is still."""
    status, blank, landed, limited = json.loads(
        json.loads(step("eval", "--stdin", text=settle_script(storage)))
    )
    return int(status), bool(blank), str(landed), bool(limited)


def settled_after_moves(
    step: Callable[..., str], storage: bool = False
) -> tuple[int, bool, str, bool]:
    """`settled` for a page that may move to another page while it settles, as an app does after a failed session request."""
    for _ in range(MOVES):
        try:
            return settled(step, storage)
        except ValueError as error:
            if "navigated" not in str(error):
                raise
            step("wait", "--load", "load")
    return settled(step, storage)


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
    step: Callable[..., str],
    url: str,
    setup: tuple[str, ...],
    mode: str,
    on_miss: Callable[[str], None] | None = None,
) -> tuple[bool, str] | None:
    """Open the page after `setup` and return its blank flag and landing place; the mode key lives on the current page's origin, so a page that moved to another origin takes it on a second try, and None means the key never reached the page."""
    landed = url
    for _ in range(2):
        if setup:
            step(*setup)
        step("open", url)
        step("wait", "--load", "load")
        _, blank, landed, _ = settled_after_moves(step)
        if not mode or json.loads(step("eval", MODE)) == mode:
            return blank, landed
    if on_miss is not None:
        on_miss(landed)
    return None


def held_page(
    step: Callable[..., str],
    measure: Callable[[], list[Finding]],
    url: str,
    width: int,
    session: str,
    fresh: bool,
    state: str | None,
    on_miss: Callable[[str], None],
) -> tuple[bool, Frame, list[Finding], str]:
    """Open the page with its data requests held; its blank flag, frame parts, findings and text."""
    if fresh:
        fresh_open(step, width, state, url)
    else:
        step("set", "viewport", str(width), "900")
    held = state_open(step, url, ("eval", HOLD_ON), "hold", on_miss)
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


def loaded_open(
    step: Callable[..., str],
    url: str,
    width: int,
    fresh: bool,
    state: str | None,
) -> tuple[str, bool]:
    """Open the page and wait for its load event and a still layout, not for network idle: a payment, chat or analytics frame keeps a connection open."""
    if fresh:
        fresh_open(step, width, state)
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


def _wait_ready(
    step: Callable[..., str],
    opened: tuple[bool, str] | None,
    wait_steps: Sequence[Sequence[str]],
) -> tuple[bool, str] | None:
    """Apply wait-only readiness steps with a bounded timeout on empty and error opens; None when a numeric wait is longer than that bound, a selector never appears or the page navigates away."""
    if opened is None or not wait_steps:
        return opened
    limit = RETRY_WAITS * 1000
    for wait_step in wait_steps:
        target = wait_step[1]
        if target.isdigit():
            if int(target) > limit:
                return None
            step("wait", target)
            continue
        script = WAIT_READY_JS.replace("SEL_JSON", json.dumps(target)).replace(
            "WAIT_MS", str(limit)
        )
        try:
            ready = bool(json.loads(step("eval", "--stdin", text=script)))
        except ValueError as error:
            if "navigated" not in str(error):
                raise
            return None
        if not ready:
            return None
    _, blank, landed, _ = settled_after_moves(step)
    return blank, landed


def _judge_state(
    step: Callable[..., str],
    measure: Callable[[], tuple[list[Finding], bool]],
    landed: str,
    probe: Callable[[], list[Finding]],
    page: tuple[bool, str] | None,
    state: str,
) -> StatePage | None:
    if page is None or page[1] != landed:
        return None
    frames: list[Frame] = []

    def framed() -> tuple[list[Finding], bool]:
        if state == "empty":
            frames.append(page_frame(step))
        return measure()

    found = measured_in_place(step, framed, landed, probe)
    return None if found is None else (page[0], found, frames[0] if frames else {})


def state_pages(
    step: Callable[..., str],
    measure: Callable[[], tuple[list[Finding], bool]],
    url: str,
    places: dict[int, tuple[Path, str, str]],
    probe: Callable[[], list[Finding]],
    wait_steps: Sequence[Sequence[str]],
    auth_state: str | None,
) -> dict[int, dict[str, StatePage | None]]:
    """At each width, the page with every data request failed, then with every list in its JSON data replies emptied; taken after every loaded capture, so a page that signs out or keeps the empty list cannot change them, and the error first, so a kept empty list cannot show in it. A page that lands elsewhere than the loaded page, never reaches its wait step, never moves past the held page or leaves while it is measured is None."""
    pages: dict[int, dict[str, StatePage | None]] = {width: {} for width in places}
    if not wait_steps:
        step(*FAIL_DATA)
    for state, setup in (("error", ()), ("empty", EMPTY_ON)):
        for width, (_, landed, held) in places.items():
            if wait_steps:
                fresh_open(step, width, auth_state, url if setup else None)
                if not setup:
                    step(*FAIL_DATA)
            else:
                step("set", "viewport", str(width), "900")
            opened = state_open(step, url, setup, state if setup else "")
            page = past_held(step, _wait_ready(step, opened, wait_steps), held)
            pages[width][state] = _judge_state(
                step, measure, landed, probe, page, state
            )
        if not setup and not wait_steps:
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
    frames: dict[int, Frame],
) -> None:
    """Add each reached state page's findings to the record of its width, and the late controls once the emptied page is reached; name in the record and on the screen each state not reached, such as a sign-in page after a failed session request, so it is neither judged nor passed unseen, and do the same for each rule that did not judge the page (`rules_not_judged`)."""
    for width, (record, _, _) in places.items():
        payload = json.loads(record.read_text())
        loaded = [item for item in payload["findings"] if "state" not in item]
        kept = cast(dict[str, Frame], frames[width])
        emptied = pages[width].get("empty")
        causes = rules_not_judged(
            kept["held"], kept["loaded"], emptied[2] if emptied else None
        )
        if causes:
            payload["load_rules_not_judged"] = causes
            named = [f"{rule} ({cause})" for rule, cause in causes.items()]
            print(
                f"browser: {' and '.join(named)} at width {width} did not judge the page; "
                "its record names each",
                file=sys.stderr,
            )
        missed: list[str] = []
        for state, page in pages[width].items():
            if page is None:
                missed.append(state)
            else:
                blank, found, frame = page
                payload["findings"] += state_extra(state, blank, found, loaded)
                if state == "empty":
                    payload["findings"] += late_controls(
                        kept["held"], kept["loaded"], frame
                    )
        if missed:
            payload["states_not_reached"] = missed
            print(
                f"browser: the {' and '.join(missed)} state at width {width} left the page, "
                "never reached its wait step or never moved past the held page, so its "
                "faults were not measured; "
                "its record names it",
                file=sys.stderr,
            )
        record.write_text(json.dumps(payload, indent=2) + "\n")


def state_only(
    state: str, found: list[Finding], loaded: list[Finding]
) -> list[Finding]:
    """The state page's position-backed findings and its extra findings beyond the loaded page, marked with the state."""
    seen = Counter(
        json.dumps(item, sort_keys=True)
        for item in loaded
        if not item.get("element_path")
    )
    extra: list[Finding] = []
    for item in found:
        if not item.get("element_path"):
            key = json.dumps(item, sort_keys=True)
            if seen[key]:
                seen[key] -= 1
                continue
        extra.append({**item, "state": state})
    return extra
