"""A failed check ends with one block that lists every failure of the run (#1634)."""

import inspect
import sys
from collections.abc import Sequence
from pathlib import Path

import plans
import process_group
import pytest
import regression_red
from conftest import git
from test_regression_red import _python_group

BLOCK = "Hard Eng: every failure of this run"
LINT = "./lint"
PASSES = "passes on the code before the fix at `abc123456789`; it does not reproduce the bug."
PROOFS = [f"`tests/test_a.py::test_x` {PASSES}", f"`tests/test_b.py::test_y` {PASSES}"]
BLOCKED = "the next stage is blocked."


def _nothing(*_args: object, **_kwargs: object) -> None:
    return None


def _finish(
    repo: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    gates: Sequence[str],
    proofs: Sequence[str] = (),
    scope: tuple[bool, bool, str | None, str | None] = (False, False, None, None),
    push: str | None = None,
) -> list[str]:
    def red(*_args: object, **_kwargs: object) -> list[str]:
        return list(proofs)

    def no_edits(*_args: object, **_kwargs: object) -> bool:
        return False

    monkeypatch.setattr(regression_red, "regression_red_problems", red)
    monkeypatch.setattr(process_group, "save_installed", _nothing)
    monkeypatch.setattr(process_group, "record_pass", _nothing)
    monkeypatch.setattr(process_group, "ci_duties", no_edits)
    monkeypatch.setattr(process_group, "ci_repro_note", _nothing)
    monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check"])
    if push is None:
        monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    else:
        monkeypatch.setenv("HARD_ENG_PUSH_REF", push)
    base = git(repo, "rev-parse", "HEAD")
    capsys.readouterr()
    with (repo / ".git/recap-lock").open("w+") as lock:
        failed = process_group.finish_check(
            lock,
            repo,
            base,
            (None, frozenset(), 0.0, True),
            (bool(gates), "Complete", list(gates), [], []),
            (*scope, [_python_group()]),
        )
    assert failed is bool(gates or proofs)
    return capsys.readouterr().out.splitlines()


def test_a_failed_gate_and_two_failed_proofs_end_with_three_lines_and_the_count(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    out = _finish(repository, capsys, monkeypatch, [LINT], PROOFS)
    assert out[-5:] == [
        f"{BLOCK} (3):",
        f"  gate failed: {LINT}",
        f"  regression proof failed: {PROOFS[0]}",
        f"  regression proof failed: {PROOFS[1]}",
        (
            f"Hard Eng: verification failed in {LINT}; 2 failures that are not gates "
            f"are listed above; {BLOCKED}"
        ),
    ]


def test_a_plan_fault_and_a_skipped_plan_test_are_both_listed(
    capsys: pytest.CaptureFixture[str],
) -> None:
    assert "others" in inspect.signature(plans.report_stage).parameters
    fault = "features/tax/PLAN.md: the Status line is missing\nsecond line"
    plans.report_stage(True, None, [], others=([fault], [], [], ["test_skip"], False))
    assert capsys.readouterr().out.splitlines() == [
        f"{BLOCK} (2):",
        "  plan fault: features/tax/PLAN.md: the Status line is missing",
        "  plan test skipped: test_skip",
        (
            f"Hard Eng: verification failed; 2 failures that are not gates are listed "
            f"above; {BLOCKED}"
        ),
    ]


def test_one_failed_gate_keeps_the_final_line(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    out = _finish(repository, capsys, monkeypatch, [LINT])
    assert out[-3:] == [
        f"{BLOCK} (1):",
        f"  gate failed: {LINT}",
        f"Hard Eng: verification failed in {LINT}; {BLOCKED}",
    ]


def test_each_kind_of_failure_has_its_line(
    capsys: pytest.CaptureFixture[str],
) -> None:
    late = ["plan: a deferred fault"]
    rules = ["HE-COMMENT-LINES: a comment in a.py"]
    red = ["features/tax/PLAN.md: regression first, a late test"]
    plans.report_stage(
        True, None, [LINT, "./types"], others=(late, rules, red, ["test_a"], True)
    )
    assert capsys.readouterr().out.splitlines() == [
        f"{BLOCK} (7):",
        "  gate failed: ./lint",
        "  gate failed: ./types",
        "  plan fault: plan: a deferred fault",
        "  rule refusal: HE-COMMENT-LINES: a comment in a.py",
        "  regression proof failed: features/tax/PLAN.md: regression first, a late test",
        "  plan test skipped: test_a",
        "  a gate changed pushed files",
        (
            "Hard Eng: verification failed in ./lint, ./types; 5 failures that are not "
            f"gates are listed above; {BLOCKED}"
        ),
    ]
    plans.report_stage(True, None, [], others=([], [], [], [], False))
    assert capsys.readouterr().out.splitlines() == [
        f"{BLOCK} (1):",
        "  the update judgement of this Hard Eng update failed; its findings are above",
        (
            f"Hard Eng: verification failed; 1 failure that is not a gate is listed "
            f"above; {BLOCKED}"
        ),
    ]


@pytest.mark.parametrize(
    ("quick", "static", "shard", "gate"),
    [
        (False, False, None, None),
        (True, False, None, None),
        (True, True, None, None),
        (False, False, None, "lint"),
        (False, False, "1", None),
        (False, False, "rest", None),
    ],
    ids=["full", "quick", "static", "gate", "shard", "rest"],
)
def test_every_kind_of_failed_run_prints_the_block(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    quick: bool,
    static: bool,
    shard: str | None,
    gate: str | None,
) -> None:
    scope = (quick, static, shard, gate)
    out = _finish(repository, capsys, monkeypatch, [LINT], scope=scope)
    assert out[-3:-1] == [f"{BLOCK} (1):", f"  gate failed: {LINT}"]


def test_a_failed_push_run_prints_the_block(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    out = _finish(repository, capsys, monkeypatch, [LINT], push="refs/heads/fix/tax")
    assert out[-3:-1] == [f"{BLOCK} (1):", f"  gate failed: {LINT}"]


def test_a_passing_run_prints_no_block(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    out = _finish(repository, capsys, monkeypatch, [])
    assert not [line for line in out if line.startswith(BLOCK)]
