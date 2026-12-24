"""Whose plan it is, and which answer a Stop gives when the search for taken plans or its second look cannot help: the first refusal is never lost."""

import json
from collections.abc import Callable
from pathlib import Path

import pytest
from conftest import commit, draft_plan, git
from gate_config import JsonObject
from test_swift import write
from test_taken_plans import (
    ALSO,
    BLOCK_COMMENT,
    DONE,
    EPIC,
    NEEDS_COMPLETE,
    NOTES,
    OWN,
    QUICK,
    READY,
    SMALL,
    TAKEN,
    WORDS,
    Files,
    counted_checks,
    from_another_checkout,
    helper,
    plan,
    project,
    started,
    stop,
)

import taken_plans

LAST = "features/zeta/PLAN.md"
BLOCKS = "blocks"
PASSES = "passes"


def pull_name(root: Path) -> None:
    git(root, "update-ref", "refs/remotes/pr-12", "HEAD")


def pull_name_alone(root: Path) -> None:
    pull_name(root)
    git(root, "branch", "-qD", "parent")


def torn_branch_log(root: Path) -> None:
    with (root / ".git/logs/refs/heads/helper").open("a") as log:
        log.write("0123abc\n")


def torn_checkout_log(root: Path) -> None:
    with (root / ".git/logs/HEAD").open("a") as log:
        log.write("0123abc 0123abd Some")


def no_checkout_log(root: Path) -> None:
    (root / ".git/logs/HEAD").unlink()


SHAPES: dict[str, tuple[Callable[[Path], None], str]] = {
    "a remote name with one part": (pull_name, PASSES),
    "only a remote name with one part": (pull_name_alone, BLOCKS),
    "a torn line in the log of the branch": (torn_branch_log, BLOCKS),
    "a torn line in the log of the checkout": (torn_checkout_log, BLOCKS),
    "no log of the checkout": (no_checkout_log, BLOCKS),
}


@pytest.mark.parametrize("shape", SHAPES)
def test_a_name_or_log_that_does_not_tell_enough_keeps_the_first_answer(
    tmp_path: Path, shape: str
) -> None:
    change, verdict = SHAPES[shape]
    root = project(tmp_path / "project", {})
    payload = helper(root, READY)
    change(root)
    write(root, SMALL)
    shown = stop(root, payload)
    assert shown.verdict == verdict
    assert (f"Hard Eng: {WORDS}" in shown.words) == (verdict == BLOCKS)


@pytest.mark.parametrize("error", [KeyError, RuntimeError, AttributeError, TypeError])
def test_no_error_of_the_search_loses_the_first_answer(
    tmp_path: Path, error: type[Exception], monkeypatch: pytest.MonkeyPatch
) -> None:
    root = project(tmp_path / "project", {})
    payload = helper(root, READY)
    write(root, SMALL)

    def fail(*_arguments: object) -> set[str]:
        raise error("it stops here")

    monkeypatch.setattr(taken_plans, "taken_plans", fail)
    shown = stop(root, payload)
    assert shown.verdict == BLOCKS
    assert f"Hard Eng: {WORDS}" in shown.words


def commits_it(root: Path) -> None:
    git(root, "switch", "-qc", "plan-x")
    write(root, READY)
    commit(root, "the own plan")


def commits_it_in_two_steps(root: Path) -> None:
    git(root, "switch", "-qc", "plan-x")
    write(root, {TAKEN: plan("Draft")})
    commit(root, "a first text")
    write(root, READY)
    commit(root, "the own plan")


def amends_it(root: Path) -> None:
    git(root, "switch", "-qc", "plan-x")
    write(root, NOTES)
    commit(root, "a note")
    write(root, READY)
    git(root, "add", ".")
    git(root, "commit", "-q", "--amend", "--no-edit")


def commits_more_after_it(root: Path) -> None:
    commits_it(root)
    git(root, "branch", "kept")
    write(root, {TAKEN: f"{READY[TAKEN]}\nA later note.\n"})
    commit(root, "the own plan again")
    git(root, "switch", "-q", "kept")


def takes_it(root: Path) -> None:
    from_another_checkout(root, NOTES | READY)


def merges_it(root: Path) -> None:
    from_another_checkout(root, NOTES | READY)
    git(root, "switch", "-qc", "plan-x", "main")
    write(root, {"a.py": "value = 7\n"})
    commit(root, "own code")
    git(root, "merge", "-q", "--no-edit", "parent")


def rebases_it(root: Path) -> None:
    from_another_checkout(root, NOTES | READY)
    git(root, "switch", "-q", "main")
    write(root, {"a.py": "value = 7\n"})
    commit(root, "the base moves")
    git(root, "switch", "-q", "helper")
    git(root, "rebase", "-q", "main")


WRITERS: dict[str, tuple[Callable[[Path], None], str]] = {
    "the session commits it": (commits_it, BLOCKS),
    "the session commits it in two steps": (commits_it_in_two_steps, BLOCKS),
    "the session amends it": (amends_it, BLOCKS),
    "the session commits more after it": (commits_more_after_it, BLOCKS),
    "another checkout commits it": (takes_it, PASSES),
    "another checkout commits it and the session merges it": (merges_it, PASSES),
    "another checkout commits it and the session rebases it": (rebases_it, PASSES),
}


@pytest.mark.parametrize("writer", WRITERS)
def test_a_plan_that_this_checkout_committed_in_the_session_is_its_own(
    tmp_path: Path, writer: str
) -> None:
    make, verdict = WRITERS[writer]
    root = project(tmp_path / "project", {})
    payload = started(root)
    make(root)
    git(root, "switch", "-qc", "feat-x")
    write(root, SMALL)
    shown = stop(root, payload)
    assert shown.verdict == verdict, shown.words
    assert (f"Hard Eng: {WORDS}" in shown.words) == (verdict == BLOCKS)


@pytest.mark.parametrize(
    ("age", "verdict"), [(-3600, PASSES), (3600, BLOCKS)], ids=["earlier", "in it"]
)
def test_the_time_of_a_commit_tells_whether_the_session_made_it(
    tmp_path: Path, age: int, verdict: str
) -> None:
    """The session starts on the base branch, where the checkout was before and after the commit of the plan."""
    root = project(tmp_path / "project", {})
    payload = started(root)
    commits_it(root)
    git(root, "switch", "-q", "main")
    git(root, "switch", "-qc", "feat-x", "plan-x")
    state = root / ".hard-eng/sessions/one.json"
    saved = json.loads(state.read_text())
    saved["started"] -= age
    state.write_text(json.dumps(saved))
    write(root, SMALL)
    assert stop(root, payload).verdict == verdict


@pytest.mark.parametrize("checkout", ["the same", "a new one"])
def test_a_session_with_no_known_start_owns_each_commit_of_its_checkout(
    tmp_path: Path, checkout: str
) -> None:
    root = project(tmp_path / "project", {})
    git(root, "switch", "-qc", "parent")
    write(root, NOTES | READY)
    commit(root, "the parent work")
    if checkout == "the same":
        git(root, "switch", "-qc", "helper")
    else:
        other = root.parent / "helper"
        git(root, "worktree", "add", "-q", "-b", "helper", str(other))
        root = other
    write(root, SMALL)
    payload: JsonObject = {"session_id": "unknown"}
    assert stop(root, payload).verdict == (BLOCKS if checkout == "the same" else PASSES)


def test_a_turn_that_both_looks_refuse_shows_the_first_refusal_first(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = project(tmp_path / "project", {})
    payload = helper(root, READY)
    write(root, SMALL | {LAST: plan("Ready")})
    runs = counted_checks(monkeypatch)
    shown = stop(root, payload)
    first, _, below = shown.words.partition(ALSO)
    assert len(runs) == 2
    assert shown.verdict == BLOCKS
    assert f"Hard Eng: {WORDS}" in first
    assert below.startswith(f" ({TAKEN}):\n")
    assert f"Hard Eng: {LAST}: {NEEDS_COMPLETE}" in below
    assert TAKEN not in below.partition("\n")[2]


def test_a_refusal_that_both_looks_give_is_shown_once(tmp_path: Path) -> None:
    root = project(tmp_path / "project", {})
    payload = helper(root, READY)
    write(root, SMALL | {LAST: plan("Complete", "Pending")})
    shown = stop(root, payload)
    assert shown.verdict == BLOCKS
    assert f"Hard Eng: {LAST}: Verification: " in shown.words
    assert ALSO not in shown.words


UNFINISHED = {TAKEN: plan("Complete", "Pending")}
ASKS = {EPIC: draft_plan(DONE, "Clarification", "Who signs off?")}
A_NOTE = {"features/epic/notes.md": "# Notes\n"}
PLAN_TURNS: dict[str, tuple[Files, Files, str]] = {
    "only the taken plan": (
        {},
        {},
        "No changes of this branch since session base in R",
    ),
    "a note beside a Draft plan that waits": (ASKS, A_NOTE, "Planning-only; "),
}


@pytest.mark.parametrize("row", PLAN_TURNS)
def test_a_second_look_says_that_the_gates_ran(tmp_path: Path, row: str) -> None:
    held, work, words = PLAN_TURNS[row]
    root = project(tmp_path / "project", held)
    payload = started(root)
    from_another_checkout(root, UNFINISHED)
    write(root, work)
    shown = stop(root, payload)
    assert shown.verdict == PASSES
    assert words in shown.words
    assert "the code checks passed" in shown.words
    assert "no code checks run" not in shown.words


def test_a_second_look_before_the_gates_says_that_none_ran(tmp_path: Path) -> None:
    root = project(tmp_path / "project", {})
    payload = started(root)
    from_another_checkout(root, UNFINISHED)
    write(root, BLOCK_COMMENT)
    shown = stop(root, payload)
    assert shown.verdict == BLOCKS
    assert "the code checks passed" not in shown.words


def test_a_passed_second_look_leaves_the_words_of_the_plan_stage(
    tmp_path: Path,
) -> None:
    root = project(tmp_path / "project", {})
    payload = started(root)
    from_another_checkout(root, UNFINISHED)
    write(root, SMALL | {OWN: DONE})
    assert stop(root, payload) == (PASSES, QUICK)
