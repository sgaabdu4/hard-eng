"""A gate limit follows the slowest recent passing times and widens after a stop at the limit."""

import json
import subprocess
import threading
import time
from pathlib import Path
from types import ModuleType

import debt
import gate_times
import pytest
from conftest import configure, gate, hang_one_check, pass_one_check


def init_repository(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    monkeypatch.setattr(gate_times, "GATE_FLOOR_SECONDS", 1)


def test_one_fast_pass_does_not_shrink_the_limit_below_a_slower_recent_pass(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    init_repository(tmp_path, monkeypatch)
    for seconds in (900, 180):
        gate_times.record_gate_time(tmp_path, "./suite", seconds)
    assert gate_times.gate_limit(tmp_path, "./suite", 5000) == 2700
    assert gate_times.gate_limit(tmp_path, "./suite", 1000) == 1000


def test_only_the_last_five_passing_times_set_the_limit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    init_repository(tmp_path, monkeypatch)
    for seconds in (900, 10, 10, 10, 10, 10):
        gate_times.record_gate_time(tmp_path, "./suite", seconds)
    assert gate_times.gate_limit(tmp_path, "./suite", 5000) == 30


def test_a_gate_that_timed_out_gets_the_full_budget_until_it_passes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    init_repository(tmp_path, monkeypatch)
    gate_times.record_gate_time(tmp_path, "./suite", 2)
    assert gate_times.gate_limit(tmp_path, "./suite", 100) == 6
    gate_times.record_gate_timeout(tmp_path, "./suite")
    assert gate_times.gate_limit(tmp_path, "./suite", 100) == 100
    assert gate_times.gate_limit(tmp_path, "./other", 100) == 100
    gate_times.record_gate_time(tmp_path, "./suite", 2)
    assert gate_times.gate_limit(tmp_path, "./suite", 100) == 6


def test_a_file_with_one_number_for_each_gate_still_loads(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    init_repository(tmp_path, monkeypatch)
    path = gate_times.gate_times(tmp_path)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps({"./suite": 20.5}))
    assert gate_times.gate_limit(tmp_path, "./suite", 1000) == 61.5
    gate_times.record_gate_time(tmp_path, "./suite", 40)
    assert gate_times.gate_limit(tmp_path, "./suite", 1000) == 120


def test_a_gate_with_no_record_gets_the_budget(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    init_repository(tmp_path, monkeypatch)
    gate_times.record_gate_time(tmp_path, "./suite", 2)
    assert gate_times.gate_limit(tmp_path, "./other", 100) == 100


def test_a_gate_stopped_at_its_limit_gets_the_full_budget_next_time(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    pass_one_check(runner, tmp_path, monkeypatch)
    hang_one_check(tmp_path)
    assert runner.check(timeout=120) == 1
    assert gate_times.gate_limit(tmp_path, "./suite", 120) == 120


def pass_it(*_: object) -> bool:
    return False


def test_a_stop_at_the_limit_fails_the_check_when_the_debt_judge_calls_the_gate_a_pass(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    pass_one_check(runner, tmp_path, monkeypatch)

    monkeypatch.setattr(debt, "judge", pass_it)
    hang_one_check(tmp_path)
    assert runner.check(timeout=120) == 1
    assert gate_times.gate_limit(tmp_path, "./suite", 120) == 120


def test_a_slow_start_is_not_a_stop_at_the_limit(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(gate_times, "GATE_FLOOR_SECONDS", 1)
    gate_times.record_gate_time(tmp_path, "./suite", 0.1)
    prepared = runner.prepared_command

    def slow_start(*arguments: object) -> list[str]:
        time.sleep(1.5)
        return prepared(*arguments)

    monkeypatch.setattr(runner, "prepared_command", slow_start)
    monkeypatch.setattr(debt, "judge", pass_it)
    configure(tmp_path, [gate("suite", "raise SystemExit(1)")])
    assert runner.check(timeout=120) == 0
    assert gate_times.gate_limit(tmp_path, "./suite", 120) < 120


def start_a_timeout_record_while_locked(tmp_path: Path) -> threading.Thread:
    return threading.Thread(
        target=gate_times.record_gate_timeout, args=(tmp_path, "./suite")
    )


def test_a_check_in_another_process_cannot_lose_a_record(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    init_repository(tmp_path, monkeypatch)
    gate_times.record_gate_time(tmp_path, "./suite", 2)
    with gate_times.lock_gate_times(tmp_path):
        writer = start_a_timeout_record_while_locked(tmp_path)
        writer.start()
        writer.join(timeout=0.5)
        assert writer.is_alive()
    writer.join(timeout=60)
    assert gate_times.gate_limit(tmp_path, "./suite", 100) == 100


def test_a_record_waits_a_limited_time_for_the_lock_and_then_is_skipped(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    init_repository(tmp_path, monkeypatch)
    monkeypatch.setattr(gate_times, "LOCK_WAIT_SECONDS", 0.3)
    gate_times.record_gate_time(tmp_path, "./suite", 2)
    with gate_times.lock_gate_times(tmp_path):
        writer = start_a_timeout_record_while_locked(tmp_path)
        writer.start()
        writer.join(timeout=10)
        assert not writer.is_alive()
    assert gate_times.gate_limit(tmp_path, "./suite", 100) == 6


def test_gate_times_live_in_the_cached_store_and_survive_eviction(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import os

    import gate_cache

    repo = tmp_path / "repo"
    repo.mkdir()
    init_repository(repo, monkeypatch)
    gate_times.record_gate_time(repo, "./suite", 2, peak=4096)
    expected = repo / ".git/hard-eng/gate-cache/hard-eng-gate-times.json"
    assert gate_times.gate_times(repo) == expected
    assert expected.is_file()
    assert not (repo / ".git/hard-eng-gate-times.json").exists()
    stale = expected.parent / "stale.json"
    stale.write_text("{}")
    now = 2_000_000_000.0
    monkeypatch.setattr(gate_cache.time, "time", lambda: now)
    old_time = now - gate_cache.MAX_AGE_SECONDS - 60
    for path in (expected, expected.with_suffix(".lock"), stale):
        os.utime(path, (old_time, old_time))
    gate_cache.write_entry(expected.parent / "fresh.json", {"key": "fresh"})
    assert expected.is_file()
    assert expected.with_suffix(".lock").is_file()
    assert not stale.exists()
    kept = tmp_path / "kept"
    monkeypatch.setenv("HARD_ENG_GATE_STORE", str(kept))
    subprocess.run(
        ["git", "remote", "add", "origin", "https://github.com/acme/widget.git"],
        cwd=repo,
        check=True,
    )
    gate_times.record_gate_time(repo, "./suite", 3, peak=8192)
    stored = gate_times.gate_times(repo)
    assert stored == gate_cache.store(repo) / "hard-eng-gate-times.json"
    assert stored.is_file()
    assert stored.parent.parent.parent == kept
