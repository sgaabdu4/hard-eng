"""The steps that a failed update push prints for the project's own checks: a test does the named steps and nothing else, and the next update push then passes the check that refused the first one."""

import json
import re
from pathlib import Path
from unittest import mock

import debt
import pytest
import update_pr
import update_runner
from conftest import commit, git
from gate_config import BASE_FIRST
from test_debt_fix_place import (
    ADOPT,
    FAULTS,
    change_the_record,
)
from test_debt_hop import rule_blocks, todos
from test_update_pr import BRANCH, FakeGh
from test_update_pr_hygiene import (
    FAILING,
    NEW_PUSH_CHECK,
    PUSH_CODE,
    built,
    gh,
    remote_branch,
    world,
)

__all__ = ["built", "gh", "world"]

AGAIN = f"After it merges, run `{update_runner.UPDATE_COMMAND}` again."
NO_RECORD = (
    "main holds no hard-eng.debt.json yet, so the first record refuses most fixes "
    "beside the update (only `environments/*.json` fixes for HE-ENV-CONFIG and their "
    f"plan may be committed on {BRANCH}): fix other checks on main, in a separate pull "
    f"request. {BASE_FIRST} {AGAIN}"
)
MARKED = f"Fix its checks on main, in a separate pull request. {BASE_FIRST} {AGAIN}"
COUNTED = (
    f"Fix its checks on branch {BRANCH} only with clean non-schema "
    "`environments/*.json` fixes for HE-ENV-CONFIG and their plan, which stay uncounted "
    "in hard-eng.debt.json: commit them {where}, then run "
    f"`{update_runner.UPDATE_COMMAND}` from that worktree to push them. Fix other checks "
    f"on main first, in a separate pull request. In that pull request, also {ADOPT} and "
    "commit its changes. If HE-DEBT-SHRINK-ONLY still refuses that pull request, do the step "
    "that the refusal names. After the pull request merges, run "
    f"`{update_runner.UPDATE_COMMAND}` again."
)
OLDER_NO_RECORD = (
    "main holds no hard-eng.debt.json yet, so the first record refuses most fixes "
    "beside the update (only `environments/*.json` fixes for HE-ENV-CONFIG and their "
    f"plan may be committed on {BRANCH}): fix other checks on main. {BASE_FIRST} Then run "
    f"`{update_runner.UPDATE_COMMAND}` again."
)
OLDER_COUNTED = (
    f"Fix its checks on branch {BRANCH} {{where}}, commit there, then run "
    f"`{update_runner.UPDATE_COMMAND}` from that worktree to push the fix. Clean "
    "non-schema `environments/*.json` fixes for HE-ENV-CONFIG and their plan keep "
    "existing hard-eng.debt.json schedules uncounted; fix other checks on main first (or "
    "they count against hard-eng.debt.json). The next update can reuse a clean linked "
    "checkout."
)
FIX_ROWS = {
    "no record": NO_RECORD,
    "a mark": MARKED,
    "a share": COUNTED,
    "no share": COUNTED,
    "a waiting record": COUNTED,
}


def own_worktree(target: Path) -> str:
    folder = target.parent / f"{target.name}-hard-eng-update"
    return f"in its own worktree (`git worktree add {folder} {BRANCH}`)"


def on_base(target: Path, name: str) -> Path:
    """A worktree on a new branch from the base branch."""
    git(target, "fetch", "-q", "origin")
    place = target.parent / name
    git(target, "worktree", "add", "-q", "-b", name, str(place), "origin/main")
    return place


def merged(checkout: Path) -> None:
    git(checkout, "push", "-q", "--no-verify", "origin", "HEAD:main")
    git(checkout, "fetch", "-q", "origin")


def give_the_base(target: Path, held: str) -> None:
    base = on_base(target, "base-work")
    todos(base, 4 if held == "no share" else 30)
    commit(base, "Old findings")
    with mock.patch("plans.default_branch_point", return_value=None):
        assert debt.record(base, [], set(), {}, update=True) == 0
    path = base / debt.DEBT_FILE
    record = json.loads(path.read_text())
    if held in {"a mark", "a waiting record"}:
        branch = "develop" if held == "a mark" else "main"
        record = {"version": 1, "pending": branch, **record}
    if held == "no share":
        record["schedules"] = [{"total": 30, "prs": 0}]
    path.write_text(json.dumps(record, indent=2) + "\n")
    commit(base, "The record")
    merged(base)


def test_the_fix_steps_ask_for_no_fix_of_a_recorded_line_that_is_gone(
    built: tuple[Path, Path, Path],
) -> None:
    """The base fixed every recorded line and its record still holds them, so `adopt` alone passes the debt rule."""
    _, target, _ = built
    give_the_base(target, "a share")
    cleared = on_base(target, "cleared")
    (cleared / "src/many.py").write_text("good = 1\n")
    commit(cleared, "No old finding is left")
    merged(cleared)
    steps = update_pr.fix_steps(target, repair=False)
    assert not re.search(r"\b\d+ (of|more|lines|recorded|findings)\b", steps)

    fix = on_base(target, "fix")
    (fix / "fixed.txt").write_text("the fault is gone\n")
    assert debt.record(fix, [], set(), {}) == 0
    commit(fix, "Fix the check")
    debt.require_shrink(fix, "origin/main", full=True)


@pytest.mark.parametrize("pushed", [False, True], ids=["refused push", "failing PR"])
@pytest.mark.parametrize("held", FIX_ROWS)
def test_the_printed_fix_on_the_base_lets_the_next_update_publish(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    held: str,
    pushed: bool,
) -> None:
    _, target, remote = built
    if held != "no record":
        give_the_base(target, held)
    if pushed:
        assert update_pr.publish(target) == 0
        gh.pulls[0]["statusCheckRollup"] = FAILING
    else:
        monkeypatch.setenv(PUSH_CODE, "1")
    capsys.readouterr()
    assert update_pr.publish(target) == 1
    steps = FIX_ROWS[held].replace("{where}", own_worktree(target))
    assert steps in capsys.readouterr().out
    refused = remote_branch(remote)
    assert bool(refused) is pushed

    fix = on_base(target, "fix")
    (fix / "fixed.txt").write_text("the fault is gone\n")
    monkeypatch.delenv(PUSH_CODE, raising=False)
    gh.pulls = [{**pull, "statusCheckRollup": list[object]()} for pull in gh.pulls]
    commit(fix, "Fix the check")
    if held not in {"no record", "a mark"}:
        assert debt.record(fix, [], set(), {}) == 0
        commit(fix, "The record")
    if held == "a share":
        with pytest.raises(ValueError, match="Fix 3 more recorded findings, then run"):
            debt.require_shrink(fix, "origin/main", full=True)
        todos(fix, 27)
        assert debt.record(fix, [], set(), {}) == 0
        commit(fix, "The step of the refusal")
    debt.require_shrink(fix, "origin/main", full=True)
    assert rule_blocks(fix, "origin/main") == []
    merged(fix)
    capsys.readouterr()
    assert update_pr.publish(target) == 0, capsys.readouterr().out
    assert remote_branch(remote) == git(target, "rev-parse", BRANCH) != refused
    assert git(fix, "rev-parse", "HEAD") in git(remote, "rev-list", BRANCH).split()


@pytest.mark.parametrize("held", FIX_ROWS)
def test_the_fix_steps_of_a_repair_keep_the_older_words(
    built: tuple[Path, Path, Path], held: str
) -> None:
    """A repair brings no other release, so the debt rule counts an environment fix beside it."""
    _, target, _ = built
    if held != "no record":
        give_the_base(target, held)
    git(target, "update-ref", f"refs/remotes/origin/{BRANCH}", "origin/main")
    older = OLDER_NO_RECORD if held == "no record" else OLDER_COUNTED
    expected = older.replace("{where}", own_worktree(target))
    assert update_pr.fix_steps(target) == expected
    assert update_pr.fix_steps(target, repair=True) == expected


@pytest.mark.parametrize("here", ["no branch", "the new release"])
def test_the_next_step_of_a_failing_repair_pull_request_keeps_the_older_words(
    built: tuple[Path, Path, Path], gh: FakeGh, here: str
) -> None:
    """The pull request holds the branch on origin, and this clone has no update branch or another one."""
    _, target, _ = built
    git(
        target,
        "push",
        "-q",
        "--no-verify",
        "origin",
        f"+origin/main:refs/heads/{BRANCH}",
    )
    if here == "no branch":
        git(target, "branch", "-D", BRANCH)
    gh.shown_head = git(target, "rev-parse", "origin/main")
    pull = {"url": "https://example.com/pull/7", "title": update_pr.REPAIR_TITLE}
    gh.pulls = [{**pull, "statusCheckRollup": FAILING, "isCrossRepository": False}]
    assert OLDER_NO_RECORD in update_pr.next_step(target)


@pytest.mark.parametrize("held", ["no record", "a share"])
@pytest.mark.parametrize("fault", FAULTS)
def test_a_record_that_is_made_again_goes_out_with_update_pr(
    built: tuple[Path, Path, Path],
    gh: FakeGh,
    capsys: pytest.CaptureFixture[str],
    fault: str,
    held: str,
) -> None:
    """After `adopt --update` and its commit, `update-pr` pushes the record, and the hook runs the update's own check."""
    _, target, remote = built
    if held == "no record":
        base = on_base(target, "base-work")
        todos(base, 2)
        commit(base, "Old findings")
        merged(base)
    else:
        give_the_base(target, held)
    assert update_runner.apply_update(target) == 0
    assert update_pr.publish(target) == 0
    work = target.parent / "record"
    git(target, "worktree", "add", "-q", str(work), BRANCH)
    path = work / debt.DEBT_FILE
    kept = path.read_text()
    change_the_record(work, fault)
    commit(work, "A changed record")
    git(work, "push", "-q", "--no-verify", "origin", BRANCH)

    assert update_pr.scan_update(work, BRANCH)
    assert path.read_text() == kept
    tip = commit(work, "The record")
    capsys.readouterr()
    assert update_pr.publish(work) == 0
    assert f"{NEW_PUSH_CHECK} with refs" in capsys.readouterr().out
    assert remote_branch(remote) == tip
