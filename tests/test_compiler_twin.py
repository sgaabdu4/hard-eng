"""A project compiler check that repeats the strict check reuses its result only when both compilers are byte-identical."""

from __future__ import annotations

import json
import os
import subprocess
import sys
import threading
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import compiler_twin
import gate_schedule
import pytest
from gate_config import Gate, Group
from test_gate_speed import packages

FLAGS = ["--noEmit", "--strict"]


def install(base: Path, *, native: bytes = b"native-1", lib: str = "lib-1") -> Path:
    """A `node_modules` with the TypeScript layout of version 7: a launcher package and a native package beside it."""
    package = base / "node_modules" / "typescript"
    (package / "bin").mkdir(parents=True)
    (package / "lib").mkdir()
    (package / "package.json").write_text('{"version": "7.0.2"}')
    (package / "bin" / "tsc").write_text("#!/bin/sh\nexit 0\n")
    (package / "bin" / "tsc").chmod(0o755)
    (package / "lib" / "tsc.js").write_text(lib)
    scoped = base / "node_modules" / "@typescript" / "native" / "lib"
    scoped.mkdir(parents=True)
    (scoped / "tsc").write_bytes(native)
    return package / "bin" / "tsc"


def project_tsc(app: Path, native: bytes = b"native-1", lib: str = "lib-1") -> Path:
    entry = install(app, native=native, lib=lib)
    link = app / "node_modules" / ".bin" / "tsc"
    link.parent.mkdir()
    link.symlink_to(os.path.relpath(entry, link.parent))
    return link


def managed_tsc(base: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    entry = install(base)
    link = base / "bin" / "tsc"
    link.parent.mkdir()
    link.symlink_to(os.path.relpath(entry, link.parent))
    monkeypatch.setenv("PATH", f"{link.parent}{os.pathsep}{os.environ['PATH']}")


def strict_gate() -> Gate:
    return {"name": "types", "role": "types", "command": ["tsc", *FLAGS]}


def project_gate(flags: list[str] | None = None) -> Gate:
    return {
        "name": "project-types",
        "role": "project-types",
        "command": ["./node_modules/.bin/tsc", *(flags or FLAGS)],
    }


def package(tmp_path: Path) -> Group:
    (tmp_path / "app").mkdir(exist_ok=True)
    return {"path": "app", "language": "javascript", "checks": []}


def test_two_installs_with_the_same_bytes_have_the_same_identity_and_any_changed_byte_differs(
    tmp_path: Path,
) -> None:
    first = install(tmp_path / "a")
    same = install(tmp_path / "b")
    native = install(tmp_path / "c", native=b"native-2")
    lib = install(tmp_path / "d", lib="lib-2")
    found = compiler_twin.identity(first)
    assert found is not None
    assert compiler_twin.identity(same) == found
    assert compiler_twin.identity(native) != found
    assert compiler_twin.identity(lib) != found


def test_a_compiler_outside_a_typescript_package_or_unreadable_has_no_identity(
    tmp_path: Path,
) -> None:
    script = tmp_path / "tsc"
    script.write_text("#!/bin/sh\n")
    assert compiler_twin.identity(script) is None
    assert compiler_twin.identity(tmp_path / "missing") is None


def test_a_compiler_over_the_size_limit_has_no_identity(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    entry = install(tmp_path)
    monkeypatch.setattr(compiler_twin, "MAX_COMPILER_BYTES", 4)
    assert compiler_twin.identity(entry) is None


def test_the_project_and_managed_compilers_match_only_when_every_byte_matches(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    group = package(tmp_path)
    managed_tsc(tmp_path / "managed", monkeypatch)
    project_tsc(tmp_path / "app")
    assert compiler_twin.same_compiler(tmp_path, group, strict_gate(), project_gate())


@pytest.mark.parametrize(
    ("native", "lib"),
    [(b"patched", "lib-1"), (b"native-1", "patched")],
    ids=["native", "launcher"],
)
def test_a_patched_compiler_of_the_same_version_does_not_match(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, native: bytes, lib: str
) -> None:
    group = package(tmp_path)
    managed_tsc(tmp_path / "managed", monkeypatch)
    project_tsc(tmp_path / "app", native=native, lib=lib)
    assert not compiler_twin.same_compiler(
        tmp_path, group, strict_gate(), project_gate()
    )


def test_no_managed_compiler_a_missing_project_compiler_or_a_shim_does_not_match(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    group = package(tmp_path)
    monkeypatch.setenv("PATH", str(tmp_path / "empty"))
    project_tsc(tmp_path / "app")
    assert not compiler_twin.same_compiler(
        tmp_path, group, strict_gate(), project_gate()
    )
    shims = tmp_path / "shims"
    shims.mkdir()
    (shims / "tsc").write_text("#!/bin/sh\n")
    (shims / "tsc").chmod(0o755)
    monkeypatch.setenv("PATH", f"{shims}{os.pathsep}{os.environ['PATH']}")
    assert not compiler_twin.same_compiler(
        tmp_path, group, strict_gate(), project_gate()
    )
    managed_tsc(tmp_path / "managed", monkeypatch)
    (tmp_path / "app" / "node_modules" / ".bin" / "tsc").unlink()
    assert not compiler_twin.same_compiler(
        tmp_path, group, strict_gate(), project_gate()
    )


def test_a_tsconfig_that_builds_other_configs_does_not_match(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    group = package(tmp_path)
    managed_tsc(tmp_path / "managed", monkeypatch)
    project_tsc(tmp_path / "app")
    (tmp_path / "app" / "other.json").write_text("{}")
    (tmp_path / "app" / "tsconfig.json").write_text(
        '{"files": [], "references": [{"path": "./other.json"}]}'
    )
    assert not compiler_twin.same_compiler(
        tmp_path, group, strict_gate(), project_gate()
    )


def test_only_the_same_flags_and_the_project_compiler_make_a_twin() -> None:
    assert compiler_twin.typescript_twin(strict_gate(), project_gate())
    assert not compiler_twin.typescript_twin(
        strict_gate(), project_gate([*FLAGS, "--skipLibCheck"])
    )
    other: Gate = {**project_gate(), "command": ["tsc", *FLAGS]}
    assert not compiler_twin.typescript_twin(strict_gate(), other)
    assert not compiler_twin.typescript_twin(
        {**strict_gate(), "role": "lint"}, project_gate()
    )


def declared(gate: Gate, parallel: bool) -> Gate:
    result: Gate = {**gate, "parallel": parallel}
    return result


def scheduled(
    configured: list[Gate],
    group: Group,
    same: bool,
    strict_fails: bool = False,
    parallel: bool = False,
) -> tuple[list[str], list[str], bool | None]:
    """Run the gates through the scheduler: the names that ran, those reused, the result."""
    ran: list[str] = []
    reused: list[str] = []
    lock = threading.Lock()
    gates: list[Gate] = [declared(gate, parallel) for gate in configured]
    group = {**group, "checks": gates, "depends_on": []}

    def run(_group: Group, gate: Gate) -> bool:
        with lock:
            ran.append(gate["name"])
        return strict_fails and gate["name"] == "types"

    def same_as(_group: Group, _strict: Gate, copy: Gate) -> bool:
        with lock:
            if same:
                reused.append(copy["name"])
        return same

    checks = [(group, gate) for gate in gates]
    result = gate_schedule.run_checks(checks, run, [group], None, None, same_as)
    return ran, reused, result


def test_a_project_check_after_its_finished_twin_reports_the_twin_result_without_running(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    ran, reused, result = scheduled(
        [strict_gate(), project_gate()], package(tmp_path), same=True
    )
    assert ran == ["types"]
    assert reused == ["project-types"]
    assert result is False
    assert (
        "PASS project-types (same compiler and flags as types; elapsed 0.000s) @ app"
        in capsys.readouterr().out
    )


def test_a_failed_twin_fails_its_copy_too(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    ran, _, result = scheduled(
        [strict_gate(), project_gate()], package(tmp_path), same=True, strict_fails=True
    )
    assert ran == ["types"]
    assert result is True
    assert "FAIL project-types (same compiler and flags as types" in (
        capsys.readouterr().out
    )


def test_when_the_compilers_differ_both_run_in_the_configured_order(
    tmp_path: Path,
) -> None:
    ran, _, result = scheduled(
        [strict_gate(), project_gate()], package(tmp_path), same=False
    )
    assert ran == ["types", "project-types"]
    assert result is False


def test_a_project_check_configured_before_its_twin_keeps_its_place_and_runs(
    tmp_path: Path,
) -> None:
    ran, reused, _ = scheduled(
        [project_gate(), strict_gate()], package(tmp_path), same=True
    )
    assert ran == ["project-types", "types"]
    assert reused == []


def test_a_twin_that_is_still_running_does_not_hold_the_copy_back(
    tmp_path: Path,
) -> None:
    barrier = threading.Barrier(2, timeout=5)
    group: Group = {
        **package(tmp_path),
        "checks": [
            {**strict_gate(), "parallel": True},
            {**project_gate(), "parallel": True},
        ],
        "depends_on": [],
    }

    def run(_group: Group, _gate: Gate) -> bool:
        barrier.wait()
        return False

    def same(_group: Group, _strict: Gate, _copy: Gate) -> bool:
        return True

    checks = [(group, gate) for gate in group["checks"]]
    assert gate_schedule.run_checks(checks, run, [group], None, None, same) is False


def logging_compiler(
    base: Path,
    log: Path,
    native: bytes,
    *,
    exit_code: int = 0,
    output: str = "",
) -> Path:
    """A `typescript` package whose launcher logs each run, so two installs match when `native` matches."""
    package = base / "node_modules" / "typescript"
    (package / "bin").mkdir(parents=True)
    launcher = package / "bin" / "tsc"
    launcher.write_text(
        f"#!{sys.executable}\n"
        f"import sys\n"
        f"open({str(log)!r}, 'a').write(sys.argv[0] + '\\n')\n"
        f"sys.stdout.write({output!r})\n"
        f"sys.exit({exit_code})\n"
    )
    launcher.chmod(0o755)
    native_folder = base / "node_modules" / "@typescript" / "native"
    native_folder.mkdir(parents=True)
    (native_folder / "tsc").write_bytes(native)
    return launcher


def executing(runner: ModuleType) -> Callable[..., bool]:
    """A stand-in for a gate run that starts the gate's own command in its folder."""

    def run_command(group: Group, gate: Gate, *_: object) -> bool:
        done = subprocess.run(
            gate["command"], cwd=runner.ROOT / group["path"], check=False
        )
        return done.returncode != 0

    return run_command


def debt_json(gates: dict[str, dict[str, int]]) -> str:
    return json.dumps({"version": 1, "gates": gates})


def raw_command(_group: Group, gate: Gate, *_: object) -> list[str]:
    return gate["command"]


def twin_group(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    *,
    project_native: bytes = b"same",
    exit_code: int = 0,
    output: str = "",
) -> tuple[Group, Path]:
    log = tmp_path / "runs.log"
    managed = logging_compiler(
        tmp_path / "managed", log, b"same", exit_code=exit_code, output=output
    )
    link = tmp_path / "managed" / "bin" / "tsc"
    link.parent.mkdir()
    link.symlink_to(os.path.relpath(managed, link.parent))
    monkeypatch.setenv("PATH", f"{link.parent}{os.pathsep}{os.environ['PATH']}")
    project = logging_compiler(
        tmp_path / "app", log, project_native, exit_code=exit_code, output=output
    )
    bin_link = tmp_path / "app" / "node_modules" / ".bin" / "tsc"
    bin_link.parent.mkdir()
    bin_link.symlink_to(os.path.relpath(project, bin_link.parent))
    group: Group = {
        "path": "app",
        "language": "javascript",
        "depends_on": [],
        "checks": [strict_gate(), project_gate()],
    }
    packages(tmp_path, monkeypatch, dict(group))
    return group, log


@pytest.mark.parametrize(
    ("project_native", "expected_runs"), [(b"same", 1), (b"patched", 2)]
)
def test_run_gates_reuses_the_strict_result_only_for_a_byte_identical_compiler(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    project_native: bytes,
    expected_runs: int,
) -> None:
    group, log = twin_group(tmp_path, monkeypatch, project_native=project_native)
    monkeypatch.setattr(runner, "run_gate", executing(runner))
    assert runner.run_gates([group], 60, None) is False
    assert len(log.read_text().split()) == expected_runs
    reused = "same compiler and flags as types" in capsys.readouterr().out
    assert reused == (expected_runs == 1)


@pytest.mark.parametrize(
    ("debt_text", "expected"),
    [
        (debt_json({"app/lint": {"err": 1}}), True),
        (debt_json({"app/types": {"err": 1}}), False),
        (debt_json({"app/project-types": {"err": 1}}), False),
        ("{bad json", False),
    ],
    ids=["unrelated-gate", "strict-has-debt", "project-has-debt", "corrupt-debt"],
)
def test_same_compiler_refuses_reuse_when_either_gate_has_debt_or_debt_is_invalid(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    debt_text: str,
    expected: bool,
) -> None:
    group = package(tmp_path)
    managed_tsc(tmp_path / "managed", monkeypatch)
    project_tsc(tmp_path / "app")
    (tmp_path / "hard-eng.debt.json").write_text(debt_text)
    assert (
        compiler_twin.same_compiler(tmp_path, group, strict_gate(), project_gate())
        is expected
    )


def test_run_gates_runs_project_types_through_debt_judge_when_project_types_has_stale_debt(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    group, log = twin_group(tmp_path, monkeypatch, exit_code=0)
    (tmp_path / "hard-eng.debt.json").write_text(
        debt_json({"app/project-types": {"app/a.ts(N,N): error TSN: old": 1}})
    )
    monkeypatch.setattr(runner, "prepare_command", raw_command)
    assert runner.run_gates([group], 60, None) is True
    assert len(log.read_text().split()) == 2
    assert "recorded lines are fixed" in capsys.readouterr().out
    assert runner.FAILED_GATES == ["app/project-types"]


def test_run_gates_runs_project_types_through_debt_judge_when_types_passes_only_via_debt(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    group, log = twin_group(
        tmp_path,
        monkeypatch,
        exit_code=1,
        output="app/a.ts(1,1): error TS1234: bad\n",
    )
    (tmp_path / "hard-eng.debt.json").write_text(
        debt_json({"app/types": {"app/a.ts(N,N): error TSN: bad": 1}})
    )
    monkeypatch.setattr(runner, "prepare_command", raw_command)
    assert runner.run_gates([group], 60, None) is True
    assert len(log.read_text().split()) == 2
    assert runner.FAILED_GATES == ["app/project-types"]


@pytest.mark.parametrize("related", [None, "main"], ids=["full", "related"])
def test_run_gates_records_reused_failure_in_failed_gates(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    related: str | None,
) -> None:
    group, log = twin_group(
        tmp_path,
        monkeypatch,
        exit_code=1,
        output="app/a.ts(1,1): error TS1234: bad\n",
    )
    monkeypatch.setattr(runner, "prepare_command", raw_command)
    assert runner.run_gates([group], 60, related) is True
    assert len(log.read_text().split()) == 1
    assert "FAIL project-types (same compiler and flags as types" in (
        capsys.readouterr().out
    )
    suffix = "@related" if related else ""
    assert runner.FAILED_GATES == [f"app/types{suffix}", f"app/project-types{suffix}"]
