"""The proof rebuild inside `check` runs setup's plan under the gate's own command limit, so a slow formatter cannot leave an update unproven; the installer's own plan keeps its 60 s limit and 45 s formatter budget (#1414), which only a busy machine lengthens (#1429)."""

import os
import subprocess
import sys
import time
from pathlib import Path
from unittest.mock import Mock

import plan_limits
import pytest
import update
import update_gates
from conftest import SOURCE
from gate_times import gate_budget


def stopped_plan(monkeypatch: pytest.MonkeyPatch) -> Mock:
    run = Mock(side_effect=subprocess.TimeoutExpired(["setup"], 1))
    monkeypatch.setattr(update.subprocess, "run", run)
    return run


def machine_load(monkeypatch: pytest.MonkeyPatch, figure: float | None) -> None:
    def busy() -> tuple[float, float, float]:
        if figure is None:
            raise OSError("no load figure")
        return figure, figure, figure

    monkeypatch.setattr(os, "getloadavg", busy)
    monkeypatch.setattr(os, "cpu_count", lambda: 16)


def plan_environment(monkeypatch: pytest.MonkeyPatch, run: Mock) -> None:
    for name in ("HARD_ENG_PLAN_SECONDS", "HARD_ENG_PLAN_FACTOR"):
        monkeypatch.delenv(name, raising=False)
    for name, value in run.call_args.kwargs["env"].items():
        if name.startswith("HARD_ENG_PLAN_"):
            monkeypatch.setenv(name, value)


@pytest.mark.parametrize("figure", [8.0, 16.0, None], ids=["low", "cores", "none"])
def test_the_installers_plan_keeps_its_sixty_second_limit(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    figure: float | None,
) -> None:
    machine_load(monkeypatch, figure)
    run = stopped_plan(monkeypatch)
    with pytest.raises(ValueError, match="ran past 60 seconds"):
        update.update_plan(tmp_path, tmp_path, tmp_path)
    assert run.call_args.kwargs["timeout"] == 60
    assert not [
        name
        for name in run.call_args.kwargs["env"]
        if name.startswith("HARD_ENG_PLAN_")
    ]
    assert "load" not in capsys.readouterr().err


def test_a_windows_machine_with_no_load_call_keeps_the_limits(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delattr(os, "getloadavg")
    run = stopped_plan(monkeypatch)
    with pytest.raises(ValueError, match="ran past 60 seconds"):
        update.update_plan(tmp_path, tmp_path, tmp_path)
    assert run.call_args.kwargs["timeout"] == 60


@pytest.mark.parametrize(
    ("figure", "plan", "formatter"), [(80.0, 300, 225), (1000.0, 600, 450)]
)
def test_a_busy_machine_lengthens_the_installers_limits(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    figure: float,
    plan: int,
    formatter: int,
) -> None:
    machine_load(monkeypatch, figure)
    run = stopped_plan(monkeypatch)
    with pytest.raises(ValueError, match=f"ran past {plan} seconds"):
        update.update_plan(tmp_path, tmp_path, tmp_path)
    assert run.call_args.kwargs["timeout"] == plan
    [line] = [line for line in capsys.readouterr().err.splitlines() if "load" in line]
    assert all(f"{number:g}" in line for number in (figure, 16, plan, formatter))
    plan_environment(monkeypatch, run)
    slowed = time.monotonic() - 4 * 45
    with plan_limits.formatter_budget(plan_limits.formatter_deadline(slowed)):
        pass


def test_a_formatter_past_the_lengthened_limit_still_stops(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    machine_load(monkeypatch, 80.0)
    run = stopped_plan(monkeypatch)
    with pytest.raises(ValueError, match="ran past 300 seconds"):
        update.update_plan(tmp_path, tmp_path, tmp_path)
    plan_environment(monkeypatch, run)
    hung = time.monotonic() - 230
    with (
        pytest.raises(
            ValueError, match=r"ran past the setup plan time budget \(225 s\)"
        ),
        plan_limits.formatter_budget(plan_limits.formatter_deadline(hung)),
    ):
        pass


def test_the_refusal_line_starts_with_the_failing_step(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    failed = subprocess.run(
        [sys.executable, str(SOURCE / "setup.py"), str(tmp_path), "--plan"],
        capture_output=True,
        text=True,
        check=False,
        env={**os.environ, "GIT_CEILING_DIRECTORIES": str(tmp_path.parent)},
    )
    notices = "Sentry setup pending: add the DSN\nPrepare native tools: biome\n"
    machine_load(monkeypatch, 8.0)
    monkeypatch.setattr(
        update.subprocess,
        "run",
        Mock(
            return_value=subprocess.CompletedProcess([], 1, "", notices + failed.stderr)
        ),
    )
    with pytest.raises(ValueError) as refused:
        update.update_plan(tmp_path, tmp_path, tmp_path)
    line = str(refused.value)
    assert line.startswith("setup refused the update: Command ")
    assert line.endswith(" returned non-zero exit status 128.")
    assert not any(part in line for part in ("Sentry", "Prepare", "fatal:", " | "))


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
    monkeypatch.setenv("HARD_ENG_PLAN_SECONDS", "1500")
    started = time.monotonic() - 50
    with plan_limits.formatter_budget(plan_limits.formatter_deadline(started)):
        pass


def test_a_slow_formatter_in_the_installers_plan_still_stops_at_45_seconds(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.delenv("HARD_ENG_PLAN_SECONDS", raising=False)
    started = time.monotonic() - 50
    with (
        pytest.raises(ValueError, match="ran past the setup plan time budget"),
        plan_limits.formatter_budget(plan_limits.formatter_deadline(started)),
    ):
        pass
