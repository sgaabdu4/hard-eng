"""Check runner controls and diagnostics (#1135 items 1, 16-signal, 17, 22)."""

import io
import json
import signal
import subprocess
import sys
import threading
from pathlib import Path
from types import ModuleType

import gate_config
import process_group
import pytest
import reports
import shipping
from conftest import commit, configure, copy_product_docs, gate, git, hook_files


def _no_requirements(*_arguments: object) -> None:
    return None


def test_full_check_skips_passed_branch_shortcut_and_proven_elsewhere(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """#1135 item 1: check --full ignores both passed_branch_point and proven_elsewhere."""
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

    def passed_head(_root: Path) -> str:
        return head

    def already_proven(*_args: object, **_kwargs: object) -> bool:
        return True

    monkeypatch.setattr(shipping, "passed_branch_point", passed_head)
    monkeypatch.setattr(runner, "proven_elsewhere", already_proven)
    assert runner.check(plan_stage="Complete", full=True) == 0
    out = capsys.readouterr().out
    assert "PASS runs" in out
    assert "ran-pkg" in out
    assert "ready for ship" in out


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


def test_stopped_note_explains_signal_exit_codes_without_hiding_scanner_judgement(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """#1135 item 16 signal part: decode signal exit codes (e.g. 144) without skipping scanner checks when unstopped."""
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


def test_check_gate_runs_only_named_gate_with_lockfiles_and_refuses_unknown(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """#1135 item 17: check --gate runs only the named gate + prerequisite lockfiles and refuses unknown names."""
    hooks = tmp_path / ".hooks"
    hooks.mkdir()
    for source in hook_files():
        (hooks / source.name).write_bytes(source.read_bytes())
    copy_product_docs(tmp_path)
    (tmp_path / ".gitignore").write_text("__pycache__/\n")
    (tmp_path / "pkg").mkdir()
    (tmp_path / "pkg/source.py").write_text("value = 1\n")
    cli_config: dict[str, object] = {
        "packages": [],
        "shared": [
            gate("install", "print('ran-install')", role="lockfiles"),
            gate("lint", "print('ran-lint')", role="lint"),
            gate("types", "print('ran-types')", role="types"),
        ],
    }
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
    assert "ran-install" in cli.stdout
    assert "ran-types" in cli.stdout
    assert "ran-lint" not in cli.stdout
    assert not process_group.state_path(tmp_path, process_group.PASSED_FILE).exists()

    config: dict[str, object] = {
        "packages": [
            {
                "path": ".",
                "checks": [
                    gate("install", "print('ran-install')", role="lockfiles"),
                    gate("lint", "print('ran-lint')", role="lint"),
                    gate("types", "print('ran-types')", role="types"),
                ],
                "depends_on": [],
            },
            {
                "path": "pkg",
                "checks": [
                    gate("types", "print('ran-pkg-types')", role="types"),
                    gate("lint", "print('ran-pkg-lint')", role="lint"),
                ],
                "depends_on": [],
            },
        ],
        "shared": [],
    }
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    monkeypatch.setattr(gate_config, "validate_required_checks", _no_requirements)

    assert runner.check(gates=("pkg/types",), verify_plan=False) == 0
    out = capsys.readouterr().out
    assert "ran-install" in out
    assert "ran-pkg-types" in out
    assert "ran-pkg-lint" not in out
    assert "ran-types" not in out

    with pytest.raises(ValueError, match="Unknown gate: missing-gate"):
        runner.check(gates=("missing-gate",))


def test_failed_gate_prints_exact_rerun_command(
    runner: ModuleType,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """#1135 item 17: failing gates print the exact check --gate rerun command on both exit and exception."""
    failing = gate("types", "raise SystemExit(1)", role="types")
    configure(tmp_path, [failing])
    assert runner.check(base="HEAD") == 1
    out = capsys.readouterr().out
    assert "FAIL types" in out
    assert "python3 .hooks/hard-eng.py check --gate ./types --base HEAD" in out

    bad = {"name": "broken", "command": ["/nonexistent-hard-eng-tool-xyz"]}
    group = {"path": "pkg", "checks": [bad]}
    assert runner.run_gate(group, bad, 30, threading.Lock(), [group]) is True
    out = capsys.readouterr().out
    assert "FAIL broken" in out
    assert "python3 .hooks/hard-eng.py check --gate pkg/broken" in out


def test_ci_failure_prints_repro_command_base_sha_and_rules_matching_local_full(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """#1135 item 22: CI failure prints resolved base SHA, rule set, and exact local --full command that reproduces it."""
    (tmp_path / "app.py").write_text("x = 1\n")
    configure(tmp_path, [gate("ok", "print('ok')")])
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    base = commit(tmp_path, "baseline")
    (tmp_path / "app.py").write_text("# first line\n# second line\nx = 1\n")
    commit(tmp_path, "add multiline comment")

    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    assert runner.check(base=base, verify_plan=False) == 1
    ci_captured = capsys.readouterr()
    assert base in ci_captured.out
    assert "rules=full" in ci_captured.out
    assert "HE-COMMENT-LINES" in ci_captured.out
    assert f"python3 .hooks/hard-eng.py check --base {base} --full" in ci_captured.out

    monkeypatch.delenv("GITHUB_ACTIONS")
    assert runner.check(base=base, full=True, verify_plan=False) == 1
    local_captured = capsys.readouterr()
    assert "Hard Eng CI repro:" not in local_captured.out
    assert ci_captured.err == local_captured.err
