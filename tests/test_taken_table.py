"""The generated table of a Stop: the state of a taken plan crossed with the state of the branch's own plan."""

from pathlib import Path
from typing import NamedTuple

import pytest
from conftest import commit, git
from gate_config import JsonObject
from test_plan_parent import with_parent
from test_swift import write
from test_taken_plans import (
    DONE,
    EPIC,
    LINES,
    MISSING,
    NOTES,
    OWN,
    QUICK,
    RULES,
    SMALL,
    STEP,
    TAKEN,
    Answer,
    plan,
    project,
    same_answer,
    started,
    stop,
    undrawn,
)

LAST = "features/zeta/PLAN.md"
BUILDING = (
    "Hard Eng: build in progress; checks pass at Ready. "
    "Finish needs Complete + `check --plan-stage Complete`."
)
STATES = [
    (status, result)
    for status in ("Ready", "Complete")
    for result in ("Passed", "Pending", "none")
]
BASE_PASSES = {"b": BUILDING, "q": QUICK}


def text(state: str, result: str) -> str:
    """A plan in this state; the result `none` is a plan with no result line."""
    if state == "Draft":
        return undrawn()
    whole = plan(state, result)
    return whole.replace(f"\nResult: {result}\n", "\n") if result == "none" else whole


def turn(
    root: Path, parent: dict[str, str], own: dict[str, str], earlier: bool
) -> Answer:
    """A Stop after a small edit; the branch has its own plan already when `earlier`."""
    project(root, {})
    git(root, "switch", "-qc", "parent")
    write(root, {"a.py": "value = 9\n"} | parent)
    commit(root, "the parent work")
    git(root, "switch", "-qc", "helper")
    if own and earlier:
        write(root, own)
        commit(root, "the own plan")
    payload: JsonObject = started(root)
    write(root, SMALL | ({} if earlier else own))
    return stop(root, payload)


class Row(NamedTuple):
    """The names of the taken plans, the own plan, the answers of the base and the wanted answers, one letter for each state: b and q pass, - blocks. `kept` is a taken parent of the own step, which stays."""

    taken: tuple[str, ...]
    own: dict[str, str]
    earlier: bool
    base: str
    wanted: str
    kept: str = ""


def step(state: str, result: str) -> dict[str, str]:
    return {STEP: with_parent(text(state, result), EPIC)}


ONE, TWO, ABOVE = (TAKEN,), (TAKEN, LAST), (TAKEN, EPIC)
ROWS = {
    "no own plan": Row(ONE, {}, False, "-b-q--", "qbqqqq"),
    "Ready Passed earlier": Row(
        ONE, {OWN: text("Ready", "Passed")}, True, "------", "------"
    ),
    "Ready Passed now": Row(
        ONE, {OWN: text("Ready", "Passed")}, False, "------", "------"
    ),
    "Ready Pending earlier": Row(
        ONE, {OWN: text("Ready", "Pending")}, True, "-b-b--", "bbbbbb"
    ),
    "Ready Pending now": Row(
        ONE, {OWN: text("Ready", "Pending")}, False, "bbbb--", "bbbbbb"
    ),
    "Complete Passed earlier": Row(ONE, {OWN: DONE}, True, "-b-q--", "qbqqqq"),
    "Complete Passed now": Row(ONE, {OWN: DONE}, False, "---q--", "qqqqqq"),
    "Complete Pending earlier": Row(
        ONE, {OWN: text("Complete", "Pending")}, True, "------", "------"
    ),
    "Complete Pending now": Row(
        ONE, {OWN: text("Complete", "Pending")}, False, "------", "------"
    ),
    "first in order": Row(
        (LAST,), {OWN: text("Ready", "Pending")}, True, "-b-b--", "bbbbbb"
    ),
    "two taken": Row(TWO, {OWN: text("Ready", "Pending")}, True, "-b-b--", "bbbbbb"),
    "own Ready step, taken parent": Row(
        ABOVE, step("Ready", "Pending"), True, "-b----", "-b----", EPIC
    ),
    "own Complete step, taken parent": Row(
        ABOVE, step("Complete", "Passed"), True, "-b-q--", "qbqq--", EPIC
    ),
    "own Draft parent, taken step": Row(
        (STEP,), {EPIC: undrawn()}, True, "------", "------"
    ),
    "own Ready parent, taken step": Row(
        (STEP,), {EPIC: text("Ready", "Pending")}, True, "-b-b--", "bbbbbb"
    ),
    "own Complete parent, taken step": Row(
        (STEP,), {EPIC: DONE}, True, "---q--", "qqqqqq"
    ),
}


def letter(answer: Answer) -> str:
    said = {words: name for name, words in BASE_PASSES.items()}
    return "-" if answer.verdict == "blocks" else said[answer.words]


@pytest.mark.parametrize("name", ROWS)
def test_a_stop_answers_as_without_the_taken_plans_unless_the_base_passes(
    tmp_path: Path, name: str
) -> None:
    row = ROWS[name]
    wrong = {}
    without: dict[str, Answer] = {}
    letters = ""
    for number, state in enumerate(STATES):
        plans = {
            path: step(*state)[STEP] if path == STEP else text(*state)
            for path in row.taken
        }
        kept = {row.kept: plans[row.kept]} if row.kept else {}
        key = str(number) if kept else "all"
        if key not in without:
            root = tmp_path / f"without-{key}/project"
            without[key] = turn(root, kept, row.own, row.earlier)
        shown = turn(tmp_path / f"{number}/project", plans, row.own, row.earlier)
        letters += letter(shown)
        passed = BASE_PASSES.get(row.base[number])
        wanted = Answer("passes", passed) if passed else without[key]
        same = shown == wanted if passed else same_answer(shown, wanted)
        if not same:
            wrong[state] = (shown, wanted)
    assert letters == row.wanted
    assert wrong == {}


def base_moves(root: Path, name: str, words: str) -> None:
    """The base branch changes this plan, and `origin` holds the change."""
    git(root, "switch", "-q", "main")
    write(root, {name: words})
    commit(root, "the base has another text of the plan")
    git(root, "push", "-q", "origin", "main")
    git(root, "switch", "-q", "helper")


FAULT = plan("Complete", first=LINES["unknown ID"])


@pytest.mark.parametrize(
    ("held", "moved", "verdict"),
    [({}, FAULT, "blocks"), ({TAKEN: FAULT}, DONE, "passes")],
    ids=["the parent is merged", "the base repaired an old plan"],
)
def test_a_complete_plan_is_compared_with_the_tip_of_the_base(
    tmp_path: Path, held: dict[str, str], moved: str, verdict: str
) -> None:
    """In both states the merge base would give the other answer."""
    root = project(tmp_path / "project", RULES | held)
    git(root, "switch", "-qc", "parent")
    write(root, NOTES | {TAKEN: FAULT})
    commit(root, "the parent work")
    git(root, "switch", "-qc", "helper")
    base_moves(root, TAKEN, moved)
    payload = started(root)
    write(root, SMALL)
    shown = stop(root, payload)
    assert shown.verdict == verdict
    assert (f"{TAKEN}:4 names unknown {MISSING}" in shown.words) == (
        verdict == "blocks"
    )
