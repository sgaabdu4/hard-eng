"""The browser drag probe: a frame log that a real mouse drag fills, and the judge that reads it."""

import json
from itertools import pairwise
from typing import TypedDict

Box = list[float]


class Frame(TypedDict):
    down: bool
    pointer: Box | None
    scroll: float
    head: Box | None
    moving: list[Box]
    sibs: list[Box]
    anims: int


Start = TypedDict(
    "Start",
    {
        "item": Box,
        "head": Box | None,
        "list": Box,
        "scroll": float,
        "view": Box,
        "overflow": bool,
        "viewport": float,
        "reduced": bool,
        "image": bool,
    },
)


class Log(TypedDict):
    start: Start
    frames: list[Frame]
    changes: int


STEPS = 20
DRIFT_PX = 8
DRIFT_SHARE = 0.2
ITEM_SHARE = 0.25
TILE_SHARE = 0.5
SETTLE_FRAMES = 40
LOG_JS = r"""(() => {
const item = document.querySelector(ITEM), to = document.querySelector(TO);
if (!item || !to) return JSON.stringify({ missing: !item ? ITEM : TO });
const list = item.parentElement;
let scroller = document.scrollingElement;
for (let n = list; n && n !== document.body; n = n.parentElement) {
  const s = getComputedStyle(n);
  if (/(auto|scroll)/.test(s.overflowY) && n.scrollHeight > n.clientHeight + 1) { scroller = n; break; }
}
const head = document.querySelector("header, h1");
const box = (el) => { const r = el.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; };
const siblings = [...list.children].filter((el) => el !== item);
const start = box(item);
const view = scroller === document.scrollingElement ? [0, 0, innerWidth, innerHeight] : box(scroller);
const log = {
  start: { item: start, head: head && box(head), list: box(list), scroll: scroller.scrollTop, view,
    overflow: scroller.scrollHeight > scroller.clientHeight + 1, viewport: innerHeight,
    reduced: matchMedia("(prefers-reduced-motion: reduce)").matches, image: !!item.querySelector("img") },
  frames: [], changes: 0,
};
let pointer = null, down = false;
const at = (e) => { if (e.isTrusted) pointer = [e.clientX, e.clientY]; };
addEventListener("pointermove", at, true);
addEventListener("pointerdown", (e) => { at(e); if (e.isTrusted) down = true; }, true);
addEventListener("pointerup", (e) => { at(e); if (e.isTrusted) down = false; }, true);
new MutationObserver((records) => { if (down) log.changes += records.length; })
  .observe(list, { subtree: true, childList: true, attributes: true });
const near = (r) => Math.abs(r.width - start[2]) < 2 && Math.abs(r.height - start[3]) < 2;
const tick = () => {
  const moving = [...document.querySelectorAll("body *")]
    .filter((el) => !siblings.includes(el) && near(el.getBoundingClientRect())).map(box);
  log.frames.push({ down, pointer, scroll: scroller.scrollTop, head: head && box(head), moving,
    sibs: siblings.map(box), anims: document.getAnimations().filter((a) => a.playState === "running").length });
  if (log.frames.length < 3000) requestAnimationFrame(tick);
};
requestAnimationFrame(tick);
Object.defineProperty(window, "__heDrag", { value: log, configurable: true });
const centre = (r) => [r[0] + r[2] / 2, r[1] + r[3] / 2];
return JSON.stringify({ from: centre(start), to: centre(box(to)) });
})()"""
READ_JS = "JSON.stringify(window.__heDrag || null)"


def log_script(item: str, to: str) -> str:
    return LOG_JS.replace("ITEM", json.dumps(item)).replace("TO", json.dumps(to))


def path(start: list[float], end: list[float]) -> list[tuple[int, int]]:
    """The pointer stops of one drag: small first steps that start any library's drag, then even steps to the target."""
    return [
        (
            round(start[0] + (end[0] - start[0]) * step / STEPS),
            round(start[1] + (end[1] - start[1]) * step / STEPS),
        )
        for step in range(1, STEPS + 1)
    ]


def _shift(a: list[float], b: list[float]) -> float:
    return max(abs(a[0] - b[0]), abs(a[1] - b[1]))


def _overlap(a: list[float], b: list[float]) -> bool:
    return (
        a[0] < b[0] + b[2]
        and b[0] < a[0] + a[2]
        and a[1] < b[1] + b[3]
        and b[1] < a[1] + a[3]
    )


def _in_edge(y: float, view: list[float], item_height: float) -> bool:
    zone = min(item_height, view[3] / 3)
    return y < view[1] + zone or y > view[1] + view[3] - zone


def _followed(
    frames: list[Frame], offset: list[float]
) -> tuple[int, int, list[float] | None]:
    """How many held frames keep a box at the grab offset from the pointer, of how many, and the box that followed last."""
    held = [(f, p) for f in frames if f["down"] and (p := f["pointer"])][3:]
    kept, last = 0, None
    for frame, pointer in held:
        x, y = pointer[0] - offset[0], pointer[1] - offset[1]
        best = min(frame["moving"], key=lambda b: _shift(b, [x, y]), default=None)
        if best is not None and _shift(best, [x, y]) <= DRIFT_PX:
            kept, last = kept + 1, best
    return kept, len(held), last


def drag_faults(log: Log) -> list[str]:
    """Each way the logged drag breaks the drag rows of ux.md; empty when it passes."""
    start, frames = log["start"], log["frames"]
    item = start["item"]
    faults = []
    if not start["overflow"]:
        faults.append(
            "the list does not overflow the screen; drag over realistic data that does"
        )
    if item[3] > ITEM_SHARE * start["viewport"]:
        faults.append(
            f"the item is {round(item[3])} px high, over a quarter of the "
            f"{start['viewport']} px screen; keep it compact"
        )
    if start["image"] and item[2] > TILE_SHARE * start["list"][2]:
        faults.append(
            "a media item spans most of the list width; reorder media as a grid of tiles"
        )
    grabbed = next((p for f in frames if f["down"] and (p := f["pointer"])), None)
    if grabbed is None:
        return [*faults, "no held pointer frame was logged; the drag did not start"]
    offset = [grabbed[0] - item[0], grabbed[1] - item[1]]
    for frame in frames:
        pointer = frame["pointer"]
        if not frame["down"] or not pointer:
            continue
        if abs(frame["scroll"] - start["scroll"]) > 1 and not _in_edge(
            pointer[1], start["view"], item[3]
        ):
            faults.append(
                "the page scrolled while the pointer was away from the edge (a page jump)"
            )
            break
    still = [f for f in frames if abs(f["scroll"] - start["scroll"]) <= 1]
    if start["head"] and any(
        f["head"] and _shift(f["head"], start["head"]) > 1 for f in still
    ):
        faults.append("the page header or title moved during the drag")
    kept, held, last = _followed(frames, offset)
    if held and kept < (1 - DRIFT_SHARE) * held:
        faults.append(
            f"the item left the pointer in {held - kept} of {held} held frames "
            f"(more than {DRIFT_PX} px from where it was grabbed)"
        )
    if (
        start["head"]
        and last is not None
        and any(f["head"] and _overlap(last, f["head"]) for f in still)
    ):
        faults.append("the dragged item covered the page header or title")
    made_room = log["changes"] > 0 or any(
        f["down"]
        and any(_shift(b, s) > 1 for b, s in zip(f["sibs"], frames[0]["sibs"]))
        for f in still
    )
    if not made_room:
        faults.append("no frame showed siblings making room or a drop marker")
    released = next(
        (
            i
            for i, f in enumerate(frames)
            if i and frames[i - 1]["down"] and not f["down"]
        ),
        None,
    )
    if released is not None:
        after = frames[released : released + SETTLE_FRAMES]
        steps = sum(a["moving"] != b["moving"] for a, b in pairwise(after))
        animated = any(f["anims"] for f in after) or steps > 1
        if start["reduced"] and any(f["anims"] for f in after):
            faults.append("the drop animates under prefers-reduced-motion: reduce")
        elif not start["reduced"] and not animated:
            faults.append("the drop jumps into place with no animation")
    return faults
