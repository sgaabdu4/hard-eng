"""The browser drag probe: a real mouse drag over each frame, judged against the drag rows of ux.md."""

import json
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest
from test_browser import page, plain_step, session
from ui_drag_probe import drag_faults

ITEM = [16.0, 200.0, 300.0, 56.0]
HEAD = [0.0, 0.0, 390.0, 60.0]


def frame(
    down: bool,
    pointer: list[float] | None,
    moving: list[list[float]],
    scroll: float = 0,
    sibs: list[list[float]] | None = None,
    anims: int = 0,
) -> dict[str, object]:
    return {
        "down": down,
        "pointer": pointer,
        "scroll": scroll,
        "head": HEAD,
        "moving": moving,
        "sibs": sibs or [[16.0, 256.0, 300.0, 56.0]],
        "anims": anims,
    }


def good_log() -> dict[str, Any]:
    frames = [frame(False, None, [ITEM])]
    for step in range(12):
        y = 220.0 + step * 10
        frames.append(
            frame(
                True,
                [40.0, y],
                [ITEM, [16.0, y - 20, 300.0, 56.0]],
                sibs=[[16.0, 200.0, 300.0, 56.0]],
            )
        )
    frames += [frame(False, [40.0, 330.0], [[16.0, 310.0, 300.0, 56.0]], anims=1)] * 3
    return {
        "start": {
            "item": ITEM,
            "head": HEAD,
            "list": [16.0, 60.0, 300.0, 1680.0],
            "scroll": 0,
            "view": [0.0, 0.0, 390.0, 900.0],
            "overflow": True,
            "viewport": 900,
            "reduced": False,
            "image": False,
        },
        "frames": frames,
        "changes": 0,
    }


def test_a_drag_that_keeps_every_rule_passes() -> None:
    assert drag_faults(good_log()) == []


@pytest.mark.parametrize(
    ("first", "fields", "fault"),
    [
        (None, {"overflow": False}, "does not overflow"),
        (None, {"item": [16.0, 200.0, 300.0, 300.0]}, "over a quarter"),
        (None, {"image": True}, "grid of tiles"),
        (2, {"scroll": 400}, "page jump"),
        (0, {"moving": [ITEM]}, "left the pointer"),
        (0, {"sibs": [[16.0, 256.0, 300.0, 56.0]]}, "making room"),
        (0, {"anims": 0}, "no animation"),
        (None, {"reduced": True}, "reduced-motion"),
        (4, {"head": [0.0, -30.0, 390.0, 60.0]}, "header or title moved"),
    ],
    ids=[
        "no overflow",
        "tall item",
        "media rows",
        "page jump",
        "item stays behind",
        "no room made",
        "no drop animation",
        "motion under reduced motion",
        "header moves",
    ],
)
def test_each_broken_rule_is_a_fault(
    first: int | None, fields: dict[str, object], fault: str
) -> None:
    """Fields with no first frame change the drag's start; otherwise they change each frame from `first` on."""
    log = good_log()
    if first is None:
        log["start"].update(fields)
    else:
        for item in log["frames"][first:]:
            item.update(fields)
    assert [item for item in drag_faults(log) if fault in item]


def test_scrolling_in_the_edge_zone_is_no_page_jump() -> None:
    log = good_log()
    frames = log["frames"]
    frames[-4].update(pointer=[40.0, 880.0], scroll=120)
    assert not [item for item in drag_faults(log) if "page jump" in item]


GOOD = """<style>body{margin:0;font:16px sans-serif}header{position:sticky;top:0;height:60px;background:#fff;z-index:5}
ul{list-style:none;margin:0;padding:0 16px;position:relative}li{height:56px;border-bottom:1px solid #ccc;background:#fff;
transition:translate .15s}li.lift{transition:none;position:relative;z-index:3}</style>
<header><h1>Photos</h1></header><ul id=list></ul><script>
const list = document.getElementById("list");
for (let i = 0; i < 30; i++) list.insertAdjacentHTML("beforeend", `<li id=i${i}>Photo ${i}</li>`);
let held = null;
list.addEventListener("pointerdown", (e) => {
  const li = e.target.closest("li"); if (!li) return;
  held = { li, y: e.clientY, from: [...list.children].indexOf(li), over: 0 };
  li.classList.add("lift"); li.setPointerCapture(e.pointerId);
});
list.addEventListener("pointermove", (e) => {
  if (!held) return;
  const dy = e.clientY - held.y; held.li.style.translate = `0 ${dy}px`;
  held.over = Math.round(dy / 56);
  [...list.children].forEach((li, i) => { if (li === held.li) return;
    const d = i - held.from; li.style.translate = d > 0 && d <= held.over ? "0 -56px" : d < 0 && d >= held.over ? "0 56px" : ""; });
});
list.addEventListener("pointerup", () => {
  if (!held) return;
  const { li, from, over } = held; held = null;
  const before = li.getBoundingClientRect().top;
  [...list.children].forEach((el) => { el.style.translate = ""; });
  li.classList.remove("lift");
  const items = [...list.children]; items.splice(from, 1);
  list.insertBefore(li, items[from + over] || null);
  const after = li.getBoundingClientRect().top;
  li.animate([{ translate: `0 ${before - after}px` }, { translate: "0 0" }], 200);
});
</script>"""
BROKEN = (
    GOOD.replace(
        'li.classList.add("lift");', 'li.classList.add("lift"); scrollTo(0, 400);'
    )
    .replace("li.animate(", "void (")
    .replace("transition:translate .15s", "transition:none")
)


@pytest.mark.parametrize(
    ("body", "faults"),
    [(GOOD, []), (BROKEN, ["page jump", "no animation"])],
    ids=["good", "broken"],
)
def test_a_real_mouse_drag_is_judged_frame_by_frame(
    tmp_path: Path, site: str, browser: ModuleType, body: str, faults: list[str]
) -> None:
    page(tmp_path, "drag.html", body)
    name = session()
    plain_step(tmp_path, name, "set", "viewport", "390", "900")
    try:
        plain_step(tmp_path, name, "open", f"{site}/drag.html")
        code = browser.browser_command(
            tmp_path,
            [
                "drag",
                "--session",
                name,
                "--name",
                "photos",
                "--item",
                "#i3",
                "--to",
                "#i7",
            ],
        )
    finally:
        plain_step(tmp_path, name, "close")
    found = json.loads((tmp_path / ".hard-eng/browser/photos-drag.json").read_text())
    assert code == (1 if faults else 0)
    for fault in faults:
        assert [item for item in found["faults"] if fault in item], found["faults"]
    assert len(found["faults"]) >= len(faults)
    assert bool(found["faults"]) == bool(faults), found["faults"]
