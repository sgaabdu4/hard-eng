"""The browser drag probe: a frame log that a real mouse drag fills, and the judge that reads it."""

import argparse
import json
import re
import sys
from itertools import pairwise
from pathlib import Path
from typing import TypedDict

Box = list[float]


class Frame(TypedDict):
    down: bool
    pointer: Box | None
    scroll: float
    page: float
    head: Box | None
    cover: bool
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
    grabbed: Box | None
    changes: int
    native: bool
    order: list[int]


STEPS = 20
DRIFT_PX = 8
DRIFT_SHARE = 0.2
ITEM_SHARE = 0.25
TILE_SHARE = 0.5
SETTLE_FRAMES = 40
LOG_JS = r"""(() => {
const item = document.querySelector(__ITEM__), named = document.querySelector(__TO__);
const grip = item && (__HANDLE__ === null ? item : item.querySelector(__HANDLE__));
if (!item || !named || !grip) return JSON.stringify({ missing: !item ? __ITEM__ : !named ? __TO__ : __HANDLE__ });
const list = item.parentElement;
const to = [...list.children].find((el) => el.contains(named)) || named;
let scroller = document.scrollingElement;
for (let n = list; n && n !== document.body; n = n.parentElement) {
  const s = getComputedStyle(n);
  if (/(auto|scroll)/.test(s.overflowY) && n.scrollHeight > n.clientHeight + 1) { scroller = n; break; }
}
const head = document.querySelector("header, h1");
const box = (el) => { const r = el.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; };
const centre = (r) => [r[0] + r[2] / 2, r[1] + r[3] / 2];
const siblings = [...list.children].filter((el) => el !== item);
const start = box(item), from = centre(box(grip)), aim = box(to);
const target = [aim[0] + from[0] - start[0], aim[1] + from[1] - start[1]];
const view = scroller === document.scrollingElement ? [0, 0, innerWidth, innerHeight] : box(scroller);
const zone = Math.min(start[3], view[3] / 3);
const inside = (p) => p[0] >= 0 && p[0] <= innerWidth && p[1] >= Math.max(0, view[1]) + zone
  && p[1] <= Math.min(innerHeight, view[1] + view[3]) - zone;
if (!inside(from)) return JSON.stringify({ offscreen: __ITEM__ });
if (!inside(target)) return JSON.stringify({ offscreen: __TO__ });
const media = [...item.querySelectorAll("img, video, canvas")]
  .some((el) => { const r = el.getBoundingClientRect(); return r.width * r.height >= start[2] * start[3] / 2; });
const text = item.textContent;
const log = {
  start: { item: start, head: head && box(head), list: box(list), scroll: scroller.scrollTop, view,
    overflow: list.scrollHeight > list.clientHeight + 1
      || list.getBoundingClientRect().bottom - view[1] + scroller.scrollTop > view[3] + 1,
    viewport: innerHeight, reduced: matchMedia("(prefers-reduced-motion: reduce)").matches, image: media },
  frames: [], grabbed: null, changes: 0, native: false, order: [[...list.children].indexOf(item), -1, [...list.children].indexOf(to)],
};
let pointer = null, down = false, ticking = true;
const at = (e) => { if (e.isTrusted && (e.clientX || e.clientY)) pointer = [e.clientX, e.clientY]; };
const on = {
  pointermove: at, dragover: at, drag: at,
  pointerdown: (e) => { at(e); if (e.isTrusted) { down = true; if (!log.grabbed && (e.clientX || e.clientY)) log.grabbed = [e.clientX, e.clientY]; } },
  pointerup: (e) => { at(e); if (e.isTrusted) down = false; },
  dragstart: (e) => { if (e.isTrusted) log.native = true; },
  dragend: (e) => { if (e.isTrusted) down = false; },
};
for (const [type, run] of Object.entries(on)) addEventListener(type, run, true);
const watch = new MutationObserver((records) => {
  if (down) log.changes += records.filter((r) => [...r.addedNodes].some((n) => n.nodeType === 1)).length;
});
watch.observe(list, { subtree: true, childList: true });
const near = (r) => Math.abs(r.width - start[2]) < 2 && Math.abs(r.height - start[3]) < 2;
const ours = (a) => { const t = a.effect && a.effect.target; return !!t && (list.contains(t) || near(t.getBoundingClientRect())); };
const covered = () => {
  const r = head.getBoundingClientRect();
  return [0.25, 0.5, 0.75].some((f) => {
    const el = document.elementFromPoint(r.left + r.width * f, r.bottom - 2);
    return !!el && !head.contains(el);
  });
};
const tick = () => {
  if (!ticking) return;
  const moving = [...document.querySelectorAll("body *")]
    .filter((el) => !siblings.includes(el) && near(el.getBoundingClientRect())).map(box);
  log.frames.push({ down, pointer, scroll: scroller.scrollTop, page: scrollY, head: head && box(head),
    cover: !!head && covered(), moving,
    sibs: siblings.map(box), anims: document.getAnimations().filter((a) => a.playState === "running" && ours(a)).length });
  if (log.frames.length < 3000) requestAnimationFrame(tick);
};
requestAnimationFrame(tick);
const finish = () => {
  ticking = false;
  watch.disconnect();
  for (const [type, run] of Object.entries(on)) removeEventListener(type, run, true);
  delete window.__heDrag;
  log.order[1] = item.isConnected ? (item.parentElement === list ? [...list.children].indexOf(item) : -1)
    : [...list.children].findIndex((el) => el.textContent === text);
  return log;
};
Object.defineProperty(window, "__heDrag", { value: finish, configurable: true });
return JSON.stringify({ from, to: target });
})()"""
READ_JS = "JSON.stringify(window.__heDrag ? window.__heDrag() : null)"
PLACEHOLDER = re.compile(r"__(ITEM|TO|HANDLE)__")


def log_script(item: str, to: str, handle: str | None = None) -> str:
    values = {"ITEM": item, "TO": to, "HANDLE": handle}
    return PLACEHOLDER.sub(lambda found: json.dumps(values[found[1]]), LOG_JS)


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


def _followed(frames: list[Frame], offset: list[float]) -> tuple[int, int]:
    """How many held frames there are, and how many keep a box at the grab offset from the pointer."""
    held = [(f, p) for f in frames if f["down"] and (p := f["pointer"])][3:]
    kept = 0
    for frame, pointer in held:
        x, y = pointer[0] - offset[0], pointer[1] - offset[1]
        if any(_shift(b, [x, y]) <= DRIFT_PX for b in frame["moving"]):
            kept += 1
    return len(held), kept


def _jumped(a: Frame, b: Frame, start: Start) -> bool:
    """The page or the list scrolled between two frames while the held pointer was away from that scroller's edge."""
    pointer = b["pointer"]
    if not b["down"] or not pointer:
        return False
    page = [0.0, 0.0, 0.0, start["viewport"]]
    return (
        abs(b["page"] - a["page"]) > 1
        and not _in_edge(pointer[1], page, start["item"][3])
    ) or (
        abs(b["scroll"] - a["scroll"]) > 1
        and not _in_edge(pointer[1], start["view"], start["item"][3])
    )


def _start_faults(start: Start) -> list[str]:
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
    return faults


def _held_faults(log: Log, grabbed: Box) -> list[str]:
    start, frames = log["start"], log["frames"]
    item = start["item"]
    offset = [grabbed[0] - item[0], grabbed[1] - item[1]]
    faults = []
    pairs = list(pairwise(frames))
    if any(_jumped(a, b, start) for a, b in pairs):
        faults.append(
            "the page scrolled while the pointer was away from the edge (a page jump)"
        )
    if any(
        a["head"]
        and b["head"]
        and abs(b["page"] - a["page"]) <= 1
        and abs(b["scroll"] - a["scroll"]) <= 1
        and _shift(a["head"], b["head"]) > 1
        for a, b in pairs
    ):
        faults.append("the page header or title moved during the drag")
    if not log["native"]:
        held, kept = _followed(frames, offset)
        if held and kept < (1 - DRIFT_SHARE) * held:
            faults.append(
                f"the item left the pointer in {held - kept} of {held} held frames "
                f"(more than {DRIFT_PX} px from where it was grabbed)"
            )
    if any(
        f["down"]
        and f["cover"]
        and (head := f["head"])
        and any(_overlap(b, head) for b in f["moving"])
        for f in frames
    ):
        faults.append("the dragged item covered the page header or title")
    return faults


def _room_made(log: Log) -> bool:
    start, frames = log["start"], log["frames"]
    still = [
        f
        for f in frames
        if abs(f["scroll"] - start["scroll"]) <= 1
        and abs(f["page"] - frames[0]["page"]) <= 1
    ]
    return log["changes"] > 0 or any(
        f["down"]
        and any(_shift(b, s) > 1 for b, s in zip(f["sibs"], frames[0]["sibs"]))
        for f in still
    )


def _drop_faults(log: Log) -> list[str]:
    start, frames = log["start"], log["frames"]
    faults = []
    released = next(
        (
            i
            for i, f in enumerate(frames)
            if i and frames[i - 1]["down"] and not f["down"]
        ),
        None,
    )
    if released is None:
        faults.append("no release was logged; the drag never dropped")
    else:
        after = frames[released : released + SETTLE_FRAMES]
        steps = sum(a["moving"] != b["moving"] for a, b in pairwise(after))
        animated = any(f["anims"] for f in after) or steps > 1
        if start["reduced"] and animated:
            faults.append("the drop animates under prefers-reduced-motion: reduce")
        elif not start["reduced"] and not animated:
            faults.append("the drop jumps into place with no animation")
    was, now, aim = log["order"]
    if was == now:
        faults.append("the drop left the item in its old place")
    elif aim >= 0 and now != aim:
        faults.append(
            f"the drop put the item at place {now}, not the target's place {aim}"
        )
    return faults


def drag_faults(log: Log) -> list[str]:
    """Each way the logged drag breaks the Drag row of ux.md; empty when it passes."""
    faults = _start_faults(log["start"])
    frames = log["frames"]
    grabbed = log["grabbed"]
    if grabbed is None or not any(f["down"] and f["pointer"] for f in frames):
        return [*faults, "no held pointer frame was logged; the drag did not start"]
    faults += _held_faults(log, grabbed)
    if not _room_made(log):
        faults.append("no frame showed siblings making room or a drop marker")
    return faults + _drop_faults(log)


def drag(root: Path, argv: list[str]) -> int:
    """Drag one item of the open page to another with real mouse steps, and judge every frame of it."""
    from browser import ensure_tool, limit_sessions, output_folder, require, run_tool
    from browser_notes import note_navigation

    parser = argparse.ArgumentParser(prog="hard-eng.py browser drag")
    parser.add_argument("--session", required=True)
    parser.add_argument("--name", required=True)
    parser.add_argument("--item", required=True)
    parser.add_argument("--to", required=True)
    parser.add_argument("--handle")
    args = parser.parse_args(argv)
    tool, folder = ensure_tool(), output_folder(root)
    limit_sessions(tool, folder, args.session)
    session = args.session

    def step(*arguments: str) -> str:
        return require(run_tool(tool, folder, session, *arguments))

    script = log_script(args.item, args.to, args.handle)
    reply = json.loads(json.loads(step("eval", script)))
    if "missing" in reply:
        raise ValueError(f"no element on the open page matches {reply['missing']}")
    if "offscreen" in reply:
        raise ValueError(
            f"{reply['offscreen']} is off screen or at its edge, where auto-scroll "
            "moves the list; drag between items in the middle of the screen"
        )
    start = [str(round(value)) for value in reply["from"]]
    note_navigation(folder, session, "drag")
    step("mouse", "move", *start)
    step("mouse", "down")
    for x, y in path(reply["from"], reply["to"]):
        step("mouse", "move", str(x), str(y))
    step("mouse", "up")
    step("wait", "800")
    log = json.loads(json.loads(step("eval", READ_JS)))
    faults = drag_faults(log)
    record = folder / f"{args.name}-drag.json"
    record.write_text(json.dumps({"faults": faults, "start": log["start"]}, indent=2))
    print(record)
    for fault in faults:
        print(f"drag: {fault}", file=sys.stderr)
    return 1 if faults else 0
