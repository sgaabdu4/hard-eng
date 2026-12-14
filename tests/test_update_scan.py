"""#1322: the update scan has no fixed total; each gate keeps its own limit, and a recording reuses an unchanged pass from the gate store."""

import json
import os
import subprocess
import threading
from collections.abc import Callable
from pathlib import Path
from types import ModuleType
from typing import IO

import debt
import gate_times
import process_group
import pytest
import update_pr
from conftest import commit, git
from debt import Record
from gate_config import DEBT_FILE, Gate, Group
from test_debt_schedule import made_up_release
from test_debt_time_limit import check, one_second
from test_debt_update import (
    BRANCH,
    RECORDED,
    RECORDS,
    gate_update,
    marked_tip,
    update_branch,
)
from test_gate_cache import SECURITY, Semgrep, hook_change


def test_a_scan_longer_than_any_fixed_total_records_and_reaches_the_push(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    made_up_release(monkeypatch)
    tip = update_branch(repository, RECORDS)
    real: Callable[..., subprocess.CompletedProcess[str]] = subprocess.run

    def an_hour_long(
        command: list[str], **options: object
    ) -> subprocess.CompletedProcess[str]:
        limit = options.get("timeout")
        if "adopt" in command and isinstance(limit, float | int):
            raise subprocess.TimeoutExpired(command, limit)
        return real(command, **options)

    def lease(_root: Path, _base: str) -> tuple[str, bool]:
        return "lease", True

    monkeypatch.setattr(subprocess, "run", an_hour_long)
    monkeypatch.setattr(update_pr, "tip_refusal", marked_tip)
    monkeypatch.setattr(update_pr, "replaceable_remote", lease)
    assert update_pr.push_lease(repository, "main", True) == ("lease", True)
    assert git(repository, "rev-parse", BRANCH) != tip
    assert json.loads(git(repository, "show", f"{BRANCH}:{DEBT_FILE}")) == RECORDED


def stand_in(runner: ModuleType, monkeypatch: pytest.MonkeyPatch) -> Semgrep:
    for name in list(os.environ):
        if name.startswith("SEMGREP_"):
            monkeypatch.delenv(name)
    unsaved = runner.ROOT.parent / f"{runner.ROOT.name}-no-semgrep-login.yml"
    monkeypatch.setenv("SEMGREP_SETTINGS_FILE", str(unsaved))
    return Semgrep(runner, monkeypatch)


def recorded(runner: ModuleType, semgrep: Semgrep) -> bool:
    runner.RECORDING.set()
    try:
        return semgrep.run(runner)
    finally:
        runner.RECORDING.clear()


def test_a_recording_reuses_an_unchanged_security_pass(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    semgrep = stand_in(runner, monkeypatch)
    assert not recorded(runner, semgrep)
    assert not recorded(runner, semgrep)
    assert len(semgrep.scans) == 1


def test_a_rerun_in_a_new_worktree_reuses_the_security_pass_and_rescans_a_change(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = runner.ROOT
    semgrep = stand_in(runner, monkeypatch)
    git(root, "config", "user.name", "Fixture")
    git(root, "config", "user.email", "fixture@example.invalid")
    commit(root, "sources")
    assert not recorded(runner, semgrep)
    for name in ("candidate", "changed"):
        other = root.parent / f"{root.name}-{name}"
        git(root, "worktree", "add", "-q", "--detach", str(other))
        monkeypatch.setattr(runner, "ROOT", other)
        if name == "changed":
            (other / "a.py").write_text("A = 2\n")
        assert not recorded(runner, semgrep)
    assert len(semgrep.scans) == 2
    assert not any(part.startswith("--exclude=/a.py") for part in semgrep.scans[-1])


@pytest.mark.parametrize("change", ["release", "registry pack", "rules file", "tool"])
def test_a_recording_after_a_new_release_rules_or_tool_runs_the_gate_again(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, tmp_path: Path, change: str
) -> None:
    release = hook_change(monkeypatch, tmp_path)
    semgrep = stand_in(runner, monkeypatch)
    assert not recorded(runner, semgrep)
    if change == "release":
        release()
    elif change == "registry pack":
        semgrep.packs["p/secrets"] = b"rules: [{id: two}]\n"
    elif change == "rules file":
        (runner.ROOT / "rules.yml").write_text("rules: [one]\n")
    else:
        semgrep.tool = "tool two"
    assert not recorded(runner, semgrep)
    assert len(semgrep.scans) == 2
    kept = ["--exclude=/b.py", "--exclude=/c.py"] if change == "release" else []
    assert semgrep.excluded() == kept


@pytest.mark.parametrize("form", ["conflict marks", "waiting mark"])
def test_a_recording_over_a_conflicted_or_waiting_debt_file_still_scans(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, form: str
) -> None:
    semgrep = stand_in(runner, monkeypatch)
    record = Record({}, {}, [], "main").text()
    if form == "conflict marks":
        record = f"<<<<<<< ours\n{record}=======\n{{}}\n>>>>>>> theirs\n"
    (runner.ROOT / DEBT_FILE).write_text(record)
    assert not recorded(runner, semgrep)
    assert not recorded(runner, semgrep)
    assert len(semgrep.scans) == (2 if form == "conflict marks" else 1)


def one_gate(root: Path, *checks: Gate) -> None:
    gates: dict[str, list[Gate]] = {
        "packages": [],
        "shared": list(checks) or [check("lint", "pass")],
    }
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))


def test_an_update_recording_stops_waiting_for_a_held_lock_and_names_it(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    one_gate(runner.ROOT)
    monkeypatch.setattr(gate_times, "gate_budget", one_second)
    stopped: list[BaseException] = []

    def scan() -> None:
        try:
            runner.adopt(update=True)
        except TimeoutError as error:
            stopped.append(error)

    with process_group.check_lock_file(runner.ROOT):
        worker = threading.Thread(target=scan, daemon=True)
        worker.start()
        worker.join(20)
        waiting = worker.is_alive()
    assert not waiting
    assert "hard-eng-check.lock" in str(stopped[0])


@pytest.mark.parametrize("judged", [False, True], ids=["plain", "judged"])
def test_a_plain_or_judged_adopt_keeps_its_lock_waits_unbounded(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch, judged: bool
) -> None:
    base = gate_update(runner, runner.ROOT, monkeypatch, "print('clean')", None)
    made_up_release(monkeypatch)
    monkeypatch.setattr(gate_times, "gate_budget", one_second)
    worker = threading.Thread(
        target=runner.adopt, kwargs={"judged": base if judged else None}, daemon=True
    )
    with process_group.check_lock_file(runner.ROOT):
        worker.start()
        worker.join(3)
        waiting = worker.is_alive()
    worker.join(60)
    assert waiting
    assert not worker.is_alive()


def test_a_rerun_after_a_stopped_record_skips_the_finished_security_gate(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    semgrep = stand_in(runner, monkeypatch)
    gate_update(runner, runner.ROOT, monkeypatch, "print('clean')", None)
    one_gate(runner.ROOT, SECURITY, check("lint", "pass"))
    git(runner.ROOT, "commit", "-qam", "Update Hard Eng", "--amend")
    made_up_release(monkeypatch, frozenset({"hard-eng.gates.json"}))

    def stops(
        group: Group,
        gate: Gate,
        command: list[str],
        directory: Path,
        timeout: float,
        stdout: object,
        log: IO[str],
    ) -> object:
        if gate["name"] == "security":
            return semgrep.scan(group, gate, command, directory, timeout, stdout, log)
        raise subprocess.TimeoutExpired(command, timeout)

    monkeypatch.setattr(runner, "run_projects", stops)
    monkeypatch.setattr(gate_times, "STOPPED_AT_LIMIT", set())
    for _ in range(2):
        debt.OUTPUTS.clear()
        assert runner.adopt(update=True) == 1
        assert "fix them first: ./lint" in capsys.readouterr().out
    assert len(semgrep.scans) == 1
