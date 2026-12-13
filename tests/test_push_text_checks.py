"""Prove the push of a project that leaves its full check to CI still judges the plan and the changed lines."""

from argparse import Namespace
from pathlib import Path
from types import ModuleType
from unittest.mock import Mock

import push_text
import pytest
from conftest import commit, git

TEXT_STEP_FAILED = "Hard Eng: a pre-push check failed, not the commit secret scan:"


def work_branch(root: Path, plan: str, source: str, script: str = "") -> None:
    git(root, "branch", "-M", "main")
    (root / "a.py").write_text("".join(f"line {n}\n" for n in range(30)))
    commit(root, "base")
    git(root, "switch", "-qc", "work")
    (root / "a.py").write_text(source)
    (root / "PLAN.md").write_text(plan)
    if script:
        (root / "b.js").write_text(script)
    commit(root, "work")


def push_check(
    runner: ModuleType,
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    base: str = "main",
    target: str | None = None,
) -> int:
    scan = Mock(return_value=0)
    gates = Mock(side_effect=AssertionError("no gate of the full check may run"))
    monkeypatch.setattr(runner, "ROOT", root)
    monkeypatch.setattr("gitleaks_scan.commit_secret_scan", scan)
    monkeypatch.setattr(runner, "check", gates)
    monkeypatch.setattr(runner, "run_gates", gates)
    if target:
        monkeypatch.setenv("HARD_ENG_PUSH_TARGET", target)
    arguments = Namespace(commit_secrets=True, base=base, shard=None)
    code = runner.check_command(arguments)
    scan.assert_called_once()
    return int(code)


def test_a_ready_plan_is_refused_before_the_push_when_ci_runs_the_full_check(
    runner: ModuleType,
    repository: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    ready = completed_plan.replace("Status: Complete", "Status: Ready")
    work_branch(repository, ready, "changed 0\n" + "line 1\n" * 29)
    assert push_check(runner, repository, monkeypatch) == 1
    assert "plan is Ready; this check requires Complete" in capsys.readouterr().out


def test_a_changed_line_text_finding_is_refused_before_the_push_when_ci_runs_the_full_check(
    runner: ModuleType,
    repository: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    changed = "changed 0\n" + "line 1\n" * 29
    script = "// eslint-disable-next-line\nf();\n"
    work_branch(repository, completed_plan, changed, script)
    assert push_check(runner, repository, monkeypatch) == 1
    shown = capsys.readouterr().out
    assert "eslint-disable" in shown
    assert f"{TEXT_STEP_FAILED}\nHard Eng: " in shown


def test_a_complete_plan_and_clean_lines_pass_without_any_gate_of_the_full_check(
    runner: ModuleType,
    repository: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    work_branch(repository, completed_plan, "x = 1\n" + "line 1\n" * 29)
    assert push_check(runner, repository, monkeypatch) == 0
    assert (
        "the plan checks and the changed-line text rules passed"
        in capsys.readouterr().out
    )


@pytest.mark.parametrize("status", ["Complete", "Ready"])
def test_left_to_ci_push_lists_the_plan_stage_and_each_invalid_record_together(
    status: str,
    runner: ModuleType,
    repository: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    plan = completed_plan.replace("Status: Complete", f"Status: {status}")
    work_branch(repository, plan, "changed 0\n" + "line 1\n" * 29)
    (repository / "docs/adr").mkdir(parents=True)
    (repository / "docs/adr/0002-new.md").write_text("# 0002\n\nStatus: Accepted\n")
    (repository / "docs/requirements.md").write_text(
        "# Requirements\n\n## HE-lowercase\n\nA definition.\n"
    )
    commit(repository, "record a decision and a requirement")
    assert push_check(runner, repository, monkeypatch) == 1
    shown = capsys.readouterr().out
    assert ("plan is Ready; this check requires Complete" in shown) == (
        status == "Ready"
    )
    assert "0002-new.md needs an 'Applies to:'" in shown
    assert "heading HE-lowercase is not a valid requirement ID" in shown


def single_branch_clone(
    repository: Path, completed_plan: str, tmp_path: Path
) -> tuple[Path, str]:
    """A single-branch clone of a task branch with 81 commits past a base that moved on."""
    work_branch(repository, completed_plan, "x = 1\n" + "line 1\n" * 29)
    for number in range(80):
        git(repository, "commit", "--allow-empty", "-qm", f"step {number}")
    git(repository, "switch", "-q", "main")
    git(repository, "commit", "--allow-empty", "-qm", "main moved on")
    base = git(repository, "rev-parse", "main").strip()
    git(repository, "switch", "-q", "work")
    clone = tmp_path / "single-branch-clone"
    git(
        tmp_path,
        *("clone", "-q", "--single-branch", "--branch", "work"),
        repository.as_uri(),
        str(clone),
    )
    git(clone, "fetch", "-q", "--no-tags", "origin", base)
    assert "main" not in git(clone, "branch", "-a")
    return clone, base


def test_a_ci_push_warns_in_a_single_branch_clone_from_the_base_it_was_given(
    runner: ModuleType,
    repository: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    tmp_path: Path,
) -> None:
    clone, base = single_branch_clone(repository, completed_plan, tmp_path)
    assert push_check(runner, clone, monkeypatch, base) == 0
    assert "this branch has 81 commits" in capsys.readouterr().out


def test_a_follow_up_ci_push_warns_from_the_target_tip_not_the_push_base(
    runner: ModuleType,
    repository: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    tmp_path: Path,
) -> None:
    clone, target = single_branch_clone(repository, completed_plan, tmp_path)
    pushed_before = git(clone, "rev-parse", "HEAD").strip()
    git(
        clone,
        *("-c", "user.name=Test", "-c", "user.email=test@example.invalid"),
        *("commit", "--allow-empty", "-qm", "one more step"),
    )
    assert push_check(runner, clone, monkeypatch, pushed_before, target) == 0
    assert "this branch has 82 commits" in capsys.readouterr().out


def test_a_current_revision_reads_its_push_options_from_ci_jobs_alone(
    tmp_path: Path,
) -> None:
    (tmp_path / ".hooks").mkdir()
    (tmp_path / ".hooks/ci_jobs.py").write_text(
        '"--without-dependents", "--related-tests"'
    )
    runner = push_text.runner_text(tmp_path)
    assert push_text.push_check(runner, "main", False) == [
        "check",
        "--base",
        "main",
        "--without-dependents",
        "--related-tests",
    ]
