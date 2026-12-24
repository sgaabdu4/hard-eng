"""An update that deletes files names the project lines that still name them."""

import shutil
import subprocess
from pathlib import Path

import pytest
import update
import update_drops
import update_runner
from conftest import commit, git
from test_update_pr import FakeGh, publish, use_fake_gh
from test_updates import select_release

SKILL = ".agents/skills/client-report"
DELETED = f"{SKILL}/SKILL.md"
HEADING = (
    "This update deletes files that these project lines still name; "
    "fix the lines in this update:"
)
FAILED = "\nHard Eng could not search for project lines that name the deleted files: "


@pytest.fixture
def dropping(tmp_path: Path) -> Path:
    """A project whose last commit deletes a hook file and a whole skill, and whose own files name both."""
    root = tmp_path / "project"
    (root / SKILL).mkdir(parents=True)
    (root / ".hooks").mkdir()
    git(tmp_path, "init", "-q", str(root))
    git(root, "config", "user.name", "Fixture")
    git(root, "config", "user.email", "fixture@example.invalid")
    (root / DELETED).write_text("a skill\n")
    (root / ".hooks/old.py").write_text("old\n")
    commit(root, "the old release")
    (root / DELETED).unlink()
    (root / ".hooks/old.py").unlink()
    (root / ".hooks/new.py").write_text("# was .hooks/old.py\n")
    return root


def note(root: Path, text: str) -> list[str]:
    (root / "notes.md").write_text(text)
    commit(root, "the update")
    return update_drops.naming_note(root, "HEAD~1", "HEAD").splitlines()


def test_an_update_names_the_project_lines_that_still_name_a_deleted_file(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = release
    (target / "scripts").mkdir(exist_ok=True)
    (target / "scripts/skills.py").write_text(f'SKILLS = [\n    "{SKILL}",\n]\n')
    (target / "scripts/note.md").write_text(f"Read ./{DELETED}.\n")
    commit(target, "the project's own list")
    shutil.rmtree(source / SKILL)
    select_release(source, monkeypatch)

    first, _, rest = update.update(target).partition("\n")

    assert first.startswith("Updated Hard Eng to ")
    assert rest.splitlines() == [
        HEADING,
        f"  scripts/note.md:1: {DELETED}",
        f"  scripts/skills.py:2: {SKILL}",
    ]


@pytest.fixture
def waiting(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, FakeGh]:
    """A project whose update branch waits, deletes a skill and leaves a line that names it."""
    source, target, _ = feature
    (target / "notes.md").write_text(f"Read {DELETED}.\n")
    commit(target, "a line that names a skill file")
    git(target, "push", "-q", "--no-verify", "origin", "HEAD:main")
    shutil.rmtree(source / SKILL)
    select_release(source, monkeypatch)
    assert update_runner.apply_update(target) == 0
    return target, use_fake_gh(monkeypatch)


def test_update_pr_names_the_lines_before_it_pushes(
    waiting: tuple[Path, FakeGh],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    target, gh = waiting

    assert publish(target, monkeypatch) == 0

    out = capsys.readouterr().out
    assert f"{HEADING}\n  notes.md:1: {DELETED}\n" in out
    assert out.index(HEADING) < out.index("Hard Eng update PR ")
    assert gh.verbs().count("pr create") == 1


def test_update_pr_names_no_line_that_the_update_branch_no_longer_holds(
    waiting: tuple[Path, FakeGh],
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    target, _ = waiting
    tree = tmp_path / "fix"
    git(target, "worktree", "add", "-q", str(tree), update_runner.UPDATE_BRANCH)
    (tree / "notes.md").write_text("Read the guide.\n")
    commit(tree, "fix the line")

    assert publish(target, monkeypatch) == 0

    assert HEADING not in capsys.readouterr().out


@pytest.mark.parametrize(
    ("line", "named"),
    [
        ("run .hooks/old.py", ".hooks/old.py"),
        ("@.hooks/old.py", ".hooks/old.py"),
        ("../../.hooks/old.py:3", ".hooks/old.py"),
        ('"$ROOT/.hooks/old.py"', ".hooks/old.py"),
        ("${ROOT}/.hooks/old.py.", ".hooks/old.py"),
        (f"[{SKILL}/]", SKILL),
        (f"{SKILL}/scripts/run.py", f"{SKILL}/scripts/run.py"),
        ("my.hooks/old.py", ""),
        ("https://example.com/blob/main/.hooks/old.py", ""),
        (".hooks/old.py.orig .hooks/old.python .hooks/old.py-x", ""),
        (f"{SKILL}s", ""),
    ],
)
def test_only_a_whole_path_is_named(dropping: Path, line: str, named: str) -> None:
    expected = [HEADING, f"  notes.md:2: {named}"] if named else []

    assert note(dropping, f"a line\n{line}\n") == ["", *expected][: 3 * bool(named)]


def test_a_long_list_ends_in_a_count(dropping: Path) -> None:
    lines = note(dropping, ".hooks/old.py\n" * 23)

    assert lines[2:] == [
        *(f"  notes.md:{number}: .hooks/old.py" for number in range(1, 21)),
        "  and 3 more",
    ]


def test_a_skill_folder_that_keeps_a_file_is_not_deleted(dropping: Path) -> None:
    (dropping / SKILL / "own.md").write_text("the project's own\n")

    assert note(dropping, f"{SKILL}\n{DELETED}\n") == [
        "",
        HEADING,
        f"  notes.md:2: {DELETED}",
    ]


def test_an_update_that_deletes_nothing_searches_nothing(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = release
    (target / "notes.md").write_text(f"Read {DELETED}.\n")
    commit(target, "a line that names a kept file")
    select_release(source, monkeypatch)
    searched: list[str] = []

    def recording(_root: Path, _before: str, after: str) -> str:
        searched.append(after)
        return ""

    monkeypatch.setattr(update_drops, "naming_note", recording)

    assert "\n" not in update.update(target)
    assert searched == []


@pytest.mark.parametrize(
    ("result", "reason"),
    [
        (
            subprocess.TimeoutExpired("git", 10),
            "it took more than 10 seconds.",
        ),
        (OSError(7, "Argument list too long"), "Argument list too long."),
        (subprocess.CompletedProcess([], 128, b"", b"fatal: bad\nmore"), "fatal: bad"),
    ],
)
def test_a_failed_search_is_named_and_the_update_goes_on(
    dropping: Path,
    monkeypatch: pytest.MonkeyPatch,
    result: Exception | subprocess.CompletedProcess[bytes],
    reason: str,
) -> None:
    commit(dropping, "the update")

    def deleted(_root: Path, _before: str, _after: str) -> list[str]:
        return [".hooks/old.py"]

    monkeypatch.setattr(update_drops, "deleted_names", deleted)

    def failing(*_args: object, **_options: object) -> object:
        if isinstance(result, Exception):
            raise result
        return result

    monkeypatch.setattr(update_drops.subprocess, "run", failing)

    assert update_drops.naming_note(dropping, "HEAD~1", "HEAD") == f"{FAILED}{reason}"
