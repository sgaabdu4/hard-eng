"""Check runner controls and diagnostics (#1135 items 1, 16-signal, 17, 22)."""

import io
import json
import signal
import subprocess
import sys
import threading
from pathlib import Path
from types import ModuleType
from typing import cast

import debt
import gate_config
import process_group
import pytest
import reports
import shipping
from conftest import commit, configure, copy_product_docs, gate, git, hook_files
from gate_config import Gate, Group


def _no_requirements(*_arguments: object) -> None:
    return None


def _always_true(*_args: object, **_kwargs: object) -> bool:
    return True


def _always_false(*_args: object, **_kwargs: object) -> bool:
    return False


def _semgrep_scanner(*_args: object) -> str:
    return "semgrep"


def test_full_check_skips_passed_branch_shortcut_and_proven_elsewhere(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """#1135 item 1: check --full ignores passed_branch_point and remote shortcuts while keeping update debt audits."""
    (tmp_path / "pkg").mkdir()
    (tmp_path / "pkg/source.py").write_text("value = 1\n")
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": [
                    {
                        "path": "pkg",
                        "checks": [gate("runs", "print('ran-pkg')")],
                        "depends_on": [],
                    }
                ],
                "shared": [],
            }
        )
    )
    monkeypatch.setattr(gate_config, "validate_required_checks", _no_requirements)
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    head = commit(tmp_path, "clean base")

    import ci_usage
    import update

    def passed_head(_root: Path) -> str:
        return head

    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    monkeypatch.setattr(shipping, "passed_branch_point", passed_head)
    monkeypatch.setattr(ci_usage, "reused_check", _always_true)
    assert runner.check(plan_stage="Complete", full=True) == 0
    out = capsys.readouterr().out
    assert "PASS runs" in out
    assert "ran-pkg" in out
    assert "ready for ship" in out

    (tmp_path / "pkg/source.py").write_text("value = 2\n")
    for reused, scaffold in (
        (_always_true, _always_false),
        (_always_false, _always_true),
    ):
        monkeypatch.setattr(ci_usage, "reused_check", reused)
        monkeypatch.setattr(update, "check_scaffold_update", scaffold)
        assert runner.check(base=head, verify_plan=False, full=False) == 0
        assert "ran-pkg" not in capsys.readouterr().out
        assert runner.check(base=head, verify_plan=False, full=True) == 0
        assert "ran-pkg" in capsys.readouterr().out

    import debt_change
    import release_history

    def forbid_judged(*_args: object) -> bool:
        raise AssertionError("quick check must not call judged_update")

    monkeypatch.setattr(release_history, "update_candidate", forbid_judged)
    monkeypatch.setattr(debt_change, "judged_update", forbid_judged)
    assert runner.proven_elsewhere(head, quick=True) is True

    def direct_candidate(_root: Path, ref: str) -> tuple[str, bool]:
        return ref, False

    monkeypatch.setattr(release_history, "update_candidate", direct_candidate)
    monkeypatch.setattr(debt_change, "judged_update", _always_true)
    audited: list[str | None] = []

    def fake_adopt(*, judged: str | None = None, **_kwargs: object) -> int:
        audited.append(judged)
        raise ValueError("stale recorded finding")

    monkeypatch.setattr(runner, "adopt", fake_adopt)
    with pytest.raises(ValueError, match="stale recorded finding"):
        runner.check(base=head, verify_plan=False, full=True)
    assert audited == [head]


def test_zero_gates_prints_zero_gates_ran_and_records_no_pass(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """#1135 item 1: a run selecting 0 gates prints '0 gates ran', never a pass line, and writes no pass record."""
    (tmp_path / "pkg").mkdir()
    (tmp_path / "pkg/source.py").write_text("value = 1\n")
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": [
                    {
                        "path": "pkg",
                        "checks": [gate("lint", "print('lint')", role="lint")],
                        "depends_on": [],
                    }
                ],
                "shared": [],
            }
        )
    )
    monkeypatch.setattr(gate_config, "validate_required_checks", _no_requirements)
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    commit(tmp_path, "baseline")

    assert (
        runner.check(base="HEAD", plan_stage="Complete", quick=True, static=True) == 0
    )
    out = capsys.readouterr().out
    assert "0 gates ran" in out
    assert "static checks passed" not in out
    assert "ready for ship" not in out

    assert runner.check(base="HEAD", plan_stage="Complete") == 0
    out = capsys.readouterr().out
    assert "0 gates ran" in out
    assert "ready for ship" not in out
    assert not process_group.state_path(tmp_path, process_group.PASSED_FILE).exists()


def test_adopt_loads_its_gates_with_the_base_it_knows(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    """#1455: an adopt that judges an update scans the history from its base; a plain adopt knows no base; every adopt loads every group."""
    import debt_change
    import tool_setup

    loaded: list[tuple[str | None, object]] = []

    def stop(_root: Path, base: str | None = None, **options: object) -> list[Group]:
        loaded.append((base, options.get("all_groups")))
        raise LookupError("gates loaded")

    def same(_root: Path, base: str) -> str:
        return base

    monkeypatch.setattr(tool_setup, "ensure_python_runtime", _no_requirements)
    monkeypatch.setattr(debt_change, "resolved_update_base", same)
    monkeypatch.setattr(gate_config, "load_groups", stop)
    for judged in ("update-base", None):
        with pytest.raises(LookupError, match="gates loaded"):
            runner.adopt(judged=judged)
    assert loaded == [("update-base", True), (None, True)]


def test_stopped_note_explains_signal_exit_codes_without_hiding_scanner_judgement(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """#1135 item 16 signal part: decode signal exit codes (e.g. 144) and keep both log error and signal note."""
    process_group.STOPPED.clear()
    process_group.STOP_SIGNAL.clear()

    sig16 = signal.Signals(16).name
    note_144 = process_group.stopped_note(144)
    assert sig16 in note_144 and "signal 16" in note_144 and "144" in note_144

    note_137 = process_group.stopped_note(137)
    assert "SIGKILL" in note_137 and "signal 9" in note_137

    note_neg = process_group.stopped_note(-signal.SIGTERM)
    assert "SIGTERM" in note_neg and f"signal {int(signal.SIGTERM)}" in note_neg

    assert process_group.stopped_note(0) == ""
    assert process_group.stopped_note(1) == ""
    assert process_group.stopped_note(128) == ""

    judged: list[str] = []

    def record_scanner(scanner: str | None, _log: object) -> None:
        judged.append(str(scanner))

    monkeypatch.setattr(reports, "validate_scanner_log", record_scanner)
    process_group.judge_scanner_log("semgrep", io.StringIO(""), 144)
    process_group.judge_scanner_log("semgrep", io.StringIO(""), -signal.SIGKILL)
    assert judged == ["semgrep", "semgrep"]

    def missing_summary(_scanner: str | None, _log: object) -> None:
        raise ValueError("Semgrep printed no scan summary")

    monkeypatch.setattr(reports, "validate_scanner_log", missing_summary)
    monkeypatch.setattr(runner, "gate_scanner", _semgrep_scanner)
    scan_gate = gate(
        "security",
        "raise SystemExit(144)",
        role="security",
        report={"type": "semgrep", "path": "coverage/semgrep.json"},
    )
    group = {"path": ".", "checks": [scan_gate]}
    assert runner.run_gate(group, scan_gate, 30, threading.Lock(), [group]) is True
    out = capsys.readouterr().out
    assert "printed no scan summary" in out
    assert sig16 in out and "signal 16" in out
    assert "Rerun: python3 .hooks/hard-eng.py check --gate ./security" in out


def test_check_gate_runs_only_named_gate_with_lockfiles_and_refuses_unknown(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """#1135 item 17: check --gate selects one gate from validated config, keeps needed lockfiles, never saves incomplete installs, and refuses unknown or ambiguous names."""
    hooks = tmp_path / ".hooks"
    hooks.mkdir()
    for source in hook_files():
        (hooks / source.name).write_bytes(source.read_bytes())
    copy_product_docs(tmp_path)
    (tmp_path / ".gitignore").write_text("__pycache__/\n")
    (tmp_path / "pkg").mkdir()
    (tmp_path / "pkg/source.py").write_text("value = 1\n")
    shared_gates: list[Gate] = [
        cast(Gate, gate("install", "print('ran-install')", role="lockfiles")),
        cast(Gate, gate("codegen", "print('ran-codegen')", role="generated")),
        cast(Gate, gate("lint", "print('ran-lint')", role="lint")),
        cast(Gate, gate("types", "print('ran-types')", role="types")),
    ]
    cli_config: dict[str, object] = {"packages": [], "shared": shared_gates}
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(cli_config))
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    commit(tmp_path, "baseline")

    cli = subprocess.run(
        [
            sys.executable,
            str(hooks / "hard-eng.py"),
            "check",
            "--gate",
            "types",
            "--base",
            "HEAD",
        ],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        check=False,
    )
    assert cli.returncode == 0, cli.stderr
    assert "ran-install" in cli.stdout and "ran-codegen" in cli.stdout
    assert "ran-types" in cli.stdout and "ran-lint" not in cli.stdout

    (tmp_path / "api").mkdir()
    (tmp_path / "package.json").write_text('{"name":"root"}\n')
    config: dict[str, object] = {
        "packages": [
            {
                "path": ".",
                "language": "python",
                "performance_exception": "fixture",
                "checks": [
                    gate("install", "print('ran-root-install')", role="lockfiles"),
                    gate("codegen", "print('ran-root-codegen')", role="generated"),
                    gate("lint", "print('ran-root-lint')", role="lint"),
                    gate("types", "print('ran-root-types')"),
                ],
                "depends_on": [],
            },
            {
                "path": ".",
                "language": "javascript",
                "performance_exception": "fixture",
                "checks": [
                    gate("types", "print('ran-js-types')"),
                ],
                "depends_on": [],
            },
            {
                "path": "pkg",
                "language": "python",
                "performance_exception": "fixture",
                "checks": [
                    {
                        "name": "pkg-install",
                        "role": "lockfiles",
                        "command": [sys.executable, "-c", "print('ran-pkg-install')"],
                    },
                    gate("types", "print('ran-pkg-types')"),
                    gate("lint", "print('ran-pkg-lint')", role="lint"),
                ],
                "depends_on": [],
            },
            {
                "path": "api",
                "language": "python",
                "performance_exception": "fixture",
                "checks": [
                    {
                        "name": "api-install",
                        "role": "lockfiles",
                        "command": [sys.executable, "-c", "print('ran-api-install')"],
                    },
                ],
                "depends_on": [],
            },
        ],
        "shared": [
            {
                "name": "docs",
                "command": [sys.executable, "-c", "print('ran-docs')"],
            },
            {
                "name": "unrelated-shared",
                "command": ["sh", "-c", "echo ran-unrelated"],
            },
        ],
    }
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    monkeypatch.setattr(gate_config, "validate_required_checks", _no_requirements)
    monkeypatch.setattr(gate_config, "require_roles", _no_requirements)
    monkeypatch.setattr("tool_setup.require_role_tool", _no_requirements)

    assert runner.check(base="HEAD", gate="pkg/types", verify_plan=False) == 0
    out = capsys.readouterr().out
    assert "ran-root-install" in out and "ran-pkg-install" in out
    assert "ran-pkg-types" in out and "ran-root-codegen" not in out
    assert "ran-pkg-lint" not in out and "ran-root-types" not in out
    assert not process_group.state_path(tmp_path, process_group.PASSED_FILE).exists()
    assert not process_group.state_path(tmp_path, process_group.INSTALLED_FILE).exists()

    assert runner.check(base="HEAD", gate="docs", verify_plan=False) == 0
    out = capsys.readouterr().out
    assert "ran-root-install" in out and "ran-docs" in out
    assert "ran-api-install" not in out and "ran-root-codegen" not in out

    assert runner.check(base="HEAD", gate="unrelated-shared", verify_plan=False) == 0
    out = capsys.readouterr().out
    assert "ran-unrelated" in out and "ran-root-install" not in out
    assert "ran-root-codegen" not in out

    assert runner.check(base="HEAD", gate="install", verify_plan=False) == 0
    out = capsys.readouterr().out
    assert "ran-root-install" in out and "ran-root-codegen" not in out

    with pytest.raises(ValueError, match=r"python:\./types.*javascript:\./types"):
        runner.check(base="HEAD", gate="./types", verify_plan=False)

    assert runner.check(base="HEAD", gate="javascript:./types", verify_plan=False) == 0
    assert "ran-js-types" in capsys.readouterr().out

    with pytest.raises(ValueError, match="Unknown gate: missing-gate"):
        runner.check(base="HEAD", gate="missing-gate", verify_plan=False)


def test_check_gate_preserves_base_for_secrets_history(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """#1135 item 17: check --base HEAD --gate ./secrets-history keeps the requested base commit range."""
    history_config: dict[str, object] = {
        "packages": [],
        "shared": [
            {
                "name": "secrets-history",
                "role": "secrets-history",
                "command": [
                    "gitleaks",
                    "git",
                    ".",
                    "--redact=100",
                    "--no-banner",
                    "--log-opts=--all",
                    "--report-format",
                    "sarif",
                    "--report-path",
                    "coverage/gitleaks-history.sarif",
                ],
                "report": {
                    "type": "gitleaks",
                    "path": "coverage/gitleaks-history.sarif",
                },
            }
        ],
    }
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(history_config))
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    head = commit(tmp_path, "baseline")
    seen_history_cmd: list[list[str]] = []

    def capture_run_gates(groups: list[Group], *_args: object) -> bool | None:
        for group in groups:
            for item in group["checks"]:
                if item["name"] == "secrets-history":
                    seen_history_cmd.append(list(item["command"]))
        return False

    monkeypatch.setattr(gate_config, "validate_required_checks", _no_requirements)
    monkeypatch.setattr(runner, "provision_tools", _no_requirements)
    monkeypatch.setattr(runner, "judge_settings", _no_requirements)
    monkeypatch.setattr(runner, "run_gates", capture_run_gates)
    assert runner.check(base="HEAD", gate="./secrets-history", verify_plan=False) == 0
    import gitleaks_scan

    [loaded] = seen_history_cmd
    assert "--log-opts=HEAD..HEAD" in loaded
    assert f"--log-opts={head}..HEAD" in gitleaks_scan.history_range(
        "secrets-history", loaded, tmp_path
    )


def test_check_gate_keeps_nested_dart_lockfiles_and_invalidates_failed_install(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Nested Dart lockfiles stay for analysis (not format), workspace/shared selectors stay distinct, uv workspace shared gates keep root sync, and failed targeted codegen invalidates even stale-at-start install marks."""
    root_dart: Group = {
        "path": ".",
        "language": "dart",
        "checks": [
            cast(Gate, gate("pub", "pass", role="lockfiles")),
            cast(Gate, gate("format", "pass", role="format")),
            cast(Gate, gate("freshness", "pass", role="freshness")),
            cast(Gate, gate("tests", "pass", role="tests")),
            cast(Gate, gate("performance", "pass", role="performance")),
            cast(Gate, gate("types-lint", "pass", role="types")),
        ],
    }
    child_dart: Group = {
        "path": "packages/core",
        "language": "dart",
        "checks": [
            cast(Gate, gate("pub", "pass", role="lockfiles")),
            cast(Gate, gate("tests", "pass", role="tests")),
        ],
    }
    assert [
        (g["path"], [c["name"] for c in g["checks"]])
        for g in process_group.select_gate([root_dart, child_dart], "./types-lint")
    ] == [(".", ["pub", "types-lint"]), ("packages/core", ["pub"])]
    for root_only in ("./format", "./freshness", "./tests", "./performance"):
        assert [
            (g["path"], [c["name"] for c in g["checks"]])
            for g in process_group.select_gate([root_dart, child_dart], root_only)
        ] == [(".", ["pub", root_only.removeprefix("./")])]

    dep_groups: list[Group] = [
        {
            "path": ".",
            "language": "javascript",
            "depends_on": [],
            "checks": [
                cast(Gate, gate("install", "pass", role="lockfiles")),
                cast(Gate, gate("codegen", "pass", role="generated")),
            ],
        },
        {
            "path": "packages/client",
            "language": "javascript",
            "depends_on": ["."],
            "checks": [],
        },
        {
            "path": "packages/client",
            "language": "python",
            "depends_on": [],
            "checks": [],
        },
        {
            "path": "packages/web",
            "language": "javascript",
            "depends_on": ["packages/client"],
            "checks": [
                cast(Gate, gate("types", "pass", role="types")),
            ],
        },
    ]
    assert [
        (g["path"], [c["name"] for c in g["checks"]])
        for g in process_group.select_gate(dep_groups, "packages/web/types")
    ] == [(".", ["install", "codegen"]), ("packages/web", ["types"])]

    ws_groups: list[Group] = [
        {
            "path": ".",
            "depends_on": [],
            "checks": [
                {
                    "name": "sync",
                    "role": "lockfiles",
                    "command": ["uv", "sync", "--all-packages"],
                },
                {"name": "vulnerabilities", "command": ["osv-scanner"]},
            ],
        },
        {"path": "packages/docs", "language": "python", "checks": []},
        {
            "path": "packages/standalone",
            "language": "python",
            "checks": [
                {"name": "docs-sync", "role": "lockfiles", "command": ["uv", "sync"]}
            ],
        },
        {
            "path": "packages/api",
            "language": "python",
            "checks": [
                {"name": "api-sync", "role": "lockfiles", "command": ["uv", "sync"]}
            ],
        },
        {
            "path": ".",
            "checks": [
                {"name": "vulnerabilities", "command": ["osv-scanner"]},
                {
                    "name": "docs",
                    "command": ["uv", "run", "--project", "./packages/docs", "mkdocs"],
                },
                {
                    "name": "standalone-docs",
                    "command": [
                        "uv",
                        "--quiet",
                        "run",
                        "--project",
                        "./packages/standalone",
                        "mkdocs",
                    ],
                },
                {
                    "name": "sphinx",
                    "command": [
                        "uv",
                        "run",
                        "--no-sync",
                        "sphinx-build",
                        "-C",
                        "packages/standalone",
                        "out",
                    ],
                },
            ],
        },
    ]
    with pytest.raises(
        ValueError, match=r"workspace:\./vulnerabilities.*shared:\./vulnerabilities"
    ):
        process_group.select_gate(ws_groups, "./vulnerabilities")
    assert [
        (g["path"], [c["name"] for c in g["checks"]])
        for g in process_group.select_gate(ws_groups, "docs")
    ] == [(".", ["sync"]), (".", ["docs"])]
    assert [
        (g["path"], [c["name"] for c in g["checks"]])
        for g in process_group.select_gate(ws_groups, "standalone-docs")
    ] == [("packages/standalone", ["docs-sync"]), (".", ["standalone-docs"])]
    assert [
        (g["path"], [c["name"] for c in g["checks"]])
        for g in process_group.select_gate(ws_groups, "sphinx")
    ] == [(".", ["sync"]), (".", ["sphinx"])]

    configure(
        tmp_path,
        [
            gate(
                "install",
                "import pathlib; pathlib.Path('.venv').mkdir(exist_ok=True)",
                role="lockfiles",
            ),
            gate(
                "codegen",
                "import os, pathlib, sys; pathlib.Path('gen.out').write_text('x'); sys.exit(os.path.exists('bad'))",
                role="generated",
            ),
            gate("lint", "print('lint')", role="lint"),
        ],
    )
    assert runner.check(quick=True) == 0
    installed_file = process_group.state_path(tmp_path, process_group.INSTALLED_FILE)
    assert json.loads(installed_file.read_text())
    (tmp_path / "gen.out").unlink()
    monkeypatch.setattr(gate_config, "validate_required_checks", _no_requirements)
    assert runner.check(base="HEAD", gate="lint", verify_plan=False) == 0
    assert (tmp_path / "gen.out").exists()
    (tmp_path / ".venv").rmdir()
    (tmp_path / "gen.out").unlink()
    assert runner.check(base="HEAD", gate="install", verify_plan=False) == 0
    assert json.loads(installed_file.read_text()) == {}
    assert runner.check(quick=True) == 0
    assert (tmp_path / "gen.out").exists()
    (tmp_path / ".venv").rmdir()
    (tmp_path / "bad").touch()
    assert runner.check(base="HEAD", gate="codegen", verify_plan=False) == 1
    assert json.loads(installed_file.read_text()) == {}


def test_failed_gate_prints_exact_rerun_command(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """#1135 item 17: failing gates print quoted rerun commands on exit, exception, debt failure, and shard/merge scope."""
    failing = gate("types", "raise SystemExit(1)", role="types")
    configure(tmp_path, [failing])
    monkeypatch.delitem(sys.modules, "failed_gates", raising=False)
    assert runner.check(base="HEAD") == 1
    assert "failed_gates" not in sys.modules
    out = capsys.readouterr().out
    assert "FAIL types" in out
    assert "python3 .hooks/hard-eng.py check --gate ./types --base HEAD" in out

    bad = {"name": "broken", "command": ["/nonexistent-hard-eng-tool-xyz"]}
    spaced = {"path": "apps/Admin Console", "checks": [bad]}
    assert runner.run_gate(spaced, bad, 30, threading.Lock(), [spaced]) is True
    out = capsys.readouterr().out
    assert "FAIL broken" in out
    assert "python3 .hooks/hard-eng.py check --gate 'apps/Admin Console/broken'" in out

    passing = gate("debt-check", "pass")
    debt_group = {"path": ".", "checks": [passing]}
    monkeypatch.setattr(debt, "judge", _always_true)
    assert (
        runner.run_gate(debt_group, passing, 30, threading.Lock(), [debt_group]) is True
    )
    out = capsys.readouterr().out
    assert "Rerun: python3 .hooks/hard-eng.py check --gate ./debt-check" in out

    merge_note = process_group.rerun_note(
        {"path": "pkg", "checks": []},
        {"name": "tests", "command": ["pytest"], "part": "merge"},
        "abc123",
    )
    assert (
        "python3 .hooks/hard-eng.py check --gate pkg/tests --shard merge --base abc123"
        "  # requires downloaded shard artifacts under coverage/shards/" in merge_note
    )
    shard_note = process_group.rerun_note(
        {"path": "pkg", "checks": []},
        {"name": "tests", "command": ["pytest"], "part": "2"},
        "abc123",
    )
    assert (
        "python3 .hooks/hard-eng.py check --gate pkg/tests --shard 2 --base abc123"
        in shard_note
    )

    from gate_schedule import STATIC_RUN

    preview_gate = cast(Gate, gate("dead-code-preview", "raise SystemExit(1)"))
    preview_group: Group = {
        "path": ".",
        "language": "javascript",
        "checks": [preview_gate],
    }
    STATIC_RUN.preview.on = True
    try:
        assert (
            runner.run_gate(
                preview_group, preview_gate, 30, threading.Lock(), [preview_group]
            )
            is True
        )
    finally:
        STATIC_RUN.preview.on = False
    assert (
        "Rerun: python3 .hooks/hard-eng.py check --static --gate ./dead-code"
        in capsys.readouterr().out
    )

    collision_groups: list[Group] = [
        {
            "path": ".",
            "language": "python",
            "checks": [cast(Gate, gate("types", "pass"))],
        },
        {
            "path": ".",
            "language": "javascript",
            "checks": [cast(Gate, gate("types", "pass"))],
        },
    ]
    assert (
        "python3 .hooks/hard-eng.py check --gate python:./types"
        in process_group.rerun_note(
            collision_groups[0],
            collision_groups[0]["checks"][0],
            groups=collision_groups,
        )
    )


def test_ci_failure_prints_repro_command_base_sha_and_rules_matching_local_full(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """#1135 item 22: CI failure prints resolved base SHA, rule set, and exact local --full command on both deferred and raised failures."""
    (tmp_path / "app.py").write_text("x = 1\n")
    configure(tmp_path, [gate("ok", "print('ok')")])
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    base = commit(tmp_path, "baseline")
    (tmp_path / "app.py").write_text("# first line\n# second line\nx = 1\n")
    commit(tmp_path, "add multiline comment")

    with monkeypatch.context() as ci_patch:
        ci_patch.setenv("GITHUB_ACTIONS", "true")
        assert runner.check(base=base, verify_plan=False) == 1
        ci_captured = capsys.readouterr()
        assert base in ci_captured.out
        assert "rules=full" in ci_captured.out
        assert "HE-COMMENT-LINES" in ci_captured.out
        assert (
            f"python3 .hooks/hard-eng.py check --base {base} --full" in ci_captured.out
        )

        def fail_settings(*_args: object) -> None:
            raise ValueError("HE-NO-SWITCH-OFF: stale .gitleaksignore entry")

        ci_patch.setattr(runner, "judge_settings", fail_settings)
        with pytest.raises(ValueError, match="stale .gitleaksignore"):
            runner.check(base=base, verify_plan=False)
        raised_out = capsys.readouterr().out
        assert (
            f"Hard Eng CI repro: base={base}; rules=full (HE-NO-SWITCH-OFF);"
            in raised_out
        )
        assert f"python3 .hooks/hard-eng.py check --base {base} --full" in raised_out

        saved_config = (tmp_path / "hard-eng.gates.json").read_text()
        (tmp_path / "hard-eng.gates.json").write_text("{invalid json")
        with pytest.raises(ValueError):
            runner.check(base=base, verify_plan=False)
        parse_out = capsys.readouterr().out
        assert f"Hard Eng CI repro: base={base}; rules=full;" in parse_out
        assert f"python3 .hooks/hard-eng.py check --base {base} --full" in parse_out
        (tmp_path / "hard-eng.gates.json").write_text(saved_config)

    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    assert runner.check(base=base, full=True, verify_plan=False) == 1
    local_captured = capsys.readouterr()
    assert "Hard Eng CI repro:" not in local_captured.out
    assert ci_captured.err == local_captured.err
