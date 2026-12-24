"""A new page keeps no old fault of an unchanged shared header, nav or footer that the base capture of another route records (#1479)."""

import json
import re
from collections.abc import Mapping
from pathlib import Path
from types import ModuleType
from typing import TypedDict, Unpack, cast
from unittest.mock import Mock

import pytest
import ui_measure
from conftest import commit, git
from test_local_ui_proof import DESIGN, web_change_repo
from test_look_region import png
from test_ui_quality import REAL_UX
from test_ui_regress import WHOLE
from ui_capture import shared_session

NEW_UX = REAL_UX.replace(
    "Surface: Existing — /account, rendered by app/account/page.tsx",
    "Surface: New — /urgent, rendered by src/Urgent.tsx",
)
FOOTER: dict[str, object] = {"rule": "tap-size", "at": "Privacy", "w": 37, "h": 20}
PARTS = {"Privacy": "footer"}


def new_page_repo(
    tmp_path: Path, *, ux: str = NEW_UX, also: Mapping[str, str] | None = None
) -> tuple[Path, str, str]:
    """A branch that adds one page file and its plan; `also` writes more files."""
    root = web_change_repo(tmp_path, ux=ux, design=DESIGN, commit_work=False)
    git(root, "checkout", "-q", "--", "src/App.tsx")
    for name, text in {
        "src/Urgent.tsx": "export const Urgent = () => <p>Urgent</p>;\n",
        **(also or {}),
    }.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    head = commit(root, "a new page")
    return root, git(root, "rev-parse", "origin/main"), head


def record(
    root: Path,
    name: str,
    route: str,
    findings: list[dict[str, object]],
    parts: Mapping[str, str] = PARTS,
    *,
    at: str = "",
    width: int = 390,
    dirty: bool = False,
) -> dict[str, object]:
    """One capture record of `route`; `at` names the commit that it is of, else the head."""
    image = root / f".hard-eng/browser/{name}-{width}.png"
    image.parent.mkdir(parents=True, exist_ok=True)
    image.write_bytes(f"{name}-{width}".encode())
    measured: dict[str, object] = {"view": WHOLE, "shared_parts": dict(parts)}
    path = ui_measure.write_record(
        root, image, width, findings, route, measured=measured
    )
    data = json.loads(path.read_text()) | {"dirty": dirty, "viewport_height": 900}
    if at:
        data["commit"] = at
    path.write_text(json.dumps(data))
    return data


def commit_file(root: Path, name: str, text: str) -> str:
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text(text)
    return commit(root, f"write {name}")


def judge(root: Path, base: str, head: str, taken: dict[str, object]) -> str | None:
    from ui_regress import old_finder

    return old_finder(root, root, lambda: base, head)(taken)


def test_a_new_page_keeps_no_old_fault_of_the_shared_frame(tmp_path: Path) -> None:
    root, base, head = new_page_repo(tmp_path, also={"tests/urgent.test.ts": "x\n"})
    record(root, "account", "/account", [FOOTER], at=base)
    taken = record(root, "urgent", "/urgent", [FOOTER])

    assert judge(root, base, head, taken) is None


@pytest.mark.parametrize(
    ("name", "text"),
    [
        ("src/App.tsx", "export const App = () => <footer>Smaller</footer>;\n"),
        ("DESIGN.md", DESIGN + "\nChanged.\n"),
        ("UI-LIBRARY.md", "# A new library record\n"),
    ],
    ids=["a-held-source-file", "the-design-file", "a-new-design-file"],
)
def test_a_branch_that_edits_a_held_file_keeps_each_finding(
    tmp_path: Path, name: str, text: str
) -> None:
    root, base, head = new_page_repo(tmp_path, also={name: text})
    record(root, "account", "/account", [FOOTER], at=base)
    taken = record(root, "urgent", "/urgent", [FOOTER])

    message = judge(root, base, head, taken)

    assert message and "fix the screen" in message and name in message
    assert "'<url>/urgent'" not in message


@pytest.mark.parametrize(
    ("finding", "parts", "base_of"),
    [
        (FOOTER | {"w": 30}, PARTS, {}),
        (FOOTER, {"Privacy": "nav"}, {}),
        (FOOTER, PARTS, {"width": 768}),
        (FOOTER, PARTS, {"dirty": True}),
        (FOOTER, PARTS, {"at": "head"}),
    ],
    ids=[
        "other-facts",
        "another-part",
        "another-width",
        "a-dirty-base-capture",
        "a-capture-of-the-branch",
    ],
)
def test_a_fault_with_other_facts_stays_refused(
    tmp_path: Path,
    finding: dict[str, object],
    parts: dict[str, str],
    base_of: dict[str, object],
) -> None:
    root, base, head = new_page_repo(tmp_path)
    options: dict[str, object] = {"at": base, **base_of}
    record(
        root,
        "account",
        "/account",
        [FOOTER],
        at=head if options["at"] == "head" else base,
        width=cast(int, options.get("width", 390)),
        dirty=bool(options.get("dirty")),
    )
    taken = record(root, "urgent", "/urgent", [finding], parts)

    message = judge(root, base, head, taken)

    assert message and "fix the screen" in message


@pytest.mark.parametrize(
    ("finding", "parts"),
    [
        (FOOTER, {}),
        ({"rule": "motion-guard"}, PARTS),
        ({"rule": "duplicate-buttons", "at": "Privacy", "count": 2}, PARTS),
        (FOOTER | {"state": "empty", "state_route": "/urgent"}, PARTS),
    ],
    ids=[
        "page-content",
        "a-fault-of-the-whole-page",
        "a-rule-of-two-elements",
        "a-state",
    ],
)
def test_a_fault_outside_header_nav_and_footer_stays_refused(
    tmp_path: Path, finding: dict[str, object], parts: dict[str, str]
) -> None:
    root, base, head = new_page_repo(tmp_path)
    record(root, "account", "/account", [finding], parts, at=base)
    taken = record(root, "urgent", "/urgent", [finding], parts)

    message = judge(root, base, head, taken)

    assert message and "fix the screen" in message


def test_a_reduced_motion_fault_stays_refused(tmp_path: Path) -> None:
    """The reduced-motion run comes after the capture noted its shared parts, so a mark for that label belongs to another finding."""
    root, base, head = new_page_repo(tmp_path)
    fault: dict[str, object] = {"rule": "motion-limits", "at": "Privacy", "ms": 900}
    record(root, "account", "/account", [fault], at=base)
    moving = record(root, "urgent", "/urgent", [fault])
    assert judge(root, base, head, moving) is None
    reduced: dict[str, object] = {**fault, "why": "reduced-motion"}
    record(root, "account", "/account", [reduced], at=base)

    message = judge(root, base, head, record(root, "urgent", "/urgent", [reduced]))

    assert message and "motion-limits at Privacy" in message


def test_a_new_page_stays_new_after_the_branch_merged_its_base(tmp_path: Path) -> None:
    root, _, head = new_page_repo(tmp_path)
    git(root, "switch", "-q", "--detach", "origin/main")
    (root / "README.txt").write_text("other work\n")
    base = commit(root, "other work on the base branch")
    git(root, "switch", "-q", "--detach", head)
    git(root, "merge", "-q", "--no-edit", base)
    merged = git(root, "rev-parse", "HEAD")
    record(root, "account", "/account", [FOOTER], at=base)

    assert (
        judge(root, base, merged, record(root, "urgent", "/urgent", [FOOTER])) is None
    )


def test_a_committed_edit_that_the_checkout_took_back_keeps_each_finding(
    tmp_path: Path,
) -> None:
    edit = {"src/App.tsx": "export const App = () => <footer>Smaller</footer>;\n"}
    root, base, head = new_page_repo(tmp_path, also=edit)
    record(root, "account", "/account", [FOOTER], at=base)
    taken = record(root, "urgent", "/urgent", [FOOTER])
    git(root, "checkout", "-q", base, "--", "src/App.tsx")

    message = judge(root, base, head, taken)

    assert message and "it changes src/App.tsx" in message


def test_an_update_of_the_capture_tool_is_no_edit_of_the_shared_frame(
    tmp_path: Path,
) -> None:
    root, base, head = new_page_repo(tmp_path, also={".hooks/browser.py": "tool\n"})
    git(root, "switch", "-q", "--detach", base)
    old = commit_file(root, ".hooks/browser.py", "old tool\n")
    git(root, "switch", "-q", "--detach", head)
    from ui_new_page import _branch_change

    assert not any(_branch_change(root, old, head))


@pytest.mark.parametrize("committed", [True, False])
def test_a_moved_submodule_keeps_each_finding(tmp_path: Path, committed: bool) -> None:
    root, _, head = new_page_repo(tmp_path)
    git(root, "switch", "-q", "--detach", "origin/main")
    frame = root / "frame"
    frame.mkdir()
    git(frame, "init", "-q")
    git(frame, "config", "user.name", "Fixture")
    git(frame, "config", "user.email", "fixture@example.test")
    (frame / "a.txt").write_text("one\n")
    first = commit(frame, "one")
    entry = '[submodule "frame"]\n\tpath = frame\n\turl = ./x\n\tignore = all\n'
    (root / ".gitmodules").write_text(entry)
    git(root, "add", ".gitmodules")
    git(root, "update-index", "--add", "--cacheinfo", f"160000,{first},frame")
    git(root, "commit", "-qm", "a submodule")
    base = git(root, "rev-parse", "HEAD")
    git(root, "cherry-pick", head)
    (frame / "a.txt").write_text("two\n")
    second = commit(frame, "two")
    if committed:
        git(root, "update-index", "--cacheinfo", f"160000,{second},frame")
        git(root, "commit", "-qm", "move the submodule")
    head = git(root, "rev-parse", "HEAD")
    record(root, "account", "/account", [FOOTER], at=base)

    message = judge(root, base, head, record(root, "urgent", "/urgent", [FOOTER]))

    assert message and "it changes frame" in message


def test_a_second_fault_of_the_same_kind_stays_refused(tmp_path: Path) -> None:
    root, base, head = new_page_repo(tmp_path)
    record(root, "account", "/account", [FOOTER], at=base)
    taken = record(root, "urgent", "/urgent", [FOOTER, FOOTER])

    assert judge(root, base, head, taken)


def test_every_page_script_finding_of_these_rules_keeps_its_element() -> None:
    """A rule that pushes a finding without `markSpot` would leave its element out of the shared parts of the capture. The reduced-motion findings are never old: their run ends after the capture noted its parts."""
    from ui_new_page import SHARED_RULES

    script = re.sub(
        r'\{ rule: "motion-limits", at: gist\(el\), why: "reduced-motion"',
        "",
        ui_measure.measure_script(),
    )
    pushes = re.findall(r'(markSpot\(el, )?\{ rule: "([a-z-]+)"', script)
    marked = {rule for mark, rule in pushes if mark}

    assert marked == SHARED_RULES
    assert not [rule for mark, rule in pushes if not mark and rule in SHARED_RULES]


def test_the_refusal_of_a_new_page_names_no_capture_of_its_own_route(
    tmp_path: Path,
) -> None:
    root, base, head = new_page_repo(tmp_path)
    taken = record(root, "urgent", "/urgent", [FOOTER])

    message = judge(root, base, head, taken)

    assert message
    assert f"git switch --detach {base[:12]}" in message
    assert "capture '<url>/<existing-route>'" in message
    assert "--name frame-base" in message
    assert "'<url>/urgent'" not in message and "urgent-base" not in message


def test_the_refusal_of_a_new_page_also_names_its_own_faults(tmp_path: Path) -> None:
    root, base, head = new_page_repo(tmp_path)
    taken = record(root, "urgent", "/urgent", [FOOTER, FOOTER | {"at": "Own"}])

    message = judge(root, base, head, taken)

    assert message and "tap-size at Privacy in the footer" in message
    assert "not old faults" in message and "tap-size at Own" in message


@pytest.mark.parametrize(
    ("state", "words"),
    [
        (
            {"steps": ["click"], "viewport_height": 700},
            (
                "set viewport 390 700",
                "open '<url>/<existing-route>'",
                "click '<target>'",
            ),
        ),
        (
            {"replay": {"steps": [["click", "#menu"]]}},
            ("the same steps", "states file entry opens `<url>/<existing-route>`"),
        ),
    ],
    ids=["a-hand-step", "a-states-file"],
)
def test_the_step_for_another_route_shows_the_same_open_menu(
    tmp_path: Path, state: dict[str, object], words: tuple[str, ...]
) -> None:
    root, base, head = new_page_repo(tmp_path)
    taken = record(root, "urgent", "/urgent", [FOOTER]) | state

    message = judge(root, base, head, taken)

    assert message
    assert [word for word in words if word not in message] == []


def test_a_new_page_with_no_frame_fault_gets_no_capture_step(tmp_path: Path) -> None:
    root, base, head = new_page_repo(tmp_path)
    taken = record(root, "urgent", "/urgent", [FOOTER], {})

    message = judge(root, base, head, taken)

    assert message and message.startswith("fix the screen")
    assert "git switch" not in message


def test_a_page_that_the_plan_does_not_call_new_keeps_its_own_base_step(
    tmp_path: Path,
) -> None:
    ux = NEW_UX.replace("Surface: New", "Surface: Existing")
    root, base, head = new_page_repo(tmp_path, ux=ux)
    record(root, "account", "/account", [FOOTER], at=base)
    taken = record(root, "urgent", "/urgent", [FOOTER])

    message = judge(root, base, head, taken)

    assert message and "'<url>/urgent'" in message


SHARED_PAGE = """<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>Page</title>
<style>body{{margin:0;font:16px/1.5 system-ui,sans-serif;color:#111;background:#fff}}
button{{width:20px;height:20px;padding:0;font:16px system-ui;border:1px solid #111;background:#fff;color:#111}}
main,header,footer{{padding:24px}}h1,p{{margin:0 0 16px}}.fade{{transition:opacity 2s}}
@media (prefers-reduced-motion:reduce){{.fade{{transition:none}}}}</style></head>
<body><header><button>Menu</button><p class="fade">Docs</p></header>
<main><h1>{title}</h1><p>Plain words of this page.</p>{own}</main>
<footer><button>Terms</button></footer></body></html>"""


def real_captures(
    repo: tuple[Path, str],
    web: tuple[Path, str, ModuleType],
    pages: Mapping[str, str],
) -> tuple[str, dict[str, dict[str, object]]]:
    """Serve the pages and call each but the first one new in the plan; capture the first at the base and the others at the head. The head, and each record at 390 px."""
    (root, base), (folder, site, browser) = repo, web
    for name, text in pages.items():
        (folder / f"pages/{name}.html").write_text(text)
    plan = root / "PLAN.md"
    routes = " and ".join(f"/{name}.html" for name in list(pages)[1:])
    plan.write_text(
        plan.read_text().replace("Surface: New — /urgent", f"Surface: New — {routes}")
    )
    head = commit(root, "the pages of the plan")
    first = next(iter(pages))
    with shared_session(browser) as shared:
        for name in pages:
            git(root, "switch", "-q", "--detach", base if name == first else head)
            browser.browser_command(
                root,
                ["capture", f"{site}/{name}.html", "--session", shared, "--name", name],
            )
    git(root, "switch", "-q", "--detach", head)
    taken = {
        name: json.loads((root / f".hard-eng/browser/{name}-390.json").read_text())
        for name in pages
    }
    return head, taken


def test_a_new_page_passes_with_the_captures_of_a_real_browser(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    """One new page holds only the faults of the shared header and footer; the other also draws a button with a footer label, and a slow fade with a header label that the page script reports one time, in its own content."""
    root, base, _ = new_page_repo(tmp_path / "app")
    pages = {
        "account": ("Account", ""),
        "urgent": ("Urgent", ""),
        "own": ("Own", '<button>Terms</button><p class="fade">Docs</p>'),
    }
    served = {
        name: SHARED_PAGE.format(title=title, own=own)
        for name, (title, own) in pages.items()
    }
    head, taken = real_captures((root, base), (tmp_path, site, browser), served)

    assert taken["urgent"]["findings"] and taken["urgent"]["commit"] == head
    parts = {
        name: cast(dict[str, object], taken[name]["measured"])["shared_parts"]
        for name in ("urgent", "own")
    }
    assert parts["urgent"] == {
        "Docs": "header",
        "Menu": "header",
        "Terms": "footer",
    }
    assert parts["own"] == {"Menu": "header"}
    assert judge(root, base, head, taken["urgent"]) is None
    message = judge(root, base, head, taken["own"])
    assert message and "tap-size at Terms" in message
    assert "motion-limits at Docs" in message


EDITED = "export const App = () => <p>Routes</p>;\n"
SIZE, FOOT = 390, 40
TERMS: list[object] = ["Privacy", 0, 10, 10, 37, 20, "", ""]
GUARD: dict[str, object] = {"rule": "motion-guard"}
SITE_MOTION = ["animation spin 1000 infinite", "transition all 150"]


def held_repo(
    tmp_path: Path,
    held: Mapping[str, str],
    changes: Mapping[str, str],
) -> tuple[Path, str, str]:
    """A base that also holds `held`, then a branch that adds one page and its plan and writes `changes`."""
    root = web_change_repo(tmp_path, ux=NEW_UX, design=DESIGN, commit_work=False)
    git(root, "checkout", "-q", "--", "src/App.tsx")
    for name, text in held.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
        git(root, "add", "-f", name)
    if held:
        git(root, "commit", "-qm", "held files", "--", *held)
        git(root, "update-ref", "refs/remotes/origin/main", "HEAD")
    base = git(root, "rev-parse", "origin/main")
    urgent = "export const Urgent = () => <p>Urgent</p>;\n"
    for name, text in {"src/Urgent.tsx": urgent, **changes}.items():
        (root / name).write_text(text)
    return root, base, commit(root, "a new page")


class Capture(TypedDict, total=False):
    """How one capture of `shown` differs from the plain one. `found` replaces its findings."""

    found: list[dict[str, object]]
    top: int
    width: int
    part: str
    at: str
    dirty: bool
    unmoved: bool
    boxes: list[list[object]]
    items: list[list[object]]
    paint: int
    motions: list[str] | None
    drop: int
    counts: dict[str, int]


def shown(
    root: Path,
    name: str,
    findings: list[dict[str, object]],
    **options: Unpack[Capture],
) -> dict[str, object]:
    """One capture of the route `/name` with a picture: page content down to `top`, then a shared part of `FOOT` rows with the link `Privacy`. `items` are boxes from the corner of the part, and `paint` changes a pixel of it. With `drop`, the part is a fixed bar: the measured place shows the plain page, and the picture draws the part `drop` rows lower."""
    findings = options.get("found", findings)
    top, width = options.get("top", 100), options.get("width", SIZE)
    part, paint = options.get("part", "footer"), options.get("paint", 0)
    content = [bytes([len(name) * 7 % 250]) * (width * 3)] * top
    rows = [
        bytearray((x // 3 + y) % 251 for x in range(width * 3)) for y in range(FOOT)
    ]
    rows[12][60] ^= paint
    if drop := options.get("drop", 0):
        plain = bytes([9]) * (width * 3)
        rows = [*[bytearray(plain)] * drop, *rows]
    image = root / f".hard-eng/browser/{name}-{width}.png"
    image.parent.mkdir(parents=True, exist_ok=True)
    image.write_bytes(png([*content, *map(bytes, rows)], width))
    placed = [
        [row[0], row[1], row[2], cast(int, row[3]) + top, *row[4:]]
        for row in options.get("items", [TERMS])
    ]
    measured: dict[str, object] = {
        "view": {"window": [width, 900], "items": placed, "coverRule": 1},
        "shared_parts": {"Privacy": part},
    }
    if boxes := options.get("boxes", [[part, 0, 0, width, FOOT]]):
        measured["part_boxes"] = [
            [row[0], row[1], cast(int, row[2]) + top, *row[3:]] for row in boxes
        ]
    if (motions := options.get("motions")) is not None:
        measured["motions"] = motions
    if counts := options.get("counts"):
        measured["spot_counts"] = counts
    path = ui_measure.write_record(
        root,
        image,
        width,
        findings,
        f"/{name}",
        measured=measured,
        unmoved=options.get("unmoved", True),
    )
    data = json.loads(path.read_text()) | {"viewport_height": 900}
    data["dirty"] = options.get("dirty", False)
    if at := options.get("at"):
        data["commit"] = at
    path.write_text(json.dumps(data))
    return data


@pytest.mark.parametrize("top", [100, 160], ids=["same-place", "a-longer-page"])
def test_an_equal_shared_part_keeps_its_old_fault_on_a_branch_with_an_edit(
    tmp_path: Path, top: int
) -> None:
    root, base, head = held_repo(tmp_path, {}, {"src/App.tsx": EDITED})
    shown(root, "account", [FOOTER], at=base)
    taken = shown(root, "urgent", [FOOTER], top=top)

    assert judge(root, base, head, taken) is None


@pytest.mark.parametrize(
    ("of_base", "of_head"),
    [
        ({}, {"paint": 1}),
        ({}, {"items": [["Privacy", 0, 11, 10, 37, 20, "", ""]]}),
        ({}, {"items": [TERMS, ["New", 0, 60, 10, 30, 20, "", ""]]}),
        ({}, {"items": [["Privacy", 0, 10, 10, 37, 20, "", "Banner"]]}),
        ({}, {"boxes": [["footer", 1, 0, SIZE - 1, FOOT]]}),
        ({}, {"boxes": [["footer", 0, 0, SIZE, FOOT - 2]]}),
        ({}, {"boxes": [["footer", 0, 0, SIZE, 20], ["footer", 0, 20, SIZE, 20]]}),
        ({"part": "header"}, {"part": "header", "top": 101}),
        ({}, {"unmoved": False}),
        ({"unmoved": False}, {}),
        ({"boxes": []}, {}),
        ({"width": 768}, {}),
        ({"dirty": True}, {}),
        ({}, {"found": [FOOTER | {"w": 30}]}),
        ({}, {"found": [FOOTER, FOOTER | {"at": "Own"}]}),
    ],
    ids=[
        "other-pixels",
        "a-moved-box",
        "a-new-element",
        "a-new-cover",
        "a-moved-part",
        "another-size",
        "another-number-of-parts",
        "a-moved-header",
        "not-unmoved",
        "a-base-not-unmoved",
        "a-base-with-no-box-of-the-part",
        "another-width",
        "a-dirty-base-capture",
        "other-facts",
        "a-fault-that-only-the-new-page-has",
    ],
)
def test_a_shared_part_that_is_not_equal_keeps_its_fault(
    tmp_path: Path, of_base: Capture, of_head: Capture
) -> None:
    root, base, head = held_repo(tmp_path, {}, {"src/App.tsx": EDITED})
    shown(root, "help", [], at=base)
    shown(root, "account", [FOOTER], **(Capture(at=base) | of_base))
    taken = shown(root, "urgent", [FOOTER], **of_head)

    message = judge(root, base, head, taken)

    assert message and message.startswith("fix the screen")


def test_a_lost_picture_of_the_base_capture_keeps_the_fault(tmp_path: Path) -> None:
    root, base, head = held_repo(tmp_path, {}, {"src/App.tsx": EDITED})
    other = shown(root, "account", [FOOTER], at=base)
    taken = shown(root, "urgent", [FOOTER])
    (root / ".hard-eng/browser" / str(other["image"])).unlink()

    message = judge(root, base, head, taken)

    assert message and "equal pixels and equal boxes" in message
    assert "it changes src/App.tsx" in message


@pytest.mark.parametrize("paint", [0, 1], ids=["an-equal-bar", "another-bar"])
def test_a_fixed_bar_is_compared_where_the_picture_draws_it(
    tmp_path: Path, paint: int
) -> None:
    root, base, head = held_repo(tmp_path, {}, {"src/App.tsx": EDITED})
    shown(root, "account", [FOOTER], at=base, top=860, drop=300)
    taken = shown(root, "urgent", [FOOTER], top=860, drop=300, paint=paint)

    message = judge(root, base, head, taken)

    assert (message is None) is not bool(paint)


@pytest.mark.parametrize(
    ("of_base", "of_head", "old"),
    [(1, 2, False), (2, 2, True), (2, 1, True)],
    ids=["one-more-element", "as-many", "fewer"],
)
def test_a_fault_on_more_elements_than_the_base_shows_stays_refused(
    tmp_path: Path, of_base: int, of_head: int, old: bool
) -> None:
    root, base, head = held_repo(tmp_path, {}, {})
    key = json.dumps(FOOTER)
    shown(root, "account", [FOOTER], at=base, counts={key: of_base})
    taken = shown(root, "urgent", [FOOTER], counts={key: of_head})

    assert (judge(root, base, head, taken) is None) is old


def test_a_fault_with_the_facts_of_fewer_base_elements_stays_refused(
    tmp_path: Path,
) -> None:
    """The base shows one label on two elements of two sizes; the new page shows both at one size."""
    root, base, head = held_repo(tmp_path, {}, {})
    wide = FOOTER | {"w": 44}
    shown(root, "account", [FOOTER, wide], at=base)
    taken = shown(root, "urgent", [FOOTER], counts={json.dumps(FOOTER): 2})

    assert judge(root, base, head, taken)


@pytest.mark.parametrize(
    ("top", "drop", "compares"),
    [(100, 0, 1), (860, 300, 2)],
    ids=["one-place", "a-drawn-bar"],
)
def test_a_shared_part_is_compared_once_for_each_place(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    top: int,
    drop: int,
    compares: int,
) -> None:
    import look_region

    seen = Mock(wraps=look_region.same_area)
    monkeypatch.setattr(look_region, "same_area", seen)
    root, base, head = held_repo(tmp_path, {}, {"src/App.tsx": EDITED})
    shown(root, "account", [FOOTER], at=base, top=top, drop=drop)
    taken = shown(root, "urgent", [FOOTER], top=top, drop=drop)

    assert judge(root, base, head, taken) is None
    assert seen.call_count == compares


def judge_guard(root: Path, base: str, head: str) -> str | None:
    """The verdict for a new page and another route that both miss the guard and move as the site does."""
    shown(root, "account", [GUARD], at=base, motions=SITE_MOTION)
    taken = shown(root, "urgent", [GUARD], motions=SITE_MOTION)
    return judge(root, base, head, taken)


LINK = '<link rel="stylesheet" href="/css/motion.css">'


@pytest.mark.parametrize(
    ("held", "changes", "name"),
    [
        ('import "./site.css";\n', "export const still = 0;\n", "src/Global.tsx"),
        (
            'import styles from "./x.module.scss";\n',
            "export const styles = {};\n",
            "src/Global.tsx",
        ),
        ('import "normalize";\n', "export const still = 0;\n", "src/Global.tsx"),
        ('import "./site.css";\n', '// import "./site.css";\n', "src/Global.tsx"),
        ('import "./site.css";\n', None, "src/Global.tsx"),
        ('{"dependencies": {"a": "1"}}\n', '{"dependencies": {}}\n', "package.json"),
        ("a@1\n", "a@2\n", "pnpm-lock.yaml"),
        (None, "a@2\n", "yarn.lock"),
        ("a@1\n", "a@2\n", "npm-shrinkwrap.json"),
        (f"{LINK}\n", f"<!-- {LINK} -->\n", "index.html"),
        (f"{LINK}\n", f"<!--\n{LINK}\n-->\n", "index.html"),
        (f"{LINK}\n", f"{{# #}}{LINK}\n", "templates/base.html"),
        (f"{LINK}\n", f"<%# {LINK} %>\n", "views/page.html.erb"),
        (
            'import "./m.css";\n',
            'export {}; // import "./m.css";\n',
            "src/Global.tsx",
        ),
        ('import "./m.css";\n', '/*\nimport "./m.css";\n*/\n', "src/Global.tsx"),
        ('css = "m.css"\n', '# css = "m.css"\n', "src/page.py"),
        ('<%= stylesheet_link_tag "application" %>\n', "\n", "views/page.html.erb"),
        ('import s from "./m.module.pcss";\n', "export {};\n", "src/Global.tsx"),
        ('import s from "./m.module.sss";\n', "export {};\n", "src/Global.tsx"),
        ("<link rel=stylesheet href=/m.css>\n", "\n", "index.html"),
        (
            'import "./m.css";\n',
            'import "./m.css";\nimport "./still.css";\n',
            "src/Global.tsx",
        ),
    ],
    ids=[
        "a-dropped-style-import",
        "a-dropped-style-module",
        "a-dropped-bare-import",
        "a-commented-import",
        "a-deleted-file",
        "a-package-manifest",
        "a-lock-file",
        "a-new-lock-file",
        "a-shrinkwrap-file",
        "an-html-comment",
        "a-comment-around-the-line",
        "a-template-comment",
        "an-erb-comment",
        "a-comment-at-the-line-end",
        "a-block-comment",
        "a-hash-comment",
        "a-rails-tag",
        "a-postcss-module",
        "a-sugarss-module",
        "an-unquoted-link",
        "an-added-style-import",
    ],
)
def test_a_change_that_can_drop_a_style_keeps_the_missing_guard(
    tmp_path: Path, held: str | None, changes: str | None, name: str
) -> None:
    before = {name: held} if held else {}
    after = {name: changes} if changes else {}
    root, base, head = held_repo(tmp_path, before, after)
    if not changes:
        git(root, "rm", "-q", name)
        head = commit(root, "delete the file")
    message = judge_guard(root, base, head)

    assert message and f"it changes {name}" in message


@pytest.mark.parametrize(
    ("before", "after"),
    [
        ('import "./site.css";\n', 'import "./site.css";\nexport const still = 0;\n'),
        (
            'const all = "src/**/*.css";\nimport "./m.css";\n/* note */\n',
            'const all = "src/**/*.css";\nimport "./m.css";\n/* note */\nlet a;\n',
        ),
    ],
    ids=["a-plain-import", "a-glob-before-the-import"],
)
def test_an_edit_that_keeps_its_style_import_keeps_the_old_missing_guard(
    tmp_path: Path, before: str, after: str
) -> None:
    held, changes = {"src/Global.tsx": before}, {"src/Global.tsx": after}
    root, base, head = held_repo(tmp_path, held, changes)
    assert judge_guard(root, base, head) is None


@pytest.mark.parametrize(
    "name",
    [
        "src/site.css",
        "src/theme.ts",
        "tailwind.config.js",
        "src/x.module.scss",
        "src/site.pcss",
        "src/site.sss",
        "src/site.styl",
        "postcss.config.js",
    ],
)
def test_a_changed_style_source_keeps_each_finding(tmp_path: Path, name: str) -> None:
    root, base, head = held_repo(tmp_path, {name: "one\n"}, {name: "two\n"})
    shown(root, "account", [FOOTER, GUARD], at=base, motions=SITE_MOTION)
    taken = shown(root, "urgent", [FOOTER, GUARD], motions=SITE_MOTION)

    message = judge(root, base, head, taken)

    assert message and f"it changes {name}" in message


@pytest.mark.parametrize("edit", [{}, {"src/App.tsx": EDITED}], ids=["new", "edit"])
def test_a_new_page_keeps_the_old_missing_motion_guard(
    tmp_path: Path, edit: dict[str, str]
) -> None:
    root, base, head = held_repo(tmp_path, {}, edit)
    shown(root, "account", [GUARD], at=base, motions=SITE_MOTION)
    taken = shown(root, "urgent", [GUARD], paint=1, motions=SITE_MOTION[1:])

    assert judge(root, base, head, taken) is None


@pytest.mark.parametrize(
    ("of_base", "of_head", "files"),
    [
        ({}, {"motions": [*SITE_MOTION, "transition transform 200"]}, {}),
        ({}, {"motions": ["transition all 900"]}, {}),
        ({}, {"motions": None}, {}),
        ({"motions": None}, {}, {}),
        ({"found": []}, {}, {}),
        ({"width": 768}, {}, {}),
        ({"dirty": True}, {}, {}),
        ({"at": "head"}, {}, {}),
        ({}, {}, {"src/own.css": "p { transition: opacity 1s }\n"}),
        ({}, {}, {"DESIGN.md": DESIGN + "\nChanged.\n"}),
    ],
    ids=[
        "own-motion",
        "another-time",
        "no-list-of-motions",
        "a-base-with-no-list",
        "a-base-with-a-guard",
        "another-width",
        "a-dirty-base-capture",
        "a-capture-of-the-branch",
        "a-new-stylesheet",
        "the-design-file",
    ],
)
def test_a_missing_motion_guard_that_may_be_new_stays_refused(
    tmp_path: Path, of_base: Capture, of_head: Capture, files: dict[str, str]
) -> None:
    root, base, head = held_repo(tmp_path, {}, files)
    options = Capture(at=base, motions=SITE_MOTION) | of_base
    if options.get("at") == "head":
        options["at"] = head
    shown(root, "help", [], at=base)
    shown(root, "account", [GUARD], **options)
    taken = shown(root, "urgent", [GUARD], **(Capture(motions=SITE_MOTION) | of_head))

    message = judge(root, base, head, taken)

    assert message and "fix the screen" in message and "motion-guard" in message


@pytest.mark.parametrize(
    "rule",
    [
        "@media (prefers-reduced-motion: reduce) { * { transition: none } }",
        'export const still = "motion-reduce:transition-none";',
    ],
    ids=["a-media-rule", "a-class-name"],
)
def test_an_edit_of_a_script_with_a_motion_rule_keeps_the_missing_guard(
    tmp_path: Path, rule: str
) -> None:
    held = {"src/Global.tsx": f"{rule}\n"}
    changes = {"src/Global.tsx": "export const still = 0;\n"}
    root, base, head = held_repo(tmp_path, held, changes)
    message = judge_guard(root, base, head)

    assert message and "it changes src/Global.tsx" in message


MOVING_PAGE = (
    SHARED_PAGE.replace('<p class="fade">Docs</p>', "")
    .replace(
        ".fade{{transition:opacity 2s}}", "header button{{transition:opacity .15s}}"
    )
    .replace(
        "@media (prefers-reduced-motion:reduce){{.fade{{transition:none}}}}", "{style}"
    )
)


def test_real_captures_clear_only_the_equal_shared_part_and_the_old_motion(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    """The branch also edits a script file. One new page differs only in its content; one draws another footer; one adds a motion of its own."""
    root, base, _ = held_repo(tmp_path / "app", {}, {"src/App.tsx": EDITED})
    pages = {
        "account": ("Account", "<p>One line.</p>", ""),
        "urgent": ("Urgent", "<p>One line.</p><p>More of this page.</p>", ""),
        "footer": ("Footer", "<p>One line.</p>", "footer button{color:#900}"),
        "moving": ("Moving", "<p>One line.</p>", "h1{transition:transform .2s}"),
    }
    served = {
        name: MOVING_PAGE.format(title=title, own=own, style=style)
        for name, (title, own, style) in pages.items()
    }
    head, taken = real_captures((root, base), (tmp_path, site, browser), served)
    urgent = taken["urgent"]
    rules = {item["rule"] for item in cast(list[dict[str, object]], urgent["findings"])}
    measured = cast(dict[str, object], urgent["measured"])

    assert {"tap-size", "motion-guard"} <= rules
    boxes = cast(list[list[object]], measured["part_boxes"])
    assert {row[0] for row in boxes} == {"header", "footer"}
    assert measured["motions"] == ["transition opacity 150"]
    assert judge(root, base, head, taken["urgent"]) is None
    message = judge(root, base, head, taken["footer"])
    assert message and "tap-size at Terms" in message
    assert "tap-size at Menu" not in message and "motion-guard" not in message
    message = judge(root, base, head, taken["moving"])
    assert message and "motion-guard" in message and "tap-size at" not in message


BAR_PAGE = (
    SHARED_PAGE.replace('<p class="fade">Docs</p>', "")
    .replace(
        ".fade{{transition:opacity 2s}}",
        ".slow{{transition:opacity 2s}}main{{height:1500px}}"
        "footer{{position:fixed;left:0;right:0;bottom:0}}",
    )
    .replace(
        "@media (prefers-reduced-motion:reduce){{.fade{{transition:none}}}}", "{style}"
    )
    .replace("<footer>", "<footer>{notes}")
)


def bar_verdicts(
    repo: tuple[Path, str],
    web: tuple[Path, str, ModuleType],
    pages: Mapping[str, tuple[str, str, str]],
) -> dict[str, str]:
    """The refusal, or an empty text, of each new page with a fixed footer, after `real_captures` of pages that each have a title, footer notes and a style."""
    served = {
        name: BAR_PAGE.format(title=title, own="", notes=notes, style=style)
        for name, (title, notes, style) in pages.items()
    }
    head, taken = real_captures(repo, web, served)
    return {name: judge(*repo, head, taken[name]) or "" for name in list(pages)[1:]}


@pytest.mark.parametrize(
    "bar",
    ["", "footer{height:20px}footer button{height:60px}"],
    ids=["a-plain-bar", "a-child-below-the-window"],
)
def test_real_captures_compare_a_fixed_footer_where_the_picture_draws_it(
    tmp_path: Path, site: str, browser: ModuleType, bar: str
) -> None:
    """The branch also edits a script file. The footer is fixed over a tall page, so the picture draws it at the end of the page."""
    root, base, _ = held_repo(tmp_path / "app", {}, {"src/App.tsx": EDITED})
    pages = {
        "account": ("Account", "", bar),
        "urgent": ("Urgent", "", bar),
        "painted": ("Painted", "", bar + "footer button{color:#900;background:#fdd}"),
    }

    verdicts = bar_verdicts((root, base), (tmp_path, site, browser), pages)

    assert not verdicts["urgent"]
    assert "tap-size at Terms" in verdicts["painted"]


def test_real_captures_count_the_elements_and_name_the_animated_properties(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    """One new page draws a second slow note in the footer; another keeps the name of an animation and animates another property."""
    root, base, _ = new_page_repo(tmp_path / "app")
    note = '<p class="slow">Note</p>'
    fade = "h1{animation:in .2s}@keyframes in{from{opacity:.5}}"
    slide = "h1{animation:in .2s}@keyframes in{from{transform:translateY(8px)}}"
    pages = {
        "account": ("Account", note, fade),
        "urgent": ("Urgent", note, fade),
        "twice": ("Twice", note * 2, fade),
        "slide": ("Slide", note, slide),
    }

    verdicts = bar_verdicts((root, base), (tmp_path, site, browser), pages)

    assert not verdicts["urgent"]
    assert "motion-limits at Note" in verdicts["twice"]
    assert "motion-guard" in verdicts["slide"]
