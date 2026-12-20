"""`challenge` on a clean checkout whose head holds the tree of its branch point, with no join since, prints one line before any step that can write a record, in both routes; every other case takes its route as today."""

import subprocess
from pathlib import Path
from unittest.mock import Mock

import challenge
import challenge_host
import pytest
from conftest import commit, git
from test_challenge_carry import REVIEW
from test_challenge_host import ASKER, PLAIN, session

ROUTES = pytest.mark.parametrize("marks", [ASKER, {}], ids=["asking", "local"])


def answered(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    marks: dict[str, str],
    base: str | None = None,
) -> tuple[int, str, Mock]:
    local = Mock(return_value=0)
    monkeypatch.setattr(challenge_host, "challenge", local)
    session(monkeypatch, marks)
    capsys.readouterr()
    code = challenge_host.host_review(branch, base, None, PLAIN)
    return code, capsys.readouterr().out, local


def gets_the_one_line(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    marks: dict[str, str],
    base: str | None = None,
) -> None:
    """The whole output is the one line, the code is 0, no review starts, and no record and no request file is written."""
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "rev-parse", "main")
    before = sorted(challenge.store(branch, head).parent.glob("*"))
    code, shown, local = answered(branch, monkeypatch, capsys, marks, base)
    assert shown == (
        f"Independent review at {head}: nothing to review: the branch has no change "
        f"past its branch point {point[:12]}; no review runs and no record is written.\n"
    )
    assert code == 0
    local.assert_not_called()
    assert sorted(challenge.store(branch, head).parent.glob("*")) == before
    assert challenge_host.requests(branch) == []


def added_and_reverted(branch: Path) -> str:
    """A clean review of a branch that only adds a plan, then a commit that removes the plan again; the reviewed commit."""
    (branch / "features/task").mkdir(parents=True)
    (branch / "features/task/PLAN.md").write_text("# Task\n")
    added = commit(branch, "plan")
    point = git(branch, "merge-base", "HEAD", "main")
    challenge.save(branch, (added, point), "codex", ("clean", REVIEW), closing=[])
    git(branch, "rm", "-q", "features/task/PLAN.md")
    commit(branch, "revert the plan")
    return added


def test_an_added_and_reverted_change_gets_the_one_line_answer_in_the_asking_route(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    added_and_reverted(branch)
    gets_the_one_line(branch, monkeypatch, capsys, ASKER)


def test_an_added_and_reverted_change_gets_the_one_line_answer_in_the_local_route(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    added_and_reverted(branch)
    gets_the_one_line(branch, monkeypatch, capsys, {})


@ROUTES
@pytest.mark.parametrize("named", [True, False], ids=["reviewed-commit", "unknown"])
def test_an_added_and_reverted_change_gets_the_one_line_answer_for_any_base(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    marks: dict[str, str],
    named: bool,
) -> None:
    added = added_and_reverted(branch)
    base = added if named else "no-such-base"
    gets_the_one_line(branch, monkeypatch, capsys, marks, base)


@ROUTES
def test_a_branch_with_no_change_past_its_branch_point_gets_no_review_and_no_record(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    marks: dict[str, str],
) -> None:
    gets_the_one_line(branch, monkeypatch, capsys, marks)


@ROUTES
def test_nothing_to_review_comes_before_an_old_record_of_the_head(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    marks: dict[str, str],
) -> None:
    head = git(branch, "rev-parse", "HEAD")
    challenge.save(branch, (head, head), "codex", ("clean", REVIEW), closing=[])
    gets_the_one_line(branch, monkeypatch, capsys, marks)


def joined_with_the_base_tree(branch: Path) -> None:
    """The base and the branch edit the same line, and the branch merges the base, resolving the conflict by hand to the base's line: the head holds the base's tree."""
    git(branch, "checkout", "-q", "main")
    (branch / "app.py").write_text("value = 2\n")
    commit(branch, "the base edits the line")
    git(branch, "checkout", "-q", "feature")
    (branch / "app.py").write_text("value = 3\n")
    commit(branch, "the branch edits the line")
    merged = ["git", "merge", "-q", "main"]
    conflict = subprocess.run(merged, check=False, cwd=branch, capture_output=True)
    assert conflict.returncode == 1
    (branch / "app.py").write_text("value = 2\n")
    commit(branch, "join the base, keeping its line")


@ROUTES
def test_a_join_that_holds_the_base_tree_after_a_hand_resolution_takes_the_review_route(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    marks: dict[str, str],
) -> None:
    joined_with_the_base_tree(branch)
    assert git(branch, "rev-parse", "HEAD^{tree}") == git(
        branch, "rev-parse", "main^{tree}"
    )
    _, shown, local = answered(branch, monkeypatch, capsys, marks)
    assert "nothing to review" not in shown
    assert (local.call_count, len(challenge_host.own_requests(branch))) == (
        (0, 1) if marks else (1, 0)
    )


@pytest.mark.parametrize("name", ["extra.py", "app.py"], ids=["new", "changed"])
def test_a_host_session_with_a_new_or_changed_file_at_the_branch_point_is_refused_as_today(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    name: str,
) -> None:
    (branch / name).write_text("value = 5\n")
    head = git(branch, "rev-parse", "HEAD")
    code, shown, local = answered(branch, monkeypatch, capsys, ASKER)
    assert code == 1
    assert (
        f"Independent review at {head}: not started: this checkout has changed or new files"
        in shown
    )
    assert "nothing to review" not in shown
    local.assert_not_called()


def test_the_local_route_with_a_new_or_changed_file_at_the_branch_point_runs_as_today(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    (branch / "extra.py").write_text("value = 5\n")
    _, shown, local = answered(branch, monkeypatch, capsys, {})
    assert "nothing to review" not in shown
    local.assert_called_once()
    (branch / "app.py").write_text("value = 5\n")
    code, shown, local = answered(branch, monkeypatch, capsys, {})
    assert (code, shown) == (
        1,
        "not done: the working tree has uncommitted changes; commit them first\n",
    )
    local.assert_not_called()
