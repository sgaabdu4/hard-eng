"""A policy that leaves the push check key out follows the CI requirements of the base commit."""

from pathlib import Path
from types import ModuleType
from typing import cast

import pytest
from shipping import ShippingPolicy
from test_push_check import (
    CI_WORKFLOW,
    FILES_SCAN,
    HISTORY_SCAN,
    WORKFLOW_GATES,
    Pushed,
    recorded_runs,
)


def without_key(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
    files: dict[str, str] | None,
) -> Pushed:
    """A project whose policy leaves the key out, with the history gate and, when `files` has it, the check workflow."""
    shipping_policy["pre_push_mutation_seconds"] = 0.0
    del cast(dict[str, object], shipping_policy)["pre_push_checks"]
    monkeypatch.delenv("CI", raising=False)
    gates = [FILES_SCAN, HISTORY_SCAN, *WORKFLOW_GATES]
    return Pushed(runner, tmp_path, shipping_policy, gates, files)


def test_a_policy_without_the_key_leaves_the_check_to_ci_when_the_base_has_the_workflow(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    pushed = without_key(runner, tmp_path, shipping_policy, monkeypatch, CI_WORKFLOW)
    revision = pushed.task()
    calls = recorded_runs(monkeypatch)
    assert pushed.push(monkeypatch, revision, pushed.base) == 0
    assert calls == [["check", "--commit-secrets", "--base", pushed.base]]


def test_a_policy_without_the_key_runs_the_full_check_when_the_base_has_no_workflow(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    pushed = without_key(runner, tmp_path, shipping_policy, monkeypatch, None)
    revision = pushed.task()
    calls = recorded_runs(monkeypatch)
    assert pushed.push(monkeypatch, revision, pushed.base) == 0
    assert calls == [
        ["check", "--base", pushed.base, "--without-dependents", "--related-tests"]
    ]


def test_a_branch_that_adds_the_workflow_does_not_leave_its_own_push_to_ci(
    runner: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    pushed = without_key(runner, tmp_path, shipping_policy, monkeypatch, None)
    for name, text in CI_WORKFLOW.items():
        (pushed.root / name).parent.mkdir(parents=True, exist_ok=True)
        (pushed.root / name).write_text(text)
    revision = pushed.task("add the workflow")
    calls = recorded_runs(monkeypatch)
    assert pushed.push(monkeypatch, revision, pushed.base) == 0
    assert calls == [
        ["check", "--base", pushed.base, "--without-dependents", "--related-tests"]
    ]
