"""The states of a capture: the frame parts before the page's code runs, while its data requests are held and when it is loaded, the page with empty and with failed data replies, and the findings from comparing them."""

import json
import sys
from collections import Counter
from collections.abc import Callable, Sequence
from pathlib import Path
from typing import NamedTuple, cast

from ui_flash import BUSY
from ui_requests import BLANK_JS, HOLD_KEY, PLACE_JS, settle_script

BLOCK_SCRIPTS = ("network", "route", "**", "--abort", "--resource-type", "script")
FAIL_DATA = ("network", "route", "**", "--abort", "--resource-type", "xhr,fetch")
HOLD_ON = f"sessionStorage.setItem({json.dumps(HOLD_KEY)}, 'hold')"
EMPTY_ON = ("eval", f"sessionStorage.setItem({json.dumps(HOLD_KEY)}, 'empty')")
MODE = "window.__heMode || ''"
PAGE_TEXT = "document.body ? document.body.innerText : ''"
QUIET_MS = 5000
TEXT_AND_REQUESTS = (
    f"[{PAGE_TEXT}, (window.__heRequests || []).filter((entry) => !entry.prefetch"
    f" && (!entry.end || performance.now() - entry.start < {QUIET_MS})).length]"
)
VIEW_SCRIPT = (
    "((shown) => { const all = (root) => [...root.querySelectorAll('*')]"
    ".flatMap((el) => (el.shadowRoot ? [el, ...all(el.shadowRoot)] : [el]));"
    " const drawn = (el) => el.offsetWidth && el.offsetHeight && shown(el);"
    " const place = (el) => { let x = 0, y = 0; for (let box = el; box; box = box.offsetParent) { x += box.offsetLeft; y += box.offsetTop; } return [x, y]; };"
    " const key = (el) => [el.localName, ...place(el), el.offsetWidth, el.offsetHeight].join(' ');"
    " const spun = new Set(document.getAnimations().filter((run) => run.playState === 'running'"
    " && run.effect && run.effect.getComputedTiming().iterations === Infinity).map((run) => run.effect.target));"
    " const seen = document.body ? all(document.body) : [];"
    " const name = (el) => (el.id ? `${el.localName}#${el.id}` : [el.localName,"
    " ...['role', 'aria-label', 'aria-labelledby', 'class'].map((key) => el.getAttribute(key))].join('|'));"
    " const roots = [document.documentElement, document.body].filter(Boolean);"
    f" const marks = [...roots, ...seen].filter((el) => (el.matches({json.dumps(BUSY)}) || spun.has(el)) && shown(el)).map(name);"
    " return RESULT; })((el) => el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }))"
)
LAYOUT = (
    "seen.filter(drawn).map(key).join('|').split('')"
    ".reduce((hash, letter) => (hash * 31 + letter.charCodeAt(0)) | 0, 0)"
)
BONES = (
    "(() => { const clear = (color) => /^rgba\\(.*,\\s*0\\)$|\\/\\s*0\\)$/.test(color);"
    " const painted = (style) => !clear(style.backgroundColor) || style.backgroundImage !== 'none'"
    " || ['Top', 'Right', 'Bottom', 'Left'].some((side) => parseFloat(style[`border${side}Width`]) && !clear(style[`border${side}Color`]));"
    " return seen.filter((el) => !el.children.length && !el.textContent.trim() && drawn(el)"
    " && painted(getComputedStyle(el))).map(name); })()"
)
HELD = VIEW_SCRIPT.replace("RESULT", f"[{LAYOUT}, marks, {BONES}]")
VIEW = VIEW_SCRIPT.replace("RESULT", f"[{LAYOUT}, marks]")
LOADED = VIEW_SCRIPT.replace("RESULT", f"[marks, {BONES}]")
MARKS = VIEW_SCRIPT.replace("RESULT", "marks")
RETRY_WAITS = 8
NOT_SHOWN = {"error": "failure-not-shown", "empty": "empty-not-shown"}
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


class Held(NamedTuple):
    text: str
    layout: int
    marks: list[str]
    loaded: list[str] | None
    loading: bool
    bones: tuple[str, ...] = ()


type StateMeasure = Callable[[], tuple[list[Finding], bool]]
type Findings = Callable[[], list[Finding]]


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
    """The page's blank flag, the box of each visible frame part keyed by its name and order, and whether a script file loaded."""
    return (
        FRAME_SCRIPT.replace("BLANK_JS", BLANK_JS)
        .replace("PARTS_JSON", json.dumps(FRAME_PARTS))
        .replace("CONTENT_JSON", json.dumps(CONTENT))
    )


def page_frame(step: Callable[..., str]) -> Frame:
    return json.loads(json.loads(step("eval", "--stdin", text=frame_script())))


def fresh_open(
    step: Callable[..., str],
    width: int,
    state: str | None,
    origin_url: str | None = None,
) -> None:
    """Start a fresh session at `width` with `--state` reloaded; when `origin_url` is given, land on it with scripts blocked and follow its redirects, then clear what inline code stored in sessionStorage, so the next open runs on the app's origin as a first visit."""
    step("close")
    saved = ["--state", state] if state else []
    step(*saved, "set", "viewport", str(width), "900")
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

    saved = ["--state", state] if state else []
    frames: dict[int, Frame] = {}
    for width in WIDTHS:
        fresh = width == WIDTHS[0] or fresh_widths
        if fresh_widths and width != WIDTHS[0]:
            step("close")
        for arguments in (
            (*(saved if fresh else []), "set", "viewport", str(width), "900"),
            *([BLOCK_SCRIPTS] if fresh else []),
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
    fresh: bool,
    state: str | None,
) -> tuple[bool, Frame, list[Finding], Held]:
    """Open the page with its data requests held; its blank flag, frame parts, findings, and its text and `HELD` view, a loading view unless blank until `loading_view` reads it against the loaded page."""
    if fresh:
        fresh_open(step, width, state, url)
    else:
        step("set", "viewport", str(width), "900")
    held = state_open(step, url, ("eval", HOLD_ON), "hold")
    if held is None:
        raise ValueError(
            f"the capture could not hold the page's data requests at width {width}; "
            f"close session {session} and capture again"
        )
    loading, found = page_frame(step), measure()
    layout, marks, bones = json.loads(step("eval", HELD))
    view = Held(
        json.loads(step("eval", PAGE_TEXT)),
        layout,
        marks,
        [],
        not held[0],
        tuple(bones),
    )
    return held[0], loading, found, view


def loading_view(step: Callable[..., str], held: Held, limited: bool) -> Held:
    """The held page read against the open loaded page: it keeps only the loading marks and skeleton bones (painted boxes with no text) that the loaded page lacks, and is a loading view only with one of them; a loaded page still busy at the settle limit is no reference, so its loaded marks are unknown (None)."""
    if limited:
        return held._replace(loaded=None)
    loaded, kept = json.loads(step("eval", LOADED))
    marks = [mark for mark in held.marks if mark not in loaded]
    bones = tuple(bone for bone in held.bones if bone not in kept)
    return held._replace(
        marks=marks,
        bones=bones,
        loaded=loaded,
        loading=held.loading and bool(marks or bones),
    )


def state_view(held: Held, state: str) -> Held:
    """The held view a state open is read against: skeleton bones count only in the failed open, where a kept first view hides the failure; an empty reply may keep a first-view notice with painted boxes, so the empty open counts loading marks only."""
    if state == "error" or held.loaded is None:
        return held
    return held._replace(bones=(), loading=held.loading and bool(held.marks))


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
    step: Callable[..., str], opened: tuple[bool, str] | None, held: Held
) -> tuple[bool, str] | None:
    """Wait while the page still shows the held loading view, as an app that retries a failed request does, and return its blank flag and landing place; None when it never moved past it. A held page that is no loading view, a page that left that view, or a page with no data request pending or started in the last `QUIET_MS`, is not waited on, so a blank state page is judged as blank, a static page costs no wait and a quiet page goes to `kept_view`."""
    for _ in range(RETRY_WAITS):
        if not still_held(step, opened, held):
            return opened
        step("wait", "1000")
        _, blank, landed, _ = settled_after_moves(step)
        opened = (blank, landed)
    return None if still_held(step, opened, held) else opened


def still_held(
    step: Callable[..., str], opened: tuple[bool, str] | None, held: Held
) -> bool:
    if opened is None or not held.loading:
        return False
    text, requests = json.loads(step("eval", TEXT_AND_REQUESTS))
    return requests > 0 and in_loading_view(step, held, text)


def in_loading_view(step: Callable[..., str], held: Held, text: str) -> bool:
    """Whether the open page with `text` still shows the held loading view: the held text with a mark the loaded page lacks, or with no loading mark on the held page and the held layout; with unknown loaded marks, the held text alone."""
    if not held.loading or text != held.text:
        return False
    if held.loaded is None:
        return True
    loaded = held.loaded
    if held.marks:
        return any(mark not in loaded for mark in json.loads(step("eval", MARKS)))
    layout, marks = json.loads(step("eval", VIEW))
    return layout == held.layout or any(mark not in loaded for mark in marks)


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
) -> StatePage | None:
    if page is None or page[1] != landed:
        return None
    found = measured_in_place(step, measure, landed, probe)
    return None if found is None else (page[0], found)


def kept_view(
    step: Callable[..., str],
    state: str,
    held: Held,
    page: tuple[bool, str] | None,
    landed: str,
) -> StatePage | None:
    """A state page that went quiet on the held loading view (`in_loading_view`), so the user still sees loading; None for any other page, and when the loaded marks are unknown."""
    if page is None or page[1] != landed or not held.loading or held.loaded is None:
        return None
    if not in_loading_view(step, held, json.loads(step("eval", PAGE_TEXT))):
        return None
    return page[0], [{"rule": NOT_SHOWN[state], "at": "page"}]


def state_page(
    step: Callable[..., str],
    judge: Callable[[tuple[bool, str] | None], StatePage | None],
    state: str,
    opened: tuple[bool, str] | None,
    places: tuple[Sequence[Sequence[str]], Held, str],
) -> StatePage | None:
    """One state open after its setup: a reached wait selector counts as moved past the held page; else the held wait, then the not-shown fault or the measure."""
    wait_steps, held, landed = places
    held = state_view(held, state)
    ready = _wait_ready(step, opened, wait_steps)
    if ready is not None and any(not wait[1].isdigit() for wait in wait_steps):
        return judge(ready)
    page = past_held(step, ready, held)
    return kept_view(step, state, held, page, landed) or judge(page)


def state_pages(
    step: Callable[..., str],
    measure: Callable[[], tuple[list[Finding], bool]],
    url: str,
    places: dict[int, tuple[Path, str, Held]],
    probe: Callable[[], list[Finding]],
    wait_steps: Sequence[Sequence[str]],
    auth_state: str | None,
) -> dict[int, dict[str, StatePage | None]]:
    """At each width, the page with every data request failed, then with every list in its JSON data replies emptied; taken after every loaded capture, so a page that signs out or keeps the empty list cannot change them, and the error first, so a kept empty list cannot show in it. A page that goes quiet on the held loading view gets its not-shown fault. A page that lands elsewhere than the loaded page, never reaches its wait step, keeps sending requests on the held page or leaves while it is measured is None."""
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
            pages[width][state] = state_page(
                step,
                lambda page, landed=landed: _judge_state(
                    step, measure, landed, probe, page
                ),
                state,
                opened,
                (wait_steps, held, landed),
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
    places: dict[int, tuple[Path, str, Held]],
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
