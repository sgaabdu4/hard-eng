"""The proof rebuild inside `check` runs setup's plan under the gate's own command limit, so a slow formatter cannot leave an update unproven; the installer's own plan keeps its 60 s limit and 45 s formatter budget (#1414)."""

import subprocess
import time
from pathlib import Path
from unittest.mock import Mock

import pytest
import update
import update_gates
from gate_times import gate_budget


def stopped_plan(monkeypatch: pytest.MonkeyPatch) -> Mock:
    run = Mock(side_effect=subprocess.TimeoutExpired(["setup"], 1))
    monkeypatch.setattr(update.subprocess, "run", run)
    return run


def test_the_installers_plan_keeps_its_sixty_second_limit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    run = stopped_plan(monkeypatch)
    with pytest.raises(ValueError, match="ran past 60 seconds"):
        update.update_plan(tmp_path, tmp_path, tmp_path)
    assert run.call_args.kwargs["timeout"] == 60
    assert "HARD_ENG_PLAN_SECONDS" not in run.call_args.kwargs["env"]


def test_a_caller_sets_the_plan_limit_and_setup_reads_it(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    run = stopped_plan(monkeypatch)
    with pytest.raises(ValueError, match="ran past 1500 seconds"):
        update.update_plan(tmp_path, tmp_path, tmp_path, timeout=1500)
    assert run.call_args.kwargs["timeout"] == 1500
    assert run.call_args.kwargs["env"]["HARD_ENG_PLAN_SECONDS"] == "1500"


def test_the_proof_rebuild_plans_under_the_gate_limit(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    plan = Mock(return_value=({}, {}, ("", ""), []))
    monkeypatch.setattr(update, "update_plan", plan)
    update_gates.base_plan(repository, "HEAD", (repository, repository))
    assert plan.call_args.kwargs["timeout"] == gate_budget(repository)


def test_a_slow_formatter_in_the_proof_rebuild_is_not_stopped_at_45_seconds(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import setup

    monkeypatch.setattr(setup, "STARTED", time.monotonic() - 50)
    monkeypatch.setenv("HARD_ENG_PLAN_SECONDS", "1500")
    with update_gates.formatter_budget(setup.formatter_deadline()):
        pass


def test_a_slow_formatter_in_the_installers_plan_still_stops_at_45_seconds(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import setup

    monkeypatch.setattr(setup, "STARTED", time.monotonic() - 50)
    monkeypatch.delenv("HARD_ENG_PLAN_SECONDS", raising=False)
    with (
        pytest.raises(ValueError, match="ran past the setup plan time budget"),
        update_gates.formatter_budget(setup.formatter_deadline()),
    ):
        pass
