"""Replay of a CI job through the real scheduler's admission rules on a virtual clock, with fake gates that take the logged times and assumed peak sizes."""

from __future__ import annotations

import gate_schedule
import pytest
from gate_config import Gate, Group

GIB = gate_schedule.GIB


LOGGED: dict[int, float] = {}


def serial(name: str, role: str, seconds: float) -> Gate:
    gate: Gate = {"name": name, "role": role, "command": ["x"]}
    LOGGED[id(gate)] = seconds
    return gate


def parallel(name: str, role: str, seconds: float) -> Gate:
    gate: Gate = {"name": name, "role": role, "command": ["x"], "parallel": True}
    LOGGED[id(gate)] = seconds
    return gate


def fixture() -> list[Group]:
    """Packages modelled on the gates of 8 seconds or more in a logged CI job on 8 CPUs and 14 GiB."""
    packages: list[Group] = [
        {
            "path": "web",
            "language": "javascript",
            "depends_on": [],
            "checks": [
                parallel("format-lint", "format-lint", 12),
                serial("types", "types", 31),
                serial("tests", "tests", 158),
                parallel("react", "react", 14),
                serial("build", "build", 22),
                serial("boundaries", "boundaries", 94),
                serial("project-typecheck", "project-typecheck", 57),
            ],
        }
    ]
    for number, seconds in enumerate([16, 26, 23, 16, 67, 14, 10, 211]):
        packages.append(
            {
                "path": f"services/s{number}",
                "language": "javascript",
                "depends_on": [],
                "checks": [
                    parallel("types-lint", "types-lint", 3),
                    serial("tests", "tests", seconds),
                    parallel("dead-code", "dead-code-duplicates", 2),
                ],
            }
        )
    packages.append(
        {
            "path": "lib",
            "language": "dart",
            "depends_on": [],
            "checks": [serial("tests", "tests", 44)],
        }
    )
    packages.append(
        {
            "path": ".",
            "language": "javascript",
            "depends_on": [],
            "checks": [
                serial("contracts", "tests", 32),
                serial("tests", "tests", 26),
                parallel("freshness", "freshness", 20),
                parallel("secrets", "secrets-files", 5),
                parallel("security", "security", 90),
                serial("performance", "performance", 15),
            ],
        }
    )
    return packages


def seconds_of(gate: Gate) -> float:
    return LOGGED[id(gate)]


def replay(
    monkeypatch: pytest.MonkeyPatch,
    peak_gib: float | None,
    *,
    memory_gib: int = 14,
) -> tuple[float, dict[str, list[str]]]:
    """Job time in logged seconds, and the order in which each package's gates started."""
    monkeypatch.setattr(gate_schedule.os, "cpu_count", lambda: 8)
    monkeypatch.setattr(
        gate_schedule, "available_memory_bytes", lambda: memory_gib * GIB
    )
    packages = fixture()
    checks = [(group, gate) for group in packages for gate in group["checks"]]

    def history(_group: Group, _gate: Gate) -> int | None:
        return None if peak_gib is None else int(peak_gib * GIB)

    plan = gate_schedule.make_plan(checks, packages, history)
    waiting = list(range(len(plan.ordered)))
    ends: dict[int, float] = {}
    finished: set[int] = set()
    started: dict[str, list[str]] = {}
    now = 0.0
    while waiting or ends:
        for index in gate_schedule.admissions(
            plan, waiting, list(ends), finished, None
        ):
            group, gate = plan.ordered[index]
            waiting.remove(index)
            started.setdefault(group["path"], []).append(gate["name"])
            ends[index] = now + seconds_of(gate)
        assert ends, "no gate can start and none is running"
        now = min(ends.values())
        for index in [index for index, end in ends.items() if end == now]:
            del ends[index]
            finished.add(index)
    return now, started


def serial_order(package: Group, started: dict[str, list[str]]) -> list[str]:
    """The serial gates of a package in the order they started."""
    wanted = {
        g["name"] for g in package["checks"] if not gate_schedule.parallel_gate(g)
    }
    return [name for name in started[package["path"]] if name in wanted]


def test_assumed_recorded_peaks_shorten_a_replayed_job_and_keep_each_package_order(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    before, before_order = replay(monkeypatch, None)
    after, after_order = replay(monkeypatch, 2)
    print(f"replay: before {before:.0f} s, after {after:.0f} s")
    assert after < before * 0.85
    for package in fixture():
        configured = [
            g["name"] for g in package["checks"] if not gate_schedule.parallel_gate(g)
        ]
        assert serial_order(package, before_order) == configured
        assert serial_order(package, after_order) == configured
