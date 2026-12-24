"""The browser drag probe: a real mouse drag over each frame, judged against the Drag row of ux.md."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import page, plain_step, session
from ui_drag_probe import READ_JS, Frame, Log, drag_faults, log_script

ITEM = [16.0, 200.0, 300.0, 56.0]
HEAD = [0.0, 0.0, 390.0, 60.0]


def frame(
    down: bool,
    pointer: list[float] | None,
    moving: list[list[float]],
    scroll: float = 0,
    sibs: list[list[float]] | None = None,
    anims: int = 0,
    cover: bool = False,
) -> Frame:
    return {
        "down": down,
        "pointer": pointer,
        "scroll": scroll,
        "page": 0,
        "head": HEAD,
        "cover": cover,
        "moving": moving,
        "sibs": sibs or [[16.0, 256.0, 300.0, 56.0]],
        "anims": anims,
    }


def good_log() -> Log:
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
        "grabbed": [40.0, 220.0],
        "changes": 0,
        "native": False,
        "order": [0, 1, 1],
        "markers": [],
        "grown": [0, 0],
    }


def test_a_drag_that_keeps_every_rule_passes() -> None:
    assert drag_faults(good_log()) == []


def test_a_fast_drag_uses_the_pointerdown_grab_point_before_first_raf(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    del browser
    log = good_log()
    log["frames"] = [
        frame(False, None, [ITEM]),
        *[
            frame(
                True,
                [40.0, 232.0 + step * 10],
                [ITEM, [16.0, 212.0 + step * 10, 300.0, 56.0]],
                sibs=[[16.0, 200.0, 300.0, 56.0]],
            )
            for step in range(12)
        ],
        *[frame(False, [40.0, 342.0], [[16.0, 322.0, 300.0, 56.0]], anims=1)] * 3,
    ]
    assert drag_faults(log) == []

    no_grab = good_log()
    no_grab["grabbed"] = None
    assert any("no held pointer frame" in fault for fault in drag_faults(no_grab))

    no_held = good_log()
    no_held["frames"] = []
    assert any("no held pointer frame" in fault for fault in drag_faults(no_held))

    page(tmp_path, "grab.html", GOOD)
    name = session()
    plain_step(tmp_path, name, "set", "viewport", "390", "900")
    try:
        plain_step(tmp_path, name, "open", f"{site}/grab.html")
        reply = json.loads(
            json.loads(plain_step(tmp_path, name, "eval", log_script("#i3", "#i7")))
        )
        x, y = (round(value) for value in reply["from"])
        plain_step(tmp_path, name, "mouse", "move", str(x), str(y))
        plain_step(tmp_path, name, "mouse", "down")
        plain_step(tmp_path, name, "mouse", "move", str(x), str(y + 12))
        plain_step(tmp_path, name, "mouse", "up")
        recorded = json.loads(json.loads(plain_step(tmp_path, name, "eval", READ_JS)))
    finally:
        plain_step(tmp_path, name, "close")
    assert recorded["grabbed"] == [x, y]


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
        (2, {"page": 400}, "page jump"),
        (13, {"down": True}, "no release"),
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
        "page jumps behind a list scroller",
        "no release",
    ],
)
def test_each_broken_rule_is_a_fault(
    first: int | None, fields: dict[str, object], fault: str
) -> None:
    """Fields with no first frame change the drag's start; otherwise they change each frame from `first` on."""
    log = json.loads(json.dumps(good_log()))
    if first is None:
        log["start"].update(fields)
    else:
        for item in log["frames"][first:]:
            item.update(fields)
    assert [item for item in drag_faults(log) if fault in item]


def test_scrolling_in_the_edge_zone_is_no_page_jump() -> None:
    log = good_log()
    log["frames"][-4] = frame(True, [40.0, 880.0], [ITEM], scroll=120)
    assert not [item for item in drag_faults(log) if "page jump" in item]


def test_coming_back_from_the_edge_after_a_scroll_is_no_page_jump() -> None:
    log = good_log()
    log["frames"][-5] = frame(True, [40.0, 880.0], [ITEM], scroll=120)
    log["frames"][-4] = frame(True, [40.0, 330.0], [ITEM], scroll=120)
    assert not [item for item in drag_faults(log) if "page jump" in item]


@pytest.mark.parametrize("native", [False, True], ids=["pointer drag", "native drag"])
def test_an_item_painted_over_the_header_mid_drag_is_a_fault(native: bool) -> None:
    log = good_log()
    log["native"] = native
    log["frames"][6] = frame(
        True, [40.0, 40.0], [ITEM, [16.0, 20.0, 300.0, 56.0]], cover=True
    )
    assert [item for item in drag_faults(log) if "covered" in item]


def test_an_item_under_a_sticky_header_does_not_cover_it() -> None:
    log = good_log()
    log["frames"][6] = frame(True, [40.0, 40.0], [ITEM, [16.0, 20.0, 300.0, 56.0]])
    assert not [item for item in drag_faults(log) if "covered" in item]


def test_a_drop_that_leaves_the_item_in_place_is_a_fault() -> None:
    log = good_log()
    log["order"] = [0, 0, 1]
    assert [item for item in drag_faults(log) if "old place" in item]


def test_a_drop_one_slot_off_the_target_is_a_fault() -> None:
    log = good_log()
    log["order"] = [0, 1, 0]
    assert [item for item in drag_faults(log) if "not the target" in item]


def test_a_script_drop_animation_under_reduced_motion_is_a_fault() -> None:
    log = good_log()
    log["start"]["reduced"] = True
    log["frames"][-3:] = [
        frame(False, [40.0, 330.0], [[16.0, 310.0 - step * 4, 300.0, 56.0]])
        for step in range(3)
    ]
    assert [item for item in drag_faults(log) if "reduced-motion" in item]


def test_a_native_drag_is_not_judged_by_a_box_under_the_pointer() -> None:
    log = good_log()
    log["native"] = True
    for item in log["frames"]:
        item["moving"] = [ITEM]
    assert drag_faults(log) == []


def test_selectors_reach_the_page_script_unchanged() -> None:
    item = '[data-status="TODO"] > li'
    script = log_script(item, "#i7", '[data-part="ITEM"]')
    assert json.dumps(item) in script
    assert json.dumps('[data-part="ITEM"]') in script
    assert json.dumps("#i7") in script


GOOD = """<style>body{margin:0;font:16px sans-serif}header{position:sticky;top:0;height:60px;background:#fff;z-index:5}
ul{list-style:none;margin:0;padding:0 16px;position:relative}li{height:56px;border-bottom:1px solid #ccc;background:#fff;
transition:translate .15s}li.lift{transition:none;position:relative;z-index:3}</style>
<header><h1>Photos</h1></header><ul id=list></ul><script>
const list = document.getElementById("list");
for (let i = 0; i < 30; i++) list.insertAdjacentHTML("beforeend",
  `<li id=i${i}><b class=grip>=</b> <img width=24 height=24 alt=""> Photo ${i}</li>`);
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
    .replace(
        "<header>",
        "<header><i style='display:block;width:9px;height:9px;animation:spin 1s linear infinite'></i>",
    )
    .replace("</style>", "@keyframes spin{to{rotate:1turn}}</style>")
)
SHORT = GOOD.replace("i < 30", "i < 8").replace(
    "body{margin:0;", "body{margin:0;padding-bottom:3000px;"
)
STILL_SIBLINGS = GOOD.replace(
    "held.over = Math.round(dy / 56);", "held.over = Math.round(dy / 56); return;"
)
GRIP = GOOD.replace(
    'const li = e.target.closest("li"); if (!li) return;',
    'const li = e.target.closest(".grip") && e.target.closest("li"); if (!li) return;',
)
NATIVE = """<style>body{margin:0;font:16px sans-serif}header{height:60px}li{height:56px;border-bottom:1px solid #ccc;background:#fff}</style>
<header><h1>Photos</h1></header><ul id=list></ul><script>
const list = document.getElementById("list");
for (let i = 0; i < 30; i++) list.insertAdjacentHTML("beforeend", `<li draggable=true id=i${i}>Photo ${i}</li>`);
let held = null;
list.addEventListener("dragstart", (e) => { held = e.target; });
list.addEventListener("dragover", (e) => { e.preventDefault(); const li = e.target.closest("li");
  if (!li || li === held) return; const items = [...list.children];
  list.insertBefore(held, items.indexOf(li) > items.indexOf(held) ? li.nextSibling : li); });
list.addEventListener("dragend", () => held.animate([{ opacity: 0.4 }, { opacity: 1 }], 200));
</script>"""


def run_drag(
    tmp_path: Path, site: str, browser: ModuleType, body: str, *extra: str
) -> tuple[int, list[str], str]:
    from browser_notes import session_position

    page(tmp_path, "drag.html", body)
    name = session()
    record = tmp_path / ".hard-eng/browser/photos-drag.json"
    plain_step(tmp_path, name, "set", "viewport", "390", "900")
    try:
        plain_step(tmp_path, name, "open", f"{site}/drag.html")
        code = browser.browser_command(
            tmp_path,
            ["drag", "--session", name, "--name", "photos", "--item", "#i3", *extra],
        )
        context = session_position(record.parent, name, float("inf"))[2]
        assert ("drag" in context) == record.is_file()
        frames = plain_step(tmp_path, name, "eval", "String('__heDrag' in window)")
    finally:
        plain_step(tmp_path, name, "close")
    found = json.loads(record.read_text())["faults"] if record.is_file() else []
    return code, found, frames


@pytest.mark.parametrize(
    ("body", "extra", "faults"),
    [
        (GOOD, (), []),
        (BROKEN, (), ["page jump", "no animation"]),
        (SHORT, (), ["does not overflow"]),
        (
            SHORT.replace("</script>", "scrollTo(0, 160);</script>"),
            ("--item", "#i4", "--to", "#i7"),
            ["does not overflow"],
        ),
        (STILL_SIBLINGS, (), ["making room"]),
        (
            STILL_SIBLINGS.replace(
                'li.classList.add("lift");',
                'li.classList.add("lift"); li.querySelector(".grip").textContent = "Release";',
            ),
            (),
            ["making room"],
        ),
        (GOOD.replace("i < 30", "i < 15"), (), []),
        (
            GOOD.replace(
                "</script>", "scrollTo(0, document.body.scrollHeight);</script>"
            ),
            ("--item", "#i25", "--to", "#i21"),
            [],
        ),
        (GRIP, ("--handle", ".grip"), []),
        (
            GOOD.replace("items[from + over] ||", "items[from + over + 1] ||"),
            ("--to", "#i7 .grip"),
            ["not the target's place"],
        ),
        (NATIVE, (), []),
    ],
    ids=[
        "good",
        "broken",
        "short list",
        "short list on a scrolled page",
        "class only",
        "text change only",
        "list just past the fold",
        "page scrolled to the list end",
        "grip",
        "one slot off, aimed at a row part",
        "native drag",
    ],
)
def test_a_real_mouse_drag_is_judged_frame_by_frame(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    body: str,
    extra: tuple[str, ...],
    faults: list[str],
) -> None:
    code, found, _ = run_drag(tmp_path, site, browser, body, "--to", "#i7", *extra)
    assert code == (1 if faults else 0), found
    for fault in faults:
        assert [item for item in found if fault in item], found
    assert bool(found) == bool(faults), found


def test_the_probe_leaves_no_frame_log_running(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    _, _, running = run_drag(tmp_path, site, browser, GOOD, "--to", "#i7")
    assert json.loads(running) == "false"


@pytest.mark.parametrize(
    ("named", "extra"),
    [
        ("#i29", ("--to", "#i29")),
        ("#i14", ("--to", "#i14")),
        ("#i14", ("--item", "#i14", "--to", "#i7")),
    ],
    ids=["target off screen", "target at the edge", "item at the edge"],
)
def test_a_drag_from_or_to_the_screen_edge_is_refused(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
    named: str,
    extra: tuple[str, ...],
) -> None:
    code, found, _ = run_drag(tmp_path, site, browser, GOOD, *extra)
    assert (code, found) == (1, [])
    assert f"{named} is off screen or at its edge" in capsys.readouterr().err
