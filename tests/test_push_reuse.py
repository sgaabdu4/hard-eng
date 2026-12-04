"""A push to an existing branch reuses a full pass from an earlier branch point, and still runs every rule that reads the push base."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from conftest import git
from shipping import ShippingPolicy
from test_push_check import (
    Pushed,
    earlier_base_checks,
    git_starts,
    prepared,
    recorded_runs,
)


@pytest.fixture
def pushed(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> Pushed:
    return prepared(runner, tmp_path, shipping_policy, monkeypatch)


def test_a_push_to_an_existing_branch_reuses_a_pass_from_its_earlier_branch_point(
    pushed: Pushed,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    first = pushed.task()
    git(pushed.root, "push", "-q", "origin", "feature/pass")
    second = pushed.task("second")
    assert pushed.check() == 0
    assert pushed.runs() == 1
    capsys.readouterr()
    starts = git_starts(lambda: pushed.push(monkeypatch, second, first))
    assert pushed.runs() == 1
    assert "the full check passed on this exact commit from an earlier base" in (
        capsys.readouterr().out
    )
    assert earlier_base_checks(starts) == 1


@pytest.mark.parametrize("mutation_seconds", [0.0, 30.0])
def test_a_reused_push_still_checks_debt_against_the_push_base(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
    mutation_seconds: float,
) -> None:
    def debt(count: int) -> str:
        return json.dumps({"version": 1, "gates": {"./lint": {"a": count}}})

    pushed = prepared(
        runner,
        tmp_path,
        shipping_policy,
        monkeypatch,
        {"hard-eng.debt.json": debt(2)},
        mutation_seconds,
    )
    (pushed.root / "hard-eng.debt.json").write_text(debt(1))
    first = pushed.task()
    git(pushed.root, "push", "-q", "origin", "feature/pass")
    (pushed.root / "hard-eng.debt.json").write_text(debt(2))
    second = pushed.task("second")
    assert pushed.check() == 0
    capfd.readouterr()
    assert pushed.push(monkeypatch, second, first) != 0
    assert "HE-DEBT-SHRINK-ONLY: hard-eng.debt.json grew for ./lint" in (
        capfd.readouterr().err
    )


@pytest.mark.parametrize("mutation_seconds", [0.0, 30.0])
def test_a_reused_push_still_runs_the_comment_rules_against_the_push_base(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    mutation_seconds: float,
) -> None:
    pushed = prepared(
        runner, tmp_path, shipping_policy, monkeypatch, None, mutation_seconds
    )
    first = pushed.task()
    git(pushed.root, "push", "-q", "origin", "feature/pass")
    second = pushed.task("second")
    assert pushed.check() == 0
    calls = recorded_runs(monkeypatch)
    runs = pushed.runs()
    assert pushed.push(monkeypatch, second, first) == 0
    assert pushed.runs() == runs
    assert calls[0] == ["check", "--base", first, "--quick"]


def test_a_pass_whose_base_is_not_an_ancestor_of_the_push_base_runs_the_full_check(
    pushed: Pushed, monkeypatch: pytest.MonkeyPatch
) -> None:
    first = pushed.task()
    git(pushed.root, "push", "-q", "origin", "feature/pass")
    second = pushed.task("second")
    side = git(
        pushed.root,
        "commit-tree",
        f"{pushed.base}^{{tree}}",
        "-p",
        pushed.base,
        "-m",
        "side",
    )
    assert pushed.check(base=side) == 0
    assert pushed.runs() == 1
    starts = git_starts(lambda: pushed.push(monkeypatch, second, first))
    assert pushed.runs() == 2
    assert earlier_base_checks(starts) == 1
