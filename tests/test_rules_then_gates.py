"""#1074: rule findings wait until the gates have run, so one check shows both."""

from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import pytest
from conftest import configure, gate

NEW_FAULT = "print('late.py:1:1: F1 a new fault'); raise SystemExit(1)"


def test_the_full_check_runs_the_gates_when_rule_findings_exist(
    runner: ModuleType, tmp_path: Path, capfd: pytest.CaptureFixture[str]
) -> None:
    configure(tmp_path, [gate("lint", NEW_FAULT, role="lint")])
    (tmp_path / "old.py").write_text("value = 1  # TODO old\n")
    assert runner.check(quick=False) == 1
    shown = capfd.readouterr()
    assert "late.py:1:1: F1 a new fault" in shown.out
    assert "old.py:1 holds a TODO marker" in shown.err


def failed_ui_evidence(
    runner: ModuleType, root: Path, monkeypatch: pytest.MonkeyPatch, code: str
) -> int:
    import local_ui_proof
    from conftest import commit, git

    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    monkeypatch.delenv("CI", raising=False)
    marks = root.parent / f"{root.name}-gates.txt"
    mark = f"import pathlib; pathlib.Path({str(marks)!r}).open('a').write('ran\\n')"
    configure(root, [gate("lint", f"{mark}; {code}", role="lint")])
    git(root, "config", "user.name", "Fixture")
    git(root, "config", "user.email", "fixture@example.invalid")
    commit(root, "fixture")

    def no_capture(*_arguments: object) -> str:
        return "capture the changed screen"

    monkeypatch.setattr(local_ui_proof, "local_ui_proof_problem", no_capture)
    result = runner.check(plan_stage="Complete")
    assert marks.read_text() == "ran\n"
    assert not (root / ".git/hard-eng-passed").exists()
    return result


def test_a_failed_ui_evidence_step_still_runs_the_gates_and_lists_both(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
) -> None:
    assert failed_ui_evidence(runner, tmp_path, monkeypatch, NEW_FAULT) == 1
    shown = capfd.readouterr()
    assert "late.py:1:1: F1 a new fault" in shown.out
    assert "UI evidence: capture the changed screen" in shown.err


def test_a_failed_ui_evidence_step_alone_fails_the_check_after_the_gates(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
) -> None:
    assert failed_ui_evidence(runner, tmp_path, monkeypatch, "pass") == 1
    shown = capfd.readouterr()
    assert "PASS lint" in shown.out
    assert "UI evidence: capture the changed screen" in shown.err


def test_a_failed_ui_evidence_step_is_listed_beside_rule_findings(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
) -> None:
    (tmp_path / "old.py").write_text("value = 1  # TODO old\n")
    assert failed_ui_evidence(runner, tmp_path, monkeypatch, "pass") == 1
    shown = capfd.readouterr().err
    assert "old.py:1 holds a TODO marker" in shown
    assert "UI evidence: capture the changed screen" in shown


def test_a_text_wall_refusal_waits_for_the_gates_beside_a_failed_ui_evidence_step(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
) -> None:
    import comments

    def wall(*_arguments: object) -> None:
        raise ValueError("old.py:1 holds a text wall")

    monkeypatch.setattr(comments, "text_walls_check", wall)
    (tmp_path / "old.py").write_text("value = 1\n")
    assert failed_ui_evidence(runner, tmp_path, monkeypatch, "pass") == 1
    shown = capfd.readouterr().err
    assert "old.py:1 holds a text wall" in shown
    assert "UI evidence: capture the changed screen" in shown


def test_an_instruction_refusal_and_a_text_wall_refusal_are_both_listed(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
) -> None:
    import comments

    def refuse(text: str) -> Callable[..., None]:
        def check(*_arguments: object) -> None:
            raise ValueError(text)

        return check

    monkeypatch.setattr(
        comments, "instruction_lint", refuse("AGENTS.md:1 asks for steps")
    )
    monkeypatch.setattr(
        comments, "text_walls_check", refuse("old.py:1 holds a text wall")
    )
    (tmp_path / "old.py").write_text("value = 1\n")
    assert failed_ui_evidence(runner, tmp_path, monkeypatch, "pass") == 1
    shown = capfd.readouterr().err
    assert "AGENTS.md:1 asks for steps" in shown
    assert "old.py:1 holds a text wall" in shown


def test_a_whole_project_finding_and_a_text_wall_refusal_are_both_listed(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
) -> None:
    import comments

    def wall(*_arguments: object) -> None:
        raise ValueError("old.py:1 holds a text wall")

    monkeypatch.setattr(comments, "text_walls_check", wall)
    (tmp_path / "old.py").write_text("value = 1  # TODO old\n")
    assert failed_ui_evidence(runner, tmp_path, monkeypatch, "pass") == 1
    shown = capfd.readouterr().err
    assert "old.py:1 holds a TODO marker" in shown
    assert "old.py:1 holds a text wall" in shown


def test_a_gate_configuration_that_does_not_load_still_stops_first(
    runner: ModuleType, tmp_path: Path
) -> None:
    (tmp_path / "hard-eng.gates.json").write_text("{")
    (tmp_path / "old.py").write_text("value = 1  # TODO old\n")
    with pytest.raises(ValueError, match="hard-eng.gates.json"):
        runner.check(quick=False)
