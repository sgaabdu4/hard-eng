"""Tests for memory-bounded serial gate scheduling and Semgrep job limits."""

from __future__ import annotations

import os
import threading
from pathlib import Path

import gate_schedule
import hot_paths
import pytest
from conftest import init
from gate_config import Gate, Group


def assert_concurrent_serial_packages(count: int, prefix: str = "pkg") -> None:
    barrier = threading.Barrier(count, timeout=5)
    packages: list[Group] = [
        {
            "path": f"{prefix}-{i}",
            "depends_on": [],
            "checks": [{"name": "tests", "role": "tests", "command": ["x"]}],
        }
        for i in range(count)
    ]
    assert (
        gate_schedule.run_checks(
            [(pkg, pkg["checks"][0]) for pkg in packages],
            lambda _g, _gate: (barrier.wait(), False)[1],
            packages,
        )
        is False
    )


def _multi_runtime_packages() -> list[Group]:
    return [
        {
            "path": "apps/web",
            "depends_on": [],
            "checks": [
                {"name": "build", "role": "build", "command": ["next", "build"]},
                {
                    "name": "lint",
                    "role": "lint",
                    "parallel": True,
                    "command": ["biome"],
                },
            ],
        },
        {
            "path": "apps/mobile",
            "depends_on": [],
            "checks": [
                {"name": "tests", "role": "tests", "command": ["flutter", "test"]},
                {
                    "name": "format",
                    "role": "format",
                    "parallel": True,
                    "command": ["dart", "format"],
                },
            ],
        },
        {
            "path": "packages/core",
            "depends_on": [],
            "checks": [
                {"name": "tests", "role": "tests", "command": ["dart", "test"]},
            ],
        },
    ]


def _measure_multi_runtime_peak_serial(
    expected_serial: int, *, require_parallel_overlap: bool = False
) -> int:
    packages = _multi_runtime_packages()
    checks = [(pkg, gate) for pkg in packages for gate in pkg["checks"]]
    lock = threading.Lock()
    active_serial = 0
    peak_serial = 0
    serial_started = 0
    serial_barrier = threading.Barrier(expected_serial, timeout=5)
    parallel_barrier = threading.Barrier(2, timeout=5)
    overflow = threading.Event()

    def run(_group: Group, gate: Gate) -> bool:
        nonlocal active_serial, peak_serial, serial_started
        if gate_schedule.parallel_gate(gate):
            if require_parallel_overlap and gate["name"] == "format":
                parallel_barrier.wait()
            return False
        with lock:
            active_serial += 1
            peak_serial = max(peak_serial, active_serial)
            seen = serial_started
            serial_started += 1
            if active_serial > expected_serial:
                overflow.set()
        if seen < expected_serial:
            serial_barrier.wait()
            if require_parallel_overlap and seen == 0:
                parallel_barrier.wait()
            overflow.wait(0.05)
        with lock:
            active_serial -= 1
        return False

    assert gate_schedule.run_checks(checks, run, packages) is False
    return peak_serial


def test_multi_runtime_serial_budget_prevents_oom_on_bounded_ram_sixteen_core_runner(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    gib = gate_schedule.GIB
    meminfo = tmp_path / "meminfo"
    cgroup_root = tmp_path / "cgroup"
    proc_cgroup = tmp_path / "proc_cgroup"
    mountinfo = tmp_path / "mountinfo"
    monkeypatch.setattr(os, "cpu_count", lambda: 16)
    monkeypatch.setattr(gate_schedule, "PROC_MEMINFO", meminfo)
    monkeypatch.setattr(gate_schedule, "CGROUP_ROOT", cgroup_root)
    monkeypatch.setattr(gate_schedule, "PROC_CGROUP", proc_cgroup)
    monkeypatch.setattr(gate_schedule, "PROC_MOUNTINFO", mountinfo)

    meminfo.write_text(
        f"MemTotal: {16 * gib // 1024} kB\nMemAvailable: {12 * gib // 1024} kB\n"
    )
    assert _measure_multi_runtime_peak_serial(2) == 2

    meminfo.write_text(
        f"MemTotal: {8 * gib // 1024} kB\nMemAvailable: {8 * gib // 1024} kB\n"
    )
    assert _measure_multi_runtime_peak_serial(1, require_parallel_overlap=True) == 1

    meminfo.write_text(
        f"MemTotal: {64 * gib // 1024} kB\nMemAvailable: {60 * gib // 1024} kB\n"
    )
    cgroup_root.mkdir()
    (cgroup_root / "memory.max").write_text(f"{8 * gib}\n")
    assert _measure_multi_runtime_peak_serial(1, require_parallel_overlap=True) == 1

    (cgroup_root / "memory.max").write_text("max\n")
    assert_concurrent_serial_packages(8, "fast")


def test_available_memory_bytes_reads_meminfo_cgroups_and_safe_fallback(
    tmp_path: Path,
) -> None:
    gib = gate_schedule.GIB
    missing = tmp_path / "missing"
    meminfo = tmp_path / "meminfo"
    meminfo.write_text(
        f"MemTotal: {16 * gib // 1024} kB\nMemAvailable: {12 * gib // 1024} kB\n"
    )
    assert gate_schedule.available_memory_bytes(meminfo, missing, missing) == 12 * gib

    meminfo.write_text(f"MemTotal: {16 * gib // 1024} kB\n")
    assert gate_schedule.available_memory_bytes(meminfo, missing, missing) == 16 * gib

    meminfo.write_text(f"MemTotal: {8 * gib // 1024} kB\nMemAvailable: 0 kB\n")
    assert gate_schedule.available_memory_bytes(meminfo, missing, missing) == 0

    for bad in (
        "garbage\n",
        "MemTotal: 0 kB\n",
        "MemAvailable: -5 kB\n",
        "MemAvailable: 10 MB\n",
    ):
        meminfo.write_text(bad)
        assert gate_schedule.available_memory_bytes(meminfo, missing, missing) is None
    meminfo.write_bytes(b"\xff\xfeMemAvailable: bad\n")
    assert gate_schedule.available_memory_bytes(meminfo, missing, missing) is None
    assert gate_schedule.available_memory_bytes(missing, missing, missing) is None

    cg = tmp_path / "cgv2"
    leaf = cg / "system.slice/runner.service"
    leaf.mkdir(parents=True)
    proc_cg = tmp_path / "proc_cg"
    proc_cg.write_text("0::/system.slice/runner.service\n")
    (cg / "system.slice/memory.max").write_text(f"{10 * gib}\n")
    (cg / "system.slice/memory.current").write_text(f"{5 * gib}\n")
    (cg / "system.slice/memory.stat").write_text(
        f"anon {2 * gib}\ninactive_file {3 * gib}\n"
    )
    (leaf / "memory.max").write_text("max\n")
    meminfo.write_text(f"MemAvailable: {60 * gib // 1024} kB\n")
    assert gate_schedule.available_memory_bytes(meminfo, cg, proc_cg) == 8 * gib

    cg1 = tmp_path / "cgv1"
    mem_v1 = cg1 / "memory/docker/box"
    mem_v1.mkdir(parents=True)
    proc_cg1 = tmp_path / "proc_cg1"
    proc_cg1.write_text("4:memory:/docker/box\n")
    (mem_v1 / "memory.limit_in_bytes").write_text(f"{9 * gib}\n")
    (mem_v1 / "memory.usage_in_bytes").write_text(f"{4 * gib}\n")
    (mem_v1 / "memory.stat").write_text(f"total_inactive_file {2 * gib}\n")
    assert gate_schedule.available_memory_bytes(meminfo, cg1, proc_cg1) == 7 * gib
    (mem_v1 / "memory.limit_in_bytes").write_text("9223372036854771712\n")
    assert gate_schedule.available_memory_bytes(missing, cg1, proc_cg1) is None


def test_sysconf_fallback_and_serial_budget_boundaries(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    gib = gate_schedule.GIB

    def no_meminfo(_path: Path) -> None:
        return None

    def no_cgroup(_root: Path, _proc: Path, _mount: Path | None = None) -> None:
        return None

    def fake_sysconf(name: str | int) -> int:
        return 4096 if name == "SC_PAGE_SIZE" else 4 * 1024 * 1024

    def neg_sysconf(_name: str | int) -> int:
        return -1

    def fail_sysconf(_name: str | int) -> int:
        raise OSError("unsupported")

    monkeypatch.setattr(gate_schedule, "_read_meminfo", no_meminfo)
    monkeypatch.setattr(gate_schedule, "_read_cgroup_memory", no_cgroup)
    monkeypatch.setattr(gate_schedule.sys, "platform", "darwin")
    monkeypatch.setattr(os, "sysconf", fake_sysconf)
    assert gate_schedule.available_memory_bytes() == 16 * gib

    monkeypatch.setattr(os, "sysconf", neg_sysconf)
    assert gate_schedule.available_memory_bytes() is None

    monkeypatch.setattr(os, "sysconf", fail_sysconf)
    assert gate_schedule.available_memory_bytes() is None

    monkeypatch.setattr(gate_schedule.sys, "platform", "linux")
    assert gate_schedule.available_memory_bytes() is None

    assert gate_schedule.serial_budget(1, 16 * gib) == 1
    assert gate_schedule.serial_budget(4, 13 * gib) == 2
    assert gate_schedule.serial_budget(8, 28 * gib) == 4
    assert gate_schedule.serial_budget(16, 56 * gib) == 8
    assert gate_schedule.serial_budget(16, 12 * gib) == 2
    assert gate_schedule.serial_budget(16, 8 * gib) == 1
    assert gate_schedule.serial_budget(16, 0) == 1
    assert gate_schedule.serial_budget(16, None) == 2
    assert gate_schedule.serial_budget(1, None) == 1


def test_semgrep_jobs_bounds_workers_by_available_memory(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    gib = gate_schedule.GIB
    root = tmp_path / "repo"
    init(root)
    group: Group = {"path": ".", "checks": []}
    gate: Gate = {
        "name": "security",
        "role": "security",
        "command": ["semgrep", "scan", "--jobs", "2", "."],
    }
    monkeypatch.setattr(os, "cpu_count", lambda: 16)
    monkeypatch.setattr(gate_schedule, "available_memory_bytes", lambda: 4 * gib)
    scaled_low = hot_paths.semgrep_options(root, group, gate, gate["command"])
    assert scaled_low[scaled_low.index("--jobs") + 1] == "4"

    monkeypatch.setattr(gate_schedule, "available_memory_bytes", lambda: 1 * gib)
    scaled_tight = hot_paths.semgrep_options(root, group, gate, gate["command"])
    assert scaled_tight[scaled_tight.index("--jobs") + 1] == "1"

    monkeypatch.setattr(gate_schedule, "available_memory_bytes", lambda: None)
    scaled_unknown = hot_paths.semgrep_options(root, group, gate, gate["command"])
    assert scaled_unknown[scaled_unknown.index("--jobs") + 1] == "2"

    monkeypatch.setattr(gate_schedule, "available_memory_bytes", lambda: 12 * gib)
    scaled_high = hot_paths.semgrep_options(root, group, gate, gate["command"])
    assert scaled_high[scaled_high.index("--jobs") + 1] == "6"
    assert (
        hot_paths.semgrep_jobs() * gate_schedule.BYTES_PER_SEMGREP_JOB
        == gate_schedule.gate_memory_bytes({**gate, "parallel": True})
    )


def test_security_scan_shares_memory_budget_with_heavy_serial_gates(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    gib = gate_schedule.GIB
    monkeypatch.setattr(os, "cpu_count", lambda: 16)
    packages = _multi_runtime_packages()
    shared: Group = {"path": ".", "depends_on": [], "checks": []}
    semgrep: Gate = {
        "name": "security",
        "role": "security",
        "parallel": True,
        "command": ["semgrep", "scan", "."],
    }
    checks = [(pkg, gate) for pkg in packages for gate in pkg["checks"]] + [
        (shared, semgrep)
    ]

    def run_with_budget(memory_bytes: int, expected_peak_bytes: int) -> int:
        monkeypatch.setattr(
            gate_schedule, "available_memory_bytes", lambda: memory_bytes
        )
        lock = threading.Lock()
        active_bytes = 0
        peak_bytes = 0
        overflow = threading.Event()
        release_count = 0

        def run(_group: Group, gate: Gate) -> bool:
            nonlocal active_bytes, peak_bytes, release_count
            default_jobs = gate_schedule.semgrep_job_budget(16, memory_bytes)
            cost = gate_schedule.gate_memory_bytes(gate, default_jobs)
            if cost == 0:
                return False
            with lock:
                active_bytes += cost
                peak_bytes = max(peak_bytes, active_bytes)
                if active_bytes > expected_peak_bytes:
                    overflow.set()
                hold = release_count < 2
                release_count += 1
            if hold:
                overflow.wait(0.05)
            with lock:
                active_bytes -= cost
            return False

        assert gate_schedule.run_checks(checks, run, [*packages, shared]) is False
        return peak_bytes

    assert run_with_budget(12 * gib, 12 * gib) <= 12 * gib
    assert run_with_budget(8 * gib, 6 * gib) == 6 * gib
    assert run_with_budget(2 * gib, 6 * gib) == 6 * gib

    monkeypatch.setattr(gate_schedule, "available_memory_bytes", lambda: 64 * gib)
    barrier = threading.Barrier(9, timeout=5)
    fast_pkgs: list[Group] = [
        {
            "path": f"hi-{i}",
            "depends_on": [],
            "checks": [{"name": "tests", "role": "tests", "command": ["x"]}],
        }
        for i in range(8)
    ]
    fast_checks = [(pkg, pkg["checks"][0]) for pkg in fast_pkgs] + [(shared, semgrep)]
    assert (
        gate_schedule.run_checks(
            fast_checks,
            lambda _g, _gate: (barrier.wait(), False)[1],
            [*fast_pkgs, shared],
        )
        is False
    )


def test_explicit_semgrep_jobs_count_uses_actual_worker_reservation(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    gib = gate_schedule.GIB
    monkeypatch.setattr(os, "cpu_count", lambda: 16)
    monkeypatch.setattr(gate_schedule, "available_memory_bytes", lambda: 4 * gib)
    scan_a: Group = {"path": "apps/a", "depends_on": [], "checks": []}
    scan_b: Group = {"path": "apps/b", "depends_on": [], "checks": []}
    explicit_six: Gate = {
        "name": "security",
        "role": "security",
        "parallel": True,
        "command": ["semgrep", "scan", "--jobs", "6", "."],
    }
    lock = threading.Lock()
    active_scans = 0
    peak_scans = 0
    saw_overlap = threading.Event()

    def run_scan(_group: Group, _gate: Gate) -> bool:
        nonlocal active_scans, peak_scans
        with lock:
            active_scans += 1
            peak_scans = max(peak_scans, active_scans)
            if active_scans > 1:
                saw_overlap.set()
        saw_overlap.wait(0.05)
        with lock:
            active_scans -= 1
        return False

    assert (
        gate_schedule.run_checks(
            [(scan_a, explicit_six), (scan_b, explicit_six)],
            run_scan,
            [scan_a, scan_b],
        )
        is False
    )
    assert peak_scans == 1

    short_six: Gate = {
        **explicit_six,
        "command": ["semgrep", "scan", "-j6", "."],
    }
    peak_scans = 0
    saw_overlap.clear()
    assert (
        gate_schedule.run_checks(
            [(scan_a, short_six), (scan_b, short_six)],
            run_scan,
            [scan_a, scan_b],
        )
        is False
    )
    assert peak_scans == 1
    assert gate_schedule.gate_memory_bytes(short_six, 4) == 3 * gib
    assert (
        gate_schedule.gate_memory_bytes(
            {
                **explicit_six,
                "command": ["semgrep", "scan", "--jobs", "2", "--", "-j6"],
            },
            4,
        )
        == 2 * gib
    )
    assert (
        gate_schedule.gate_memory_bytes(
            {**explicit_six, "command": ["semgrep", "scan", "-j=6", "."]},
            4,
        )
        == 2 * gib
    )
    assert (
        gate_schedule.gate_memory_bytes(
            {
                **explicit_six,
                "command": [
                    "env",
                    "-u",
                    "SEMGREP_APP_TOKEN",
                    "--",
                    "semgrep",
                    "scan",
                    "--jobs",
                    "6",
                    ".",
                ],
            },
            4,
        )
        == 3 * gib
    )
    assert (
        gate_schedule.gate_memory_bytes(
            {
                **explicit_six,
                "command": ["env", "--", "semgrep", "-j6", "."],
            },
            4,
        )
        == 3 * gib
    )
    assert (
        gate_schedule.gate_memory_bytes(
            {
                **explicit_six,
                "command": [
                    "semgrep",
                    "--jobs",
                    "6",
                    "--config",
                    ".semgrep.yml",
                    "--exclude",
                    "**/semgrep",
                    "scan",
                ],
            },
            4,
        )
        == 3 * gib
    )
    assert (
        gate_schedule.gate_memory_bytes(
            {
                **explicit_six,
                "command": [
                    "uv",
                    "run",
                    "--group",
                    "semgrep",
                    "--",
                    "semgrep",
                    "scan",
                    "--jobs",
                    "6",
                    "--config",
                    ".semgrep.yml",
                    ".",
                ],
            },
            4,
        )
        == 3 * gib
    )
    assert (
        gate_schedule.gate_memory_bytes(
            {
                **explicit_six,
                "command": [
                    "env",
                    "--",
                    "SEMGREP_SEND_METRICS=off",
                    "semgrep",
                    "scan",
                    "--jobs",
                    "6",
                    "--config",
                    ".semgrep.yml",
                    ".",
                ],
            },
            4,
        )
        == 3 * gib
    )
    assert (
        gate_schedule.gate_memory_bytes(
            {
                **explicit_six,
                "command": [
                    "uv",
                    "run",
                    "--",
                    "semgrep",
                    "--jobs",
                    "6",
                    "--config",
                    ".semgrep.yml",
                    "--exclude",
                    "vendor/semgrep",
                    "scan",
                ],
            },
            4,
        )
        == 3 * gib
    )
    assert (
        gate_schedule.gate_memory_bytes(
            {
                **explicit_six,
                "command": [
                    "uvx",
                    "semgrep",
                    "--jobs",
                    "6",
                    "--config",
                    ".semgrep.yml",
                    "--exclude",
                    "vendor/semgrep",
                    "scan",
                ],
            },
            4,
        )
        == 3 * gib
    )
    assert (
        gate_schedule.gate_memory_bytes(
            {
                **explicit_six,
                "command": [
                    "uvx",
                    "semgrep@latest",
                    "scan",
                    "--jobs",
                    "2",
                    "--",
                    "semgrep",
                ],
            },
            4,
        )
        == 2 * gib
    )


def test_cgroup_subtree_mount_from_mountinfo_resolves_container_limit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    gib = gate_schedule.GIB
    meminfo = tmp_path / "meminfo"
    meminfo.write_text(f"MemAvailable: {60 * gib // 1024} kB\n")

    cg = tmp_path / "cgv2_subtree"
    (cg / "runner").mkdir(parents=True)
    (cg / "runner/memory.max").write_text(f"{8 * gib}\n")
    proc_cg = tmp_path / "proc_cg"
    proc_cg.write_text("0::/ci/runner\n")
    mountinfo = tmp_path / "mountinfo"
    mountinfo.write_text(
        "42 29 0:30 /ci /sys/fs/cgroup rw,nosuid - cgroup2 cgroup2 rw\n"
    )
    assert (
        gate_schedule.available_memory_bytes(meminfo, cg, proc_cg, mountinfo) == 8 * gib
    )

    proc_cg.write_text("0::/ci2/runner\n")
    assert (
        gate_schedule.available_memory_bytes(meminfo, cg, proc_cg, mountinfo)
        == 60 * gib
    )

    cg1 = tmp_path / "cgv1_subtree"
    (cg1 / "memory/runner").mkdir(parents=True)
    (cg1 / "memory/runner/memory.limit_in_bytes").write_text(f"{7 * gib}\n")
    proc_cg1 = tmp_path / "proc_cg1"
    proc_cg1.write_text("4:memory:/ci/runner\n")
    mountinfo1 = tmp_path / "mountinfo1"
    mountinfo1.write_text(
        "51 30 0:35 /ci /sys/fs/cgroup/memory rw,nosuid - cgroup cgroup rw,memory\n"
    )
    assert (
        gate_schedule.available_memory_bytes(meminfo, cg1, proc_cg1, mountinfo1)
        == 7 * gib
    )

    cg_dual = tmp_path / "cgv2_dual"
    (cg_dual / "ci/runner").mkdir(parents=True)
    (cg_dual / "ci/memory.max").write_text(f"{8 * gib}\n")
    (cg_dual / "ci/runner/memory.max").write_text("max\n")
    bind_dir = cg_dual / "bind"
    bind_dir.mkdir()
    (bind_dir / "memory.max").write_text("max\n")
    proc_dual = tmp_path / "proc_dual"
    proc_dual.write_text("0::/ci/runner\n")
    mountinfo_dual = tmp_path / "mountinfo_dual"
    mountinfo_dual.write_text(
        "32 25 0:28 / /sys/fs/cgroup rw - cgroup2 cgroup2 rw\n"
        f"48 25 0:28 /ci/runner {bind_dir} rw - cgroup2 cgroup2 rw\n"
    )
    assert (
        gate_schedule.available_memory_bytes(
            meminfo, cg_dual, proc_dual, mountinfo_dual
        )
        == 8 * gib
    )

    blocked = cg_dual / "restricted/bind"
    mountinfo_blocked = tmp_path / "mountinfo_blocked"
    mountinfo_blocked.write_text(
        "32 25 0:28 / /sys/fs/cgroup rw - cgroup2 cgroup2 rw\n"
        f"48 25 0:28 /ci/runner {blocked} rw - cgroup2 cgroup2 rw\n"
    )
    real_is_dir = Path.is_dir

    def guarded_is_dir(path: Path) -> bool:
        if path == blocked:
            raise PermissionError("restricted mount")
        return real_is_dir(path)

    monkeypatch.setattr(Path, "is_dir", guarded_is_dir)
    assert (
        gate_schedule.available_memory_bytes(
            meminfo, cg_dual, proc_dual, mountinfo_blocked
        )
        == 8 * gib
    )
