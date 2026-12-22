"""The step that `look` prints for a missing base capture: a test does the printed words in their order and `look` then passes, and no other state of the branch prints a step."""

import json
import re
from collections.abc import Callable
from pathlib import Path

import capture_fresh
import pytest
from conftest import commit, git
from gate_config import SOURCE_FILE
from test_look import good_answer, install_agent, look_project, run_look
from test_look_old_drift import OLD, SAME_PART, capture, redrawn
from test_look_saved_drift import NONE, step_in
from test_ui_quality import WIDTHS

project = pytest.fixture(look_project)

type Files = dict[str, str]
type Fields = dict[str, object]
type Shape = Callable[[Path], None]

TOOL: Files = {".hooks/browser.py": "x = 2\n"}
SCREEN: Files = {"src/App.tsx": "export const App = () => <p>Newer</p>;\n"}
MORE: Files = {"docs/x.json": "{}\n"}


def revision(text: str) -> Files:
    return {SOURCE_FILE: json.dumps({"revision": text}) + "\n"}


def write(root: Path, files: Files) -> None:
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)


def branch(root: Path, *commits: Files, name: str = "topic") -> None:
    """A branch from the base with one commit for each of these file sets."""
    git(root, "switch", "-q", "-C", name, "origin/main")
    for files in commits:
        write(root, files)
        commit(root, "work")


def merge(root: Path, other: str, files: Files) -> None:
    """Merge `other`; the merge commit itself also holds these files."""
    git(root, "merge", "-q", "--no-ff", "--no-commit", other)
    write(root, files)
    commit(root, "merge")


def as_it_is(root: Path) -> None:
    """The branch of `redrawn`: one commit with the screen edit."""


def update_merged(root: Path) -> None:
    branch(root, SCREEN, name="screen")
    branch(root, TOOL)
    merge(root, "screen", {})


def tool_in_the_merge(root: Path) -> None:
    branch(root, SCREEN, name="screen")
    branch(root, MORE)
    merge(root, "screen", TOOL)


def tool_after_two_lines(root: Path) -> None:
    branch(root, {".hooks/ui_axe.py": "x = 2\n"}, name="line")
    branch(root, TOOL)
    merge(root, "line", {})
    write(root, {".hooks/ui_fold.py": "x = 2\n"})
    commit(root, "more tool")
    write(root, SCREEN)
    commit(root, "screen")


def update_of(old: str, new: str) -> Shape:
    def shape(root: Path) -> None:
        branch(root, revision(old))
        git(root, "update-ref", "refs/remotes/origin/main", "HEAD")
        branch(root, TOOL | MORE | revision(new), SCREEN)

    return shape


COMPLETE: dict[str, Shape] = {
    "no capture tool change": as_it_is,
    "another Hard Eng file changes": lambda root: branch(
        root, SCREEN, {".hooks/look.py": "x = 2\n"}
    ),
    "the update is the first commit": lambda root: branch(root, TOOL, SCREEN),
    "the update is merged with the screen edit": update_merged,
}
NOT_A_RELEASE_FILE = "is neither installed by the update nor format-only"
STUCK: dict[str, tuple[Shape, str]] = {
    "a screen edit before the tool": (
        lambda root: branch(root, SCREEN, TOOL),
        f"src/App.tsx {NOT_A_RELEASE_FILE}",
    ),
    "a screen edit in the tool commit": (
        lambda root: branch(root, TOOL | SCREEN),
        f"src/App.tsx {NOT_A_RELEASE_FILE}",
    ),
    "the tool changes in a merge commit": (
        tool_in_the_merge,
        "No straight line from the base includes the changes to .hooks/browser.py",
    ),
    "the tool changes after two merged lines": (
        tool_after_two_lines,
        "has no matching capture tool on a straight line from the base",
    ),
    "a base with no recorded revision": (
        lambda root: branch(root, TOOL | MORE | revision("a" * 40), SCREEN),
        capture_fresh.NO_BASE_REVISION,
    ),
    "a revision that is not valid": (
        update_of("a" * 40, ""),
        "The installed revisions are missing or invalid",
    ),
}
ROUTE_PROBLEMS = (
    "git could not read the changed files",
    "The installed source trees could not be read",
    "The release has no verified check",
    "The release setup could not be verified",
    "docs/x.json differs from the file installed by this release",
    f"docs/x.json {NOT_A_RELEASE_FILE}",
)


def shots(root: Path, stem: str, page: str, fields: Fields) -> None:
    """The captures of this page at the checked-out commit, as `browser capture` records them."""
    for width in WIDTHS:
        record = capture(root, page, stem, OLD[page], width).with_suffix(".json")
        record.write_text(json.dumps(json.loads(record.read_text()) | fields))


def pages(root: Path) -> None:
    for page in OLD:
        shots(root, page, page, {})


WORDS = re.compile(
    r"(?P<save>Commit your work)"
    r"|`git switch --detach (?P<target>\w+)`"
    r"|(?:--name|entry named) (?P<page>\w+)-base\b"
    r"|(?P<back>`git switch -`|switch back to the branch)"
    r"|(?P<again>capture every page that you give to `look` again)"
)


def follow(root: Path, step: str) -> None:
    """Do the words of the printed step in the order of the text."""
    here = git(root, "branch", "--show-current").strip()
    saved = False
    for word in WORDS.finditer(step):
        if word["save"] and git(root, "status", "--porcelain").strip():
            commit(root, "my work")
            saved = True
        elif word["target"]:
            git(root, "switch", "-q", "--detach", word["target"])
        elif word["page"]:
            shots(root, f"{word['page']}-base", word["page"], {})
        elif word["back"]:
            git(root, "switch", "-q", "-" if "`" in word["back"] else here)
        elif word["again"] and saved:
            pages(root)
    assert git(root, "branch", "--show-current").strip() == here


def assert_no_step(shown: str) -> None:
    """The line after the last drift line is the one that the base prints there."""
    assert step_in(shown) == []
    lines = shown.splitlines()
    last = max(n for n, line in enumerate(lines) if SAME_PART in line)
    assert lines[last + 1].startswith("Hard Eng: look: sent 0 of 6 pictures")


def steps_followed(
    root: Path,
    images: list[Path],
    capsys: pytest.CaptureFixture[str],
    late: Files | None = None,
) -> int:
    """Block one `look`, do each printed step, and prove that `look` then passes; the count of steps. `late` is work that is open after the captures."""
    pages(root)
    write(root, late or {})
    capsys.readouterr()
    assert run_look(root, "codex", images)["outcome"] == "findings"
    shown = capsys.readouterr().out
    steps = step_in(shown)
    lines = shown.splitlines()
    last = max(n for n, line in enumerate(lines) if SAME_PART in line)
    assert lines[last + 1 : last + 1 + len(steps)] == steps
    assert "Hard Eng: look: sent 0 of 6 pictures" in lines[last + 1 + len(steps)]
    for step in steps:
        assert "no clean base capture: /a, /b. Use" in step
        follow(root, step)
        assert run_look(root, "codex", images)["outcome"] == "clean"
        assert step_in(capsys.readouterr().out) == []
    return len(steps)


@pytest.mark.parametrize("shape", COMPLETE.values(), ids=COMPLETE)
def test_look_passes_after_the_printed_step(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    shape: Shape,
) -> None:
    root, images = redrawn(tmp_path, monkeypatch, NONE, OLD)
    install_agent(tmp_path, "claude", len(images), good_answer(len(images)))
    shape(root)
    assert steps_followed(root, images, capsys) == 1


def test_look_passes_after_the_printed_step_with_open_work(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, images = redrawn(tmp_path, monkeypatch, NONE, OLD)
    install_agent(tmp_path, "claude", len(images), good_answer(len(images)))
    assert steps_followed(root, images, capsys, late=SCREEN) == 1


@pytest.mark.parametrize(("shape", "reason"), STUCK.values(), ids=STUCK)
def test_look_prints_no_step_that_it_cannot_complete(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    shape: Shape,
    reason: str,
) -> None:
    root, images = redrawn(tmp_path, monkeypatch, NONE, OLD)
    install_agent(tmp_path, "claude", len(images), good_answer(len(images)))
    shape(root)
    base = git(root, "merge-base", "origin/main", "HEAD").strip()
    head = git(root, "rev-parse", "HEAD").strip()
    assert reason in capture_fresh.update_commit(root, base, head)[1]
    assert steps_followed(root, images, capsys) == 0


@pytest.mark.parametrize("reason", ROUTE_PROBLEMS)
def test_look_prints_no_step_for_any_other_problem_of_the_update(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    reason: str,
) -> None:
    def problem(root: Path, base: str, commit: str) -> str:
        return reason

    root, images = redrawn(tmp_path, monkeypatch, NONE, OLD)
    install_agent(tmp_path, "claude", len(images), good_answer(len(images)))
    update_of("a" * 40, "b" * 40)(root)
    monkeypatch.setattr(capture_fresh, "update_path_problem", problem)
    assert steps_followed(root, images, capsys) == 0


BY_HAND: Fields = {"replay": None}
OTHER_FORMS: dict[str, dict[str, Fields]] = {
    "six captures at another window height": dict.fromkeys(
        OLD, BY_HAND | {"viewport_height": 844}
    ),
    "one page at another window height": {"b": BY_HAND | {"viewport_height": 844}},
    "steps by hand": {"b": BY_HAND | {"steps": ["click"], "step_targets": ["0f"]}},
    "a sign-in page at another window height": {
        "b": BY_HAND | {"viewport_height": 844, "manual_start": "/login"}
    },
    "a page measured by hand at the usual size": {"b": BY_HAND},
    "a states file": {
        "b": {
            "steps": ["click"],
            "replay": {"steps": [["click", "#open"]], "opening": "fresh"},
        }
    },
    "start scripts": {"b": {"start_scripts": ["0f"]}},
    "a page address that the record hides": {
        "b": {"replay": {"steps": [], "opening": "plain-batch"}}
    },
    "a landing address that the record hides": {"b": {"route_redacted": True}},
}


@pytest.mark.parametrize("based", [False, True], ids=["no base", "base of that page"])
@pytest.mark.parametrize("fields", OTHER_FORMS.values(), ids=OTHER_FORMS)
def test_look_prints_no_step_for_a_pair_with_a_page_of_another_form(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    fields: dict[str, Fields],
    based: bool,
) -> None:
    root, images = redrawn(tmp_path, monkeypatch, NONE, OLD)
    if based:
        here = git(root, "branch", "--show-current").strip()
        git(root, "switch", "-q", "--detach", "origin/main")
        shots(root, "b-base", "b", fields["b"])
        git(root, "switch", "-q", here)
    for page, form in fields.items():
        shots(root, page, page, form)
    capsys.readouterr()
    assert run_look(root, "codex", images)["outcome"] == "findings"
    assert_no_step(capsys.readouterr().out)
