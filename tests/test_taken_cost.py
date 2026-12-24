"""The search for taken plans: it does not run in a Stop that passes or that a gate refuses, and it starts Git at most two times when no plan is taken."""

from pathlib import Path

import pytest
from conftest import commit, git
from stop_trace import Traced, by_the_search, traced_stop
from test_swift import write
from test_taken_plans import (
    DONE,
    NOTES,
    OTHER,
    OWN,
    SMALL,
    TAKEN,
    made,
    plan,
    project,
    started,
)

THIRD = "features/third/PLAN.md"
GATE_FAILS = "raise SystemExit(1)"


def helper_stop(
    folder: Path, parent: dict[str, str], own: dict[str, str], gate: str = ""
) -> Traced:
    """A Stop of a helper branch whose parent branch adds these plans."""
    root = project(folder / "project", {}, gate)
    git(root, "switch", "-qc", "parent")
    write(root, NOTES | parent)
    commit(root, "the parent work")
    git(root, "switch", "-qc", "helper")
    started(root)
    write(root, SMALL | own)
    return traced_stop(root, "one", folder / "trace")


def processes(turn: Traced) -> set[str]:
    return {event.process for event in turn.events}


def added(turn: Traced) -> list[str]:
    """What the search for taken plans did: its import, its file opens and its process starts."""
    return [
        f"{event.process}: {event.kind} {event.detail}"
        for event in turn.events
        if event.kind == "import" or event.hidden or by_the_search(event)
    ]


@pytest.mark.parametrize(
    ("own", "gate", "verdict"),
    [({OWN: DONE}, "", "passes"), ({}, GATE_FAILS, "blocks")],
    ids=["passes", "a gate refuses"],
)
def test_a_stop_that_passes_or_that_a_gate_refuses_does_not_search(
    tmp_path: Path, own: dict[str, str], gate: str, verdict: str
) -> None:
    taken = plan("Complete") if verdict == "passes" else plan("Ready")
    turn = helper_stop(tmp_path, {TAKEN: taken}, own, gate)
    assert turn.verdict == verdict, turn.words
    assert added(turn) == []
    assert processes(turn) == {"hook", "first check"}


def test_the_count_sees_a_stop_that_always_searches(tmp_path: Path) -> None:
    root = project(tmp_path / "project", {})
    git(root, "switch", "-qc", "parent")
    write(root, NOTES | {TAKEN: plan("Complete")})
    commit(root, "the parent work")
    git(root, "switch", "-qc", "helper")
    started(root)
    write(root, SMALL | {OWN: DONE})
    hook = root / ".hooks/agent_hooks.py"
    first = "    from settings_merge import paused_turn\n"
    search = "    import taken_plans\n\n    taken_plans.taken_plans(root)\n"
    assert hook.read_text().count(first) == 1
    hook.write_text(hook.read_text().replace(first, first + search))
    turn = traced_stop(root, "one", tmp_path / "trace")
    assert any(each.startswith("hook: start git") for each in added(turn))


OLD = {f"features/old-{n}/PLAN.md": f"{DONE}\nNumber {n}.\n" for n in range(30)}
NOT_TAKEN = (
    "own plan beside old plans",
    "taken and edited",
    "source-deleted",
    "again-from-id",
    "no-record",
    "no known base",
)


@pytest.mark.parametrize("case", NOT_TAKEN)
def test_a_refusal_with_no_taken_plan_adds_two_git_starts_at_most(
    tmp_path: Path, case: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = project(tmp_path / "project", OLD)
    if case == "no known base":
        git(root, "remote", "remove", "origin")
        git(root, "branch", "-m", "main", "trunk")
        git(root, "config", "init.defaultBranch", "trunk")
    git(root, "switch", "-qc", "parent")
    alone = case == "own plan beside old plans"
    write(root, NOTES | ({} if alone else {TAKEN: plan("Ready")}))
    commit(root, "the parent work")
    how = case if case in {"source-deleted", "again-from-id", "no-record"} else "head"
    root = made(root, how, monkeypatch)
    started(root)
    edited = {TAKEN: plan("Ready") + "\nA note of the helper.\n"}
    own = {
        "own plan beside old plans": {OWN: plan("Ready")},
        "taken and edited": edited,
    }
    write(root, SMALL | own.get(case, {}))
    turn = traced_stop(root, "one", tmp_path / "trace")
    assert turn.verdict == "blocks", turn.words
    assert processes(turn) == {"hook", "first check"}
    assert turn.git_starts("hook", added=True) <= 2
    assert turn.git_starts("first check", added=True) == 0
    assert not [e for e in turn.events if e.kind == "write" and by_the_search(e)]
    assert any(event.kind == "import" for event in turn.events)


@pytest.mark.parametrize(
    ("taken", "hook", "check"),
    [((TAKEN,), 11, 10), ((TAKEN, OTHER, THIRD), 12, 11)],
    ids=["one", "three"],
)
def test_a_refused_stop_starts_git_as_often_as_planned(
    tmp_path: Path, taken: tuple[str, ...], hook: int, check: int
) -> None:
    """The limits are those of the cost table: the added starts of the hook, and those of the second check above the first."""
    turn = helper_stop(tmp_path, {name: plan("Ready") for name in taken}, {})
    assert turn.verdict == "passes", turn.words
    assert turn.git_starts("hook", added=True) <= hook
    first, second = map(turn.git_starts, ("first check", "second check"))
    assert 0 < second <= first + check
