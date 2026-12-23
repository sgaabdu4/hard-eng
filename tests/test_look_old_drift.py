"""A difference between two changed pages fails nothing when both pages hold the values of their base captures."""

import hashlib
import json
import sys
from collections.abc import Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import cast

import local_ui_proof
import look
import look_skipped
import pytest
import ui_measure
import ui_proof
from conftest import git
from test_local_ui_proof import DESIGN, clear_ci, surface_ux, web_change_repo
from test_look import good_answer, install_agent, look_project, run_look
from test_ui_drift import part
from test_ui_quality import WIDTHS, write_look
from test_ui_regress import WHOLE

project = pytest.fixture(look_project)

type Part = dict[str, object]
type Pages = dict[str, list[Part]]

ADVICE = (
    "use one part on both screens, or give one of them a different region, "
    "structure, border or background"
)
SAME_PART = "draw the same part"


def button(radius: int, *, pad: int = 8, lines: int = 1, at: str = "Name") -> Part:
    return part(pad, "/", lines=lines, at=at) | {"radius": radius}


OLD: Pages = {"a": [button(22)], "b": [button(12)]}


def capture(
    root: Path, page: str, name: str, parts: list[Part], width: int, commit: str = ""
) -> Path:
    """One plain `browser capture` of the route of `page`; `commit` makes it a clean capture of that commit."""
    image = root / f".hard-eng/browser/{name}-{width}.png"
    image.parent.mkdir(parents=True, exist_ok=True)
    image.write_bytes(b"\x89PNG\r\n\x1a\n" + f"{name}-{width}".encode())
    path = ui_measure.write_record(
        root, image, width, [], f"/{page}", measured={"parts": parts, "view": WHOLE}
    )
    replay: Part = {"url": f"http://x/{page}", "steps": [], "opening": "plain-batch"}
    data = json.loads(path.read_text()) | {"viewport_height": 900, "replay": replay}
    if commit:
        data |= {"commit": commit, "dirty": False}
    path.write_text(json.dumps(data))
    return image


def redrawn(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    base: Pages,
    head: Pages,
    wide: Pages | None = None,
    taken: str = "",
) -> tuple[Path, list[Path]]:
    """A branch whose UI change drew each head page again; the base capture of each page has the file name of another page. `wide` replaces the head parts at the largest width. `taken` puts the base captures at another commit with the files of the base: `sibling`, a commit off the base branch, or `branch`, a commit of this branch before its UI change."""
    clear_ci(monkeypatch)
    root = web_change_repo(
        tmp_path / "app", ux=surface_ux("/a, /b and /c"), design=DESIGN
    )
    point = git(root, "rev-parse", "origin/main").strip()
    copy = ("commit-tree", "-m", "a copy", "-p")
    if taken:
        point = git(root, *copy, point, f"{point}^{{tree}}").strip()
    if taken == "branch":
        git(root, "update-ref", "HEAD", git(root, *copy, point, "HEAD^{tree}").strip())
    names = {"a": "b", "b": "c", "c": "a"}
    images = []
    for width in WIDTHS:
        for page, parts in base.items():
            capture(root, page, f"{names[page]}-old", parts, width, point)
        for page, parts in head.items():
            now = (wide or {}).get(page, parts) if width == WIDTHS[-1] else parts
            images.append(capture(root, page, page, now, width))
    return root, images


def drift_in(text: str) -> list[str]:
    return [
        line.removeprefix("Hard Eng: look: ")
        for line in text.splitlines()
        if SAME_PART in line
    ]


def test_look_passes_an_old_difference_of_two_redrawn_pages(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, images = redrawn(tmp_path, monkeypatch, OLD, OLD)
    install_agent(tmp_path, "claude", len(images), good_answer(len(images)))
    record = run_look(root, "codex", images)
    shown = capsys.readouterr().out
    assert drift_in(shown) == []
    assert record["outcome"] == "clean"
    assert " old" not in shown.replace("-old", "")
    assert "0 findings at 390, 768 and 1280 (record " in str(record["rules"])


def test_the_local_proof_passes_an_old_difference_of_two_redrawn_pages(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, images = redrawn(tmp_path, monkeypatch, OLD, OLD)
    head = git(root, "rev-parse", "HEAD").strip()
    write_look(root, head, images[0].read_bytes(), design_doc=look.design_hash(root))
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None


def test_ship_ready_passes_an_old_difference_of_two_redrawn_pages(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, images = redrawn(tmp_path, monkeypatch, OLD, OLD)
    head = git(root, "rev-parse", "HEAD").strip()
    after = images[0].read_bytes()
    record = write_look(root, head, after, design_doc=look.design_hash(root))
    url = "https://example.test/after.png"
    problem = ui_proof.ship_problem(
        root,
        head,
        look.block_text(record),
        [{"filename": "src/App.tsx", "patch": "+export const App = 1;"}],
        ["src/**", "app/**"],
        (root / "PLAN.md").read_text(),
        [url],
        "main",
        downloaded={url: after},
    )
    assert problem is None


@dataclass(frozen=True)
class Story:
    """What the base and the head drew, and the first pair that must fail, with the widths and the element that its lines name."""

    base: Pages
    head: Pages
    pair: tuple[str, str] | None
    widths: Sequence[int] = WIDTHS
    at: str = "Name"
    wide: Pages = field(default_factory=dict)
    dirty: bool = False
    taken: str = ""


STORIES = {
    "both pages keep their values": Story(OLD, OLD, None),
    "a new value on the first page": Story(OLD, OLD | {"a": [button(30)]}, ("a", "b")),
    "a new value on the second page": Story(OLD, OLD | {"b": [button(4)]}, ("a", "b")),
    "a new value 1 px from its base": Story(OLD, OLD | {"a": [button(23)]}, ("a", "b")),
    "new values on both pages": Story(
        OLD, {"a": [button(30)], "b": [button(4)]}, ("a", "b")
    ),
    "the pages swap their values": Story(
        OLD, {"a": [button(12)], "b": [button(22)]}, ("a", "b")
    ),
    "no base capture of the first page": Story({"b": OLD["b"]}, OLD, ("a", "b")),
    "no base capture of the second page": Story({"a": OLD["a"]}, OLD, ("a", "b")),
    "a new page beside two equal pages": Story(
        {"a": [button(22)], "b": [button(22)]},
        {"a": [button(22)], "b": [button(22)], "c": [button(12)]},
        ("a", "c"),
    ),
    "another part": Story(
        {"a": [button(22), button(22, lines=2, at="Total")], "b": [button(12)]},
        {
            "a": [button(22), button(22, lines=2, at="Total")],
            "b": [button(12), button(12, lines=2, at="Total")],
        },
        ("a", "b"),
        at="Total",
    ),
    "a third page joins the difference": Story(
        OLD, OLD | {"c": [button(22)]}, ("b", "c")
    ),
    "a new value hidden on the first page": Story(
        OLD, OLD | {"a": [button(22), button(30)]}, ("a", "b")
    ),
    "a new value hidden on the second page": Story(
        OLD, OLD | {"b": [button(12), button(4)]}, ("a", "b")
    ),
    "a value that left a page": Story(
        OLD | {"a": [button(22), button(30)]}, OLD, ("a", "b")
    ),
    "one old and one new slot": Story(
        OLD, OLD | {"b": [button(12, pad=16)]}, ("a", "b")
    ),
    "new at the largest width only": Story(
        OLD, OLD, ("a", "b"), widths=WIDTHS[-1:], wide={"a": [button(30)]}
    ),
    "a base capture with no parts": Story(OLD | {"a": []}, OLD, ("a", "b")),
    "a base capture from a dirty tree": Story(OLD, OLD, ("a", "b"), dirty=True),
    "base captures at a sibling commit": Story(OLD, OLD, ("a", "b"), taken="sibling"),
    "base captures at a later commit of the branch": Story(
        OLD, OLD, ("a", "b"), taken="branch"
    ),
}


@pytest.mark.parametrize("story", STORIES.values(), ids=STORIES)
def test_only_a_pair_with_its_base_values_is_old(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    story: Story,
) -> None:
    root, images = redrawn(
        tmp_path, monkeypatch, story.base, story.head, story.wide, story.taken
    )
    if story.dirty:
        for path in (root / ".hard-eng/browser").glob("*-old-*.json"):
            path.write_text(json.dumps(json.loads(path.read_text()) | {"dirty": True}))
    install_agent(tmp_path, "claude", len(images), good_answer(len(images)))
    record = run_look(root, "codex", images)
    looked = drift_in(capsys.readouterr().out)
    proof = drift_in(local_ui_proof.local_ui_proof_problem(root, "origin/main") or "")
    assert looked == proof
    if story.pair is None:
        assert (looked, record["outcome"]) == ([], "clean")
        return
    first, second = story.pair
    assert record["outcome"] == "findings"
    starts = [
        f"{first}-{width}.png and {second}-{width}.png {SAME_PART} ({story.at} "
        for width in story.widths
    ]
    assert len(looked) == len(starts)
    assert all(any(line.startswith(start) for line in looked) for start in starts)


def test_the_line_names_the_first_pair_that_is_not_old(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _ = redrawn(tmp_path, monkeypatch, OLD, OLD | {"c": [button(22)]})
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main") or ""
    assert (
        "b-390.png and c-390.png draw the same part (Name `li` and Name `li`) with "
        f"radius 12 against 22 (limit 1 px) at 390 px; {ADVICE}"
    ) in problem.splitlines()
    assert "a-390.png and b-390.png" not in problem


BASES: dict[str, Pages] = {
    "no base capture": {},
    "one base capture": {"a": OLD["a"]},
}


SETTLE = (
    "a base capture of one of these pages is missing, and look knows no exact step to take it; "
    "with clean base captures of both pages, a difference that both had there fails nothing"
)
SETTLED: dict[str, tuple[Pages, Pages, bool]] = {
    **{name: (base, OLD, True) for name, base in BASES.items()},
    "both base captures": (OLD, OLD | {"a": [button(30)]}, False),
}


@pytest.mark.parametrize(("base", "head", "said"), SETTLED.values(), ids=SETTLED)
def test_look_says_what_would_settle_a_drift_with_no_base_capture(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    base: Pages,
    head: Pages,
    said: bool,
) -> None:
    root, images = redrawn(tmp_path, monkeypatch, base, head)
    point = git(root, "rev-parse", "origin/main").strip()
    commit = git(root, "rev-parse", "HEAD").strip()
    record = run_look(root, "codex", images)
    shown = capsys.readouterr().out.splitlines()
    rules = [str(rule) for rule in cast(list[object], record["rules"])]
    assert drift_in("\n".join(shown))
    assert (f"Hard Eng: look: {SETTLE}" in shown) is said
    assert any(SETTLE in rule for rule in rules) is said
    assert not look_skipped.drift_moved(root, commit, rules, set(), point)


@pytest.mark.parametrize("base", BASES.values(), ids=BASES)
def test_a_pair_with_a_missing_base_capture_prints_only_the_known_text(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    base: Pages,
) -> None:
    root, images = redrawn(tmp_path, monkeypatch, base, OLD)
    point = git(root, "rev-parse", "origin/main").strip()[:12]
    head = git(root, "rev-parse", "HEAD").strip()
    page = "b" if base else "a"
    drift = [
        f"a-{width}.png and b-{width}.png {SAME_PART} (Name `li` and Name `li`) with "
        f"radius 22 against 12 (limit 1 px) at {width} px; {ADVICE}"
        for width in sorted(WIDTHS, key=str)
    ]
    step = (
        f"the changed screen /{page} has no capture of /{page} at 390 px taken at the base {point}, so nothing shows whether the change makes it worse. "
        f"Commit your work, check out the base with `git switch --detach {point}`, serve it with the same data and signed-in role, run `python3 .hooks/hard-eng.py browser capture '<url>/{page}' --session <fresh-name> --name {page}-base`, with `--state <file>` when the page needs a sign-in, then switch back to the branch and serve it again. "
        "If the base's Hard Eng is older than the branch's, rebase the branch on the base branch first. "
        f"If a click step's control does not exist at the base, take the head state with `python3 .hooks/hard-eng.py browser capture --states <file> --session <fresh-name>`, then run it at the base with an entry named {page}-base, so the head records stay: the capture records the missing control, and this check then counts each finding of that state as new. "
        "A base with an older Hard Eng records nothing, so first update Hard Eng on the base branch, then rebase this branch on it, then take the base capture."
    )
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main") or ""
    assert problem.splitlines() == [*drift, step]
    capsys.readouterr()
    assert run_look(root, "codex", images)["outcome"] == "findings"
    hashes = [hashlib.sha256(image.read_bytes()).hexdigest() for image in images]
    assert capsys.readouterr().out.splitlines() == [
        *(f"Hard Eng: look: {line}" for line in [*drift, SETTLE]),
        "Hard Eng: look: sent 0 of 6 pictures to the reviewer; held back 0; 6 not sent because of measured findings",
        *(
            f"Hard Eng: look: {image.name} has measure findings, so the reviewer did not get it; "
            "fix them, capture again and run look for its clean read."
            for image in images
        ),
        f"Look review by code at {head}: findings",
        f"Record: {look.record_path(root, head, hashes)}",
        look.FINDINGS_NOTE,
    ]


def test_a_drift_with_no_branch_point_stays(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _ = redrawn(tmp_path, monkeypatch, OLD, OLD)
    head = git(root, "rev-parse", "HEAD").strip()
    assert len(look_skipped.drift_lines(root, head)) == len(WIDTHS)


def test_a_run_with_no_drift_never_asks_for_old_pairs(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def refuse(*args: object, **kwargs: object) -> list[str]:
        raise AssertionError("a run with no drift asked for old pairs")

    alike: Pages = {"a": [button(22)], "b": [button(22)]}
    root, images = redrawn(tmp_path, monkeypatch, alike, alike)
    install_agent(tmp_path, "claude", len(images), good_answer(len(images)))
    monkeypatch.setattr(look_skipped, "new_drift", refuse, raising=False)
    assert run_look(root, "codex", images)["outcome"] == "clean"
    monkeypatch.setitem(sys.modules, "look_skipped", None)
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None
