"""Memory booking from measured peaks, the /proc sampler, the record file and the start order."""

from __future__ import annotations

import json
import subprocess
import sys
import threading
import time
from collections.abc import Callable
from concurrent.futures import Future, wait
from pathlib import Path
from types import ModuleType
from unittest import mock

import gate_memory
import gate_schedule
import gate_times
import process_group
import pytest
from conftest import configure, gate
from gate_config import Gate, Group

GIB = gate_schedule.GIB
MIB = gate_memory.MIB


def heavy(name: str = "tests") -> Gate:
    return {"name": name, "role": "tests", "command": ["x"]}


def packages_of(count: int) -> list[Group]:
    return [
        {"path": f"pkg-{i}", "depends_on": [], "checks": [heavy()]}
        for i in range(count)
    ]


def widest_run(
    monkeypatch: pytest.MonkeyPatch,
    count: int,
    *,
    cpus: int,
    memory: int | None,
    history: Callable[[Group, Gate], int | None] | None = None,
    observed: Callable[[Group, Gate], int | None] | None = None,
    readings: Callable[[], int | None] | None = None,
) -> int:
    """The most of `count` independent heavy gates that ran at once; each gate of the scheduler's first batch holds until the whole batch runs."""

    def fixed() -> int | None:
        return memory

    monkeypatch.setattr(gate_schedule.os, "cpu_count", lambda: cpus)
    monkeypatch.setattr(gate_schedule, "available_memory_bytes", readings or fixed)
    packages = packages_of(count)
    together = threading.Condition()
    batch: int | None = None
    opened = False
    active = widest = 0

    def open_when_all_run() -> None:
        nonlocal opened
        if batch is not None and active >= batch:
            opened = True
            together.notify_all()

    def first_batch(running: dict[Future[bool], int], return_when: str) -> object:
        nonlocal batch
        with together:
            if batch is None:
                batch = len(running)
                open_when_all_run()
        return wait(running, return_when=return_when)

    monkeypatch.setattr(gate_schedule, "wait", first_batch)

    def run(_group: Group, _gate: Gate) -> bool:
        nonlocal active, widest, opened
        with together:
            active += 1
            widest = max(widest, active)
            open_when_all_run()
            if not together.wait_for(lambda: opened, timeout=10):
                opened = True
            active -= 1
        return False

    checks = [(pkg, pkg["checks"][0]) for pkg in packages]
    assert gate_schedule.run_checks(checks, run, packages, history, observed) is False
    return widest


def test_a_gate_with_no_record_books_the_flat_share_and_security_scans_book_their_jobs() -> (
    None
):
    assert gate_schedule.gate_memory_bytes(heavy()) == 6 * GIB
    scan: Gate = {
        "name": "scan",
        "role": "security",
        "parallel": True,
        "command": ["semgrep", "scan", "--jobs", "3"],
    }
    assert gate_schedule.gate_memory_bytes(scan, 6) == 3 * GIB // 2
    light: Gate = {"name": "lint", "role": "lint", "parallel": True, "command": ["x"]}
    assert gate_schedule.gate_memory_bytes(light) == 0


def test_a_recorded_peak_books_the_peak_plus_a_margin_never_above_the_flat_share_while_it_fits() -> (
    None
):
    book = gate_schedule.gate_memory_bytes
    assert gate_memory.booking(2 * GIB) == 2 * GIB * 125 // 100 + 256 * MIB
    assert gate_memory.booking(10 * MIB) == gate_memory.FLOOR_BYTES
    assert book(heavy(), None, 2 * GIB) == gate_memory.booking(2 * GIB)
    assert book(heavy(), None, 10 * MIB) == gate_memory.FLOOR_BYTES
    assert book(heavy(), None, 5 * GIB) == 6 * GIB
    assert book(heavy(), None, 6 * GIB) == 6 * GIB
    assert book(heavy(), None, 9 * GIB) == 9 * GIB
    scan: Gate = {
        "name": "scan",
        "role": "security",
        "parallel": True,
        "command": ["semgrep", "scan", "--jobs", "2"],
    }
    assert book(scan, 6, 600 * MIB) == gate_memory.booking(600 * MIB)
    assert book(scan, 6, 5 * GIB // 2) == 3 * GIB
    assert book(scan, 6, 4 * GIB) == 4 * GIB
    light: Gate = {"name": "lint", "role": "lint", "parallel": True, "command": ["x"]}
    assert book(light, None, 3 * GIB) == 0


@pytest.mark.parametrize("cpus", [1, 2, 4, 8, 16])
@pytest.mark.parametrize("memory_gib", [0, 5, 8, 13, 28, 56])
def test_gates_with_no_record_run_as_many_at_once_as_the_old_budget_allowed(
    monkeypatch: pytest.MonkeyPatch, cpus: int, memory_gib: int
) -> None:
    memory = memory_gib * GIB
    expected = gate_schedule.serial_budget(cpus, memory)

    def none_recorded(_group: Group, _gate: Gate) -> int | None:
        return None

    assert (
        widest_run(monkeypatch, 10, cpus=cpus, memory=memory, history=none_recorded)
        == expected
    )
    assert widest_run(monkeypatch, 10, cpus=cpus, memory=memory) == expected


def test_gates_with_no_memory_reading_keep_the_unknown_budget(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    assert widest_run(monkeypatch, 10, cpus=16, memory=None) == 2


def test_recorded_peaks_let_more_gates_run_up_to_the_cpu_budget(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    def history(_group: Group, _gate: Gate) -> int | None:
        return GIB

    assert widest_run(monkeypatch, 10, cpus=8, memory=14 * GIB) == 2
    assert widest_run(monkeypatch, 10, cpus=8, memory=14 * GIB, history=history) == 4


def test_the_first_gate_starts_when_nothing_runs_whatever_its_booking(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    def history(_group: Group, _gate: Gate) -> int | None:
        return 100 * GIB

    assert widest_run(monkeypatch, 3, cpus=8, memory=GIB, history=history) == 1


def test_a_measured_gate_waits_when_memory_available_now_is_short(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    readings = iter([14 * GIB])

    def available() -> int:
        return next(readings, GIB)

    def history(_group: Group, _gate: Gate) -> int | None:
        return GIB

    def observed(_group: Group, _gate: Gate) -> int | None:
        return GIB

    widest = widest_run(
        monkeypatch,
        4,
        cpus=8,
        memory=None,
        history=history,
        observed=observed,
        readings=available,
    )
    assert widest == 1


def test_growth_to_come_counts_the_recorded_peak_less_the_size_now() -> None:
    running: list[tuple[int | None, int | None]] = [
        (3 * GIB, GIB),
        (2 * GIB, None),
        (GIB, 5 * GIB),
        (None, 4 * GIB),
    ]
    assert gate_schedule.grows_into(running) == 4 * GIB


def stat_line(pid: int, session: int, pages: int, name: str = "node") -> str:
    fields = ["S"] + ["0"] * 49
    fields[3] = str(session)
    fields[21] = str(pages)
    return f"{pid} ({name}) " + " ".join(fields)


def fake_proc(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    rows: list[tuple[int, int, int, str]],
) -> Path:
    proc = tmp_path / "proc"
    proc.mkdir()
    for pid, session, pages, name in rows:
        (proc / str(pid)).mkdir()
        (proc / str(pid) / "stat").write_text(stat_line(pid, session, pages, name))
    (proc / "meminfo").write_text("not a process\n")

    def getsid(pid: int) -> int:
        try:
            stat = (proc / str(pid) / "stat").read_bytes()
            return int(stat.rsplit(b")", 1)[1].split()[3])
        except (FileNotFoundError, IndexError, ValueError) as error:
            raise ProcessLookupError(pid) from error

    monkeypatch.setattr(gate_memory.os, "getsid", getsid)
    return proc


def measuring_proc(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A fake /proc that this system's sampler accepts as one it can measure with."""
    proc = fake_proc(tmp_path, monkeypatch, [])
    (proc / "self").mkdir()
    (proc / "self" / "stat").write_text(stat_line(1, 1, 1))
    return proc


def test_resident_size_sums_every_process_of_a_session_even_with_brackets_in_a_name(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    proc = fake_proc(
        tmp_path,
        monkeypatch,
        [
            (100, 100, 10, "bun"),
            (101, 100, 20, "node (worker) x"),
            (102, 100, 5, "tsc"),
            (200, 200, 7, "other"),
            (300, 1, 99, "unrelated"),
        ],
    )
    (proc / "999").mkdir()
    (proc / "998").mkdir()
    (proc / "998" / "stat").write_text("garbage")
    page = gate_memory.PAGE_BYTES
    assert gate_memory.resident_by_session(proc, frozenset({100, 200})) == {
        100: 35 * page,
        200: 7 * page,
    }
    assert gate_memory.resident_by_session(tmp_path / "gone", frozenset({100})) == {}


def test_one_scan_reads_each_wanted_process_stat_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    proc = fake_proc(
        tmp_path,
        monkeypatch,
        [
            (100, 100, 10, "wanted"),
            (201, 200, 5, "a"),
            (202, 200, 20, "b"),
            (203, 200, 7, "c"),
        ],
    )
    with mock.patch.object(
        Path, "read_text", autospec=True, side_effect=Path.read_text
    ) as read:
        assert gate_memory.resident_by_session(proc, frozenset({100})) == {
            100: 10 * gate_memory.PAGE_BYTES
        }
    read.assert_called_once_with(proc / "100/stat", errors="replace")


@pytest.mark.parametrize(
    ("error", "wanted_alive"), [(ProcessLookupError, False), (PermissionError, True)]
)
def test_session_lookup_errors_keep_the_old_stat_fallback_when_possible(
    error: type[OSError],
    wanted_alive: bool,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    proc = fake_proc(tmp_path, monkeypatch, [(100, 100, 10, "wanted")])

    def getsid(_pid: int) -> int:
        raise error

    monkeypatch.setattr(gate_memory.os, "getsid", getsid)
    with mock.patch.object(
        Path, "read_text", autospec=True, side_effect=Path.read_text
    ) as read:
        sizes = gate_memory.resident_by_session(proc, frozenset({100}))
    if wanted_alive:
        assert sizes == {100: 10 * gate_memory.PAGE_BYTES}
        read.assert_called_once_with(proc / "100/stat", errors="replace")
    else:
        assert sizes == {}
        read.assert_not_called()


def test_the_sampler_keeps_the_largest_sum_of_a_gate_and_stops_when_nothing_is_watched(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    proc = fake_proc(tmp_path, monkeypatch, [(100, 100, 10, "a"), (101, 101, 30, "b")])
    sampler = gate_memory.Sampler(proc, 0.01)
    page = gate_memory.PAGE_BYTES
    sampler.watch(100, "site/tests")
    sampler.watch(101, "site/tests")
    deadline = time.monotonic() + 5
    while sampler.peak("site/tests") != 40 * page and time.monotonic() < deadline:
        time.sleep(0.01)
    assert sampler.peak("site/tests") == 40 * page
    assert sampler.current("site/tests") == 40 * page
    (proc / "101" / "stat").write_text(stat_line(101, 101, 1, "b"))
    time.sleep(0.1)
    assert sampler.peak("site/tests") == 40 * page
    assert sampler.current("site/tests") == 11 * page
    sampler.unwatch(100)
    sampler.unwatch(101)
    if sampler.thread:
        sampler.thread.join(5)
    assert sampler.thread is None
    sampler.forget("site/tests")
    assert sampler.peak("site/tests") is None


def test_a_command_run_while_a_gate_is_tracked_is_watched_from_start_to_end(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    calls: list[tuple[str, object]] = []

    def watch(_pid: int, key: str) -> None:
        calls.append(("watch", key))

    def unwatch(pid: int) -> None:
        calls.append(("unwatch", pid))

    monkeypatch.setattr(gate_memory.SAMPLER, "watch", watch)
    monkeypatch.setattr(gate_memory.SAMPLER, "unwatch", unwatch)
    process_group.run_in_group([sys.executable, "-c", "pass"], timeout=60)
    assert calls == []
    process_group.TRACKING.key = "site/tests"
    try:
        result = process_group.run_in_group([sys.executable, "-c", "pass"], timeout=60)
    finally:
        del process_group.TRACKING.key
    assert [name for name, _ in calls] == ["watch", "unwatch"]
    assert calls[0][1] == "site/tests"
    assert result.returncode == 0


def test_tracking_is_off_where_the_system_has_no_proc(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    monkeypatch.setattr(gate_memory.SAMPLER, "proc", tmp_path / "missing")
    with gate_memory.tracking("site/tests"):
        assert getattr(process_group.TRACKING, "key", None) is None
    proc = measuring_proc(tmp_path, monkeypatch)
    monkeypatch.setattr(gate_memory.SAMPLER, "proc", proc)
    with gate_memory.tracking("site/tests"):
        assert process_group.TRACKING.key == "site/tests"
    assert getattr(process_group.TRACKING, "key", None) is None


def git_checkout(tmp_path: Path) -> Path:
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    return tmp_path


def test_a_run_keeps_its_peak_beside_its_pass_times_and_a_timeout_keeps_the_peaks(
    tmp_path: Path,
) -> None:
    root = git_checkout(tmp_path)
    for peak in (1, 2, 3, 4, 5, 6, None):
        if peak:
            gate_times.MEASURED["site/tests"] = peak
        gate_times.settle_gate_time(root, "site/tests", False, 9.0)
    times = json.loads(gate_times.gate_times(root).read_text())
    assert times["site/tests"]["peaks"] == [2, 3, 4, 5, 6]
    gate_times.record_gate_timeout(root, "site/tests")
    times = json.loads(gate_times.gate_times(root).read_text())
    assert times["site/tests"]["peaks"] == [2, 3, 4, 5, 6]
    assert times["site/tests"]["timed_out"] is True
    gate_times.record_gate_time(root, "plain/gate", 1.0)
    assert (
        "peaks" not in json.loads(gate_times.gate_times(root).read_text())["plain/gate"]
    )


def test_a_gate_peak_takes_the_larger_of_the_local_peak_and_the_project_file(
    tmp_path: Path,
) -> None:
    root = git_checkout(tmp_path)
    group: Group = {"path": "site", "checks": []}
    gate = heavy()
    assert gate_times.gate_peaks(root, None)(group, gate) is None
    gate_times.MEASURED["site/tests"] = 3 * GIB
    gate_times.settle_gate_time(root, "site/tests", False, 10.0)
    gate_times.MEASURED["site/tests"] = 2 * GIB
    gate_times.settle_gate_time(root, "site/tests", False, 20.0)
    (root / gate_times.PEAKS_FILE).write_text(json.dumps({"site/tests": 2048}))
    assert gate_times.gate_peaks(root, None)(group, gate) == 3 * GIB
    (root / gate_times.PEAKS_FILE).write_text(json.dumps({"site/tests": 8192}))
    assert gate_times.gate_peaks(root, None)(group, gate) == 8 * GIB
    assert gate_times.gate_peaks(root, "origin/main")(group, gate) == 8 * GIB


@pytest.mark.parametrize(
    "text",
    ["not json", "[1]", '{"a": "big"}', '{"a": -3}', '{"a": true}', '{"a": 1.5}'],
)
def test_a_wrong_project_peak_file_books_nothing(tmp_path: Path, text: str) -> None:
    (tmp_path / gate_times.PEAKS_FILE).write_text(text)
    assert gate_times.project_peaks(tmp_path) == {}


def test_a_run_prints_the_table_to_save_only_when_a_peak_is_missing_or_low(
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    tmp_path: Path,
) -> None:
    proc = measuring_proc(tmp_path, monkeypatch)
    sampler = gate_memory.Sampler(proc)
    monkeypatch.setattr(gate_memory, "SAMPLER", sampler)
    sampler.peaks.update(
        {
            "site/tests": 1000 * MIB,
            "site/build": 500 * MIB,
            "site/lint@related": 900 * MIB,
        }
    )
    seeds = {"site/tests": 900 * MIB, "site/build": 100 * MIB}
    (tmp_path / gate_times.PEAKS_FILE).write_text(
        json.dumps({name: size // MIB for name, size in seeds.items()})
    )
    gate_memory.report_peaks(tmp_path, None)
    shown = capsys.readouterr().out
    table = json.loads(shown[shown.index("{") :])
    assert table == {"site/tests": 900, "site/build": 500}
    assert gate_times.PEAKS_FILE in shown
    (tmp_path / gate_times.PEAKS_FILE).write_text(
        json.dumps({"site/tests": 1000, "site/build": 500})
    )
    gate_memory.report_peaks(tmp_path, None)
    assert capsys.readouterr().out == ""
    gate_memory.report_peaks(tmp_path, "origin/main")
    assert capsys.readouterr().out == ""


def test_a_real_gate_run_records_its_peak_where_the_system_can_measure_and_the_next_run_books_from_it(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setattr(gate_times, "GATE_FLOOR_SECONDS", 1)
    allocate = (
        "import time\nb = bytearray(300 * 1024**2)\nb[::4096] = b'x' * len(b[::4096])\n"
        "time.sleep(2.5)"
    )
    configure(tmp_path, [gate("suite", allocate)])
    group: Group = {"path": ".", "checks": []}
    suite: Gate = {"name": "suite", "command": ["x"]}
    for run in (1, 2):
        assert runner.check(timeout=120) == 0
        output = capsys.readouterr().out
        times = json.loads(gate_times.gate_times(tmp_path).read_text())
        peaks = gate_times.peak_list(times, "./suite")
        recorded = gate_times.gate_peaks(tmp_path, None)(group, suite)
        if not gate_memory.measurable():
            assert peaks == [] and recorded is None
            assert gate_times.PEAKS_FILE not in output
            return
        assert len(peaks) == run
        assert 300 * MIB <= peaks[-1] < 600 * MIB
        assert recorded == max(peaks)
        assert gate_times.PEAKS_FILE in output
        assert gate_schedule.gate_memory_bytes(suite, None, recorded) < 6 * GIB


def test_peaks_book_only_where_this_system_can_measure_them(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = git_checkout(tmp_path / "root")
    (root / gate_times.PEAKS_FILE).write_text(json.dumps({"site/tests": 2048}))
    group: Group = {"path": "site", "checks": []}
    monkeypatch.setattr(gate_memory.SAMPLER, "proc", tmp_path / "missing")
    history, observed = gate_memory.scheduling(root, None)
    assert history(group, heavy()) is None
    assert observed is None
    proc = measuring_proc(tmp_path, monkeypatch)
    monkeypatch.setattr(gate_memory.SAMPLER, "proc", proc)
    history, observed = gate_memory.scheduling(root, None)
    assert history(group, heavy()) == 2048 * MIB
    assert observed is not None
