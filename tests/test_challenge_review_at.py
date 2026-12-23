"""Each reader gives one answer for a commit whose own record is no completed review of the whole branch: a review that carries there counts, and findings are never written over (#1788)."""

import itertools
from pathlib import Path

import challenge
import challenge_host
import pytest
from conftest import fake_cli, git
from test_challenge import big, record_of
from test_challenge_host import ASKER, session
from test_challenge_one_answer import (
    LOCAL,
    PLAIN,
    answers,
    moved_to,
    records,
    restored,
    saved,
)
from test_quick_dart_analysis import write_parts

FINDINGS = "extra.py:1 must fix: wrong value\nVERDICT: findings"
OUTCOMES = {
    "not done": ("not done: codex exited 1: usage limit", ""),
    "findings": ("findings", FINDINGS),
    "clean": ("clean", "VERDICT: clean"),
}
READERS = ("plain", "push", "ship")
EARLIER = ((), ("plain", "push"))
YES, NO = (True, True, True), (False, False, False)


def own_record(branch: Path, outcome: str, *, whole: bool) -> None:
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    covers = point if whole else git(branch, "rev-parse", "HEAD~1")
    challenge.save(branch, (head, covers), "codex", OUTCOMES[outcome], closing=[])


def arrive(branch: Path, source: str, plan: str) -> None:
    """Reach a commit to which the clean review of an earlier commit carries, or does not."""
    if source == "equal tree":
        moved_to(branch, "code", plan)
        saved(branch, once=False)
        git(branch, "commit", "-q", "--amend", "-m", "new words")
        return
    saved(branch, once=False)
    moved_to(branch, source, plan)


@pytest.mark.parametrize(
    ("source", "outcome", "whole", "expected"),
    [
        ("plan", "not done", False, YES),
        ("plan", "not done", True, YES),
        ("plan", "findings", False, NO),
        ("plan", "findings", True, NO),
        ("plan", "clean", False, NO),
        ("plan", "clean", True, YES),
        ("equal tree", "not done", False, YES),
        ("equal tree", "not done", True, YES),
        ("equal tree", "findings", False, NO),
        ("equal tree", "findings", True, NO),
        ("equal tree", "clean", False, YES),
        ("equal tree", "clean", True, YES),
        ("code", "not done", False, NO),
        ("code", "not done", True, (False, True, True)),
        ("code", "findings", False, NO),
        ("code", "findings", True, NO),
        ("code", "clean", False, NO),
        ("code", "clean", True, YES),
    ],
)
def test_each_reader_gives_the_answer_of_the_record_table(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    completed_plan: str,
    source: str,
    outcome: str,
    whole: bool,
    expected: tuple[bool, bool, bool],
) -> None:
    session(monkeypatch, ASKER)
    write_parts(branch, {"features/x/PLAN.md": completed_plan})
    big(branch)
    arrive(branch, source, completed_plan)
    own_record(branch, outcome, whole=whole)
    start = records(branch)
    for earlier, (reader, answer) in itertools.product(
        EARLIER, zip(READERS, expected, strict=True)
    ):
        restored(branch, start)
        for name in earlier:
            answers(branch, name)
        assert (earlier, reader, answers(branch, reader)) == (earlier, reader, answer)
        if outcome != "not done" and (outcome, whole) != ("clean", False):
            after = records(branch)
            assert {path: after.get(path) for path in start} == start


@pytest.mark.parametrize("whole", [False, True])
def test_a_refused_run_does_not_hide_a_review_that_carries_over_a_plan_commit(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    completed_plan: str,
    whole: bool,
) -> None:
    session(monkeypatch, ASKER)
    write_parts(branch, {"features/x/PLAN.md": completed_plan})
    big(branch)
    saved(branch, once=False)
    reviewed = git(branch, "rev-parse", "HEAD")
    moved_to(branch, "plan", completed_plan)
    head = git(branch, "rev-parse", "HEAD")
    for name in ("claude", "codex", "agy"):
        fake_cli(tmp_path / "bin", name, "", 1, "usage limit")
    base = git(branch, "merge-base", "HEAD", "main") if whole else reviewed
    assert challenge.challenge(branch, base, None) == 1
    assert record_of(branch)["outcome"].startswith("not done: ")
    note = challenge.shipping_note(branch, head)
    assert note == (
        f"Independent review by codex, carried from {reviewed[:12]} "
        "across plan/docs-only commits: clean"
    )
    assert challenge_host.host_review(branch, None, None, LOCAL) == 0
    assert record_of(branch)["carried_from"] == reviewed
