"""A new page keeps no old fault of an unchanged shared header, nav or footer that the base capture of another route records (#1479)."""

import json
import re
from collections.abc import Mapping
from pathlib import Path
from types import ModuleType
from typing import cast

import pytest
import ui_measure
from conftest import commit, git
from test_local_ui_proof import DESIGN, web_change_repo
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
    from ui_new_page import _held_change

    assert _held_change(root, old, head) == ""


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
    for name, (title, own) in pages.items():
        (tmp_path / f"pages/{name}.html").write_text(
            SHARED_PAGE.format(title=title, own=own)
        )
    plan = root / "PLAN.md"
    plan.write_text(
        plan.read_text().replace(
            "Surface: New — /urgent", "Surface: New — /urgent.html and /own.html"
        )
    )
    head = commit(root, "the pages of the plan")
    with shared_session(browser) as shared:
        for name in pages:
            git(root, "switch", "-q", "--detach", base if name == "account" else head)
            browser.browser_command(
                root,
                ["capture", f"{site}/{name}.html", "--session", shared, "--name", name],
            )
    git(root, "switch", "-q", "--detach", head)
    taken = {
        name: json.loads((root / f".hard-eng/browser/{name}-390.json").read_text())
        for name in ("urgent", "own")
    }

    assert taken["urgent"]["findings"] and taken["urgent"]["commit"] == head
    assert taken["urgent"]["measured"]["shared_parts"] == {
        "Docs": "header",
        "Menu": "header",
        "Terms": "footer",
    }
    assert taken["own"]["measured"]["shared_parts"] == {"Menu": "header"}
    assert judge(root, base, head, taken["urgent"]) is None
    message = judge(root, base, head, taken["own"])
    assert message and "tap-size at Terms" in message
    assert "motion-limits at Docs" in message
