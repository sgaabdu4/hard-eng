"""The base of a Stop check after a move to another branch, and its words when no quick check ran."""

import json
from collections.abc import Callable
from pathlib import Path

import agent_hooks
import pytest
from conftest import add_origin, commit, git
from gate_config import JsonObject
from test_plans import install_native_hooks
from test_stop_checks import install_check

SESSION: JsonObject = {"session_id": "moved"}


OLD = "".join(f"old_{n} = {n}\n" for n in range(9))


def wrote(root: Path, name: str, text: str) -> str:
    (root / name).write_text(text)
    return commit(root, f"write {name}")


def moved_session(root: Path) -> tuple[Path, str, str]:
    """A session that starts on a branch with two unpushed commits: the file with the words of its check, the remote base and the stored commit."""
    seen = root.parent / "argv.txt"
    install_check(
        root, f"import sys\nopen({str(seen)!r}, 'w').write(' '.join(sys.argv))\n"
    )
    point = wrote(root, "shared.py", "old = 1\n")
    add_origin(root)
    git(root, "fetch", "-q", "origin")
    git(root, "switch", "-qc", "first")
    wrote(root, "shared.py", "fixed = 1\n")
    stored = wrote(root, "tool.py", OLD)
    assert agent_hooks.record_session(root, SESSION)
    return seen, point, stored


def base_of_the_check(root: Path, seen: Path) -> str:
    agent_hooks.completion(root, SESSION)
    return seen.read_text().split("--base ")[1].split()[0]


@pytest.mark.parametrize("commits", [0, 1])
def test_the_check_after_a_move_to_a_new_branch_runs_against_its_branch_point(
    repository: Path, commits: int
) -> None:
    seen, point, stored = moved_session(repository)
    git(repository, "switch", "-qc", "second", "origin/main")
    if commits:
        wrote(repository, "own.py", "value = 1\n")
    (repository / "open.py").write_text("value = 1\n")
    assert base_of_the_check(repository, seen) == point != stored


def away(root: Path) -> None:
    git(root, "switch", "-qc", "second", "origin/main")


def amended(root: Path) -> None:
    (root / "tool.py").write_text(OLD + "value = 2\n")
    git(root, "commit", "-qa", "--amend", "--no-edit")


def more(root: Path) -> None:
    wrote(root, "own.py", "value = 1\n")


def amended_after_a_visit(root: Path) -> None:
    away(root)
    git(root, "switch", "-q", "first")
    amended(root)


def amended_then_branched(root: Path) -> None:
    amended(root)
    git(root, "switch", "-qc", "second")


def branched_then_amended(root: Path) -> None:
    git(root, "switch", "-qc", "second")
    amended(root)


def squashed(root: Path) -> None:
    git(root, "reset", "-q", "--soft", "origin/main")
    commit(root, "one commit")
    git(root, "switch", "-qc", "second")


def merged(root: Path) -> None:
    away(root)
    more(root)
    git(root, "merge", "-q", "--no-ff", "-m", "merge", "first")


def squash_merged(root: Path) -> None:
    away(root)
    more(root)
    git(root, "merge", "-q", "--squash", "first")
    commit(root, "squash")


def copied_first(root: Path) -> None:
    away(root)
    git(root, "cherry-pick", "first")
    more(root)


def copied_last(root: Path) -> None:
    away(root)
    more(root)
    git(root, "cherry-pick", "first~1", "first")


def taken_open(root: Path) -> None:
    away(root)
    git(root, "checkout", "first", "--", "tool.py")


def uncommitted(root: Path) -> None:
    git(root, "reset", "-q", "HEAD~1")


def all_uncommitted(root: Path) -> None:
    git(root, "reset", "-q", "origin/main")
    git(root, "checkout", "--", "shared.py")


def left_untracked(root: Path) -> None:
    away(root)
    (root / "tool.py").write_text(OLD)


def renamed(root: Path) -> None:
    git(root, "mv", "tool.py", "kit.py")
    git(root, "commit", "-q", "--amend", "--no-edit")


def renamed_elsewhere(root: Path) -> None:
    away(root)
    git(root, "checkout", "first", "--", "tool.py")
    git(root, "mv", "tool.py", "kit.py")
    commit(root, "the old file with a new name")


def dropped(root: Path) -> None:
    git(root, "reset", "-q", "--hard", "HEAD~1")


def crossed(root: Path) -> None:
    """Two histories that merged each other, so they part at two commits."""
    away(root)
    side = wrote(root, "side.py", "side = 1\n")
    git(root, "switch", "-q", "first")
    git(root, "merge", "-q", "--no-ff", "-m", "side in", side)
    (root / ".hard-eng/sessions/moved.json").unlink()
    assert agent_hooks.record_session(root, SESSION)
    git(root, "switch", "-q", "second")
    git(root, "merge", "-q", "--no-ff", "-m", "first in", "first~1")
    assert len(git(root, "merge-base", "--all", "first", "HEAD").split()) == 2


@pytest.mark.parametrize(
    "change",
    [
        amended,
        more,
        amended_after_a_visit,
        amended_then_branched,
        branched_then_amended,
        squashed,
        merged,
        squash_merged,
        copied_first,
        copied_last,
        taken_open,
        uncommitted,
        all_uncommitted,
        left_untracked,
        renamed,
        renamed_elsewhere,
        dropped,
        crossed,
    ],
)
def test_the_stored_commit_stays_the_base_while_the_branch_holds_work_of_it(
    repository: Path, change: Callable[[Path], None]
) -> None:
    seen, _, _ = moved_session(repository)
    change(repository)
    state = repository / ".hard-eng/sessions/moved.json"
    stored = json.loads(state.read_text())["base"]
    (repository / "open.py").write_text("value = 1\n")
    assert base_of_the_check(repository, seen) == stored


def reset_away(root: Path) -> None:
    git(root, "switch", "-qc", "second")
    git(root, "reset", "-q", "--hard", "origin/main")


def same_name_again(root: Path) -> None:
    git(root, "checkout", "-q", "-B", "first", "origin/main")


def no_log(root: Path) -> None:
    away(root)
    git(root, "reflog", "expire", "--expire=now", "--all")


def odd_names(root: Path) -> None:
    git(root, "config", "log.showSignature", "true")
    away(root)
    (root / "caf\u00e9.py").write_text("value = 1\n")
    git(root, "add", ".")
    git(root, "-c", "i18n.commitEncoding=ISO-8859-1", "commit", "-qm", "caf\u00e9")


@pytest.mark.parametrize("change", [reset_away, same_name_again, no_log, odd_names])
def test_a_branch_that_holds_nothing_of_the_stored_side_gets_the_branch_point(
    repository: Path, change: Callable[[Path], None]
) -> None:
    seen, point, _ = moved_session(repository)
    change(repository)
    more(repository)
    assert base_of_the_check(repository, seen) == point


def test_a_new_branch_after_a_rename_on_the_old_one_gets_the_branch_point(
    repository: Path,
) -> None:
    seen, point, _ = moved_session(repository)
    git(repository, "mv", "shared.py", "common.py")
    commit(repository, "rename")
    (repository / ".hard-eng/sessions/moved.json").unlink()
    assert agent_hooks.record_session(repository, SESSION)
    away(repository)
    more(repository)
    assert base_of_the_check(repository, seen) == point


def test_a_small_change_that_no_quick_gate_reads_is_not_called_passed(
    repository: Path,
) -> None:
    install_native_hooks(repository, "raise SystemExit(0)")
    (repository / ".git/info/exclude").write_text(".hard-eng/\n__pycache__/\n")
    (repository / "notes.txt").write_text("one\n")
    commit(repository, "hooks")
    add_origin(repository)
    git(repository, "fetch", "-q", "origin")
    git(repository, "switch", "-qc", "work")
    assert agent_hooks.record_session(repository, SESSION)
    (repository / "notes.txt").write_text("two\n")
    shown = str(agent_hooks.completion(repository, SESSION, "claude"))
    assert "no quick check applies to this change" in shown, shown
    assert "quick checks passed" not in shown
