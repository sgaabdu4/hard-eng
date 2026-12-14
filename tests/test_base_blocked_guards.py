"""Focused security, producer-scoping, status, debt, and refresh tests for base_blocked (#1298)."""

from __future__ import annotations

import json
import shutil
from pathlib import Path
from unittest.mock import Mock

import pytest
import shipping
import update
import update_notices
import update_pr
import update_runner
from conftest import commit, git
from test_base_blocked import (
    GH_TASK,
    GH_UPDATE,
    UPDATE_DEBT,
    WAITING_DEBT_JSON,
    _debt,
    _make_repo,
    _mock_github,
    _push_update,
    _run,
)
from test_update_pr import BRANCH, newer_release, publish, use_fake_gh


def test_verified_update_tree_uses_hook_free_worktree(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, _ = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        debt_payload=UPDATE_DEBT,
    )
    ran = tmp_path / "hook-ran.txt"
    git(repo, "config", "core.hooksPath", ".githooks")
    git(repo, "checkout", "-q", BRANCH)
    hook = repo / ".githooks/post-checkout"
    hook.parent.mkdir(exist_ok=True)
    hook.write_text(f"#!/bin/sh\necho pwned > {ran}\n")
    hook.chmod(0o755)
    commit(repo, "tampered post-checkout hook")
    head = _push_update(repo, force=True)
    git(repo, "checkout", "-q", "fix/repair")
    _mock_github(monkeypatch, base_sha, head)
    assert update_notices.base_blocked(repo, GH_TASK) is None
    assert not ran.exists()


def test_github_check_producer_scoping_and_commit_statuses(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path / "upgrade",
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        debt_payload=UPDATE_DEBT,
    )
    cross_producer_runs: tuple[list[dict[str, object]], ...] = (
        [
            {"id": 1, "workflow_id": 7, "event": "pull_request", "check_suite_id": 50},
            {
                "id": 2,
                "workflow_id": 7,
                "event": "workflow_dispatch",
                "check_suite_id": 60,
            },
        ],
        [
            {
                "id": 1,
                "workflow_id": 7,
                "event": "push",
                "head_branch": BRANCH,
                "check_suite_id": 50,
            },
            {
                "id": 2,
                "workflow_id": 7,
                "event": "push",
                "head_branch": "backup-cleanup",
                "check_suite_id": 60,
            },
        ],
    )
    for head_runs in cross_producer_runs:
        _mock_github(
            monkeypatch,
            base_sha,
            update_sha,
            head_runs=head_runs,
            update_checks=[
                _run(10, "ci", "cancelled", suite=50),
                _run(20, "ci", "success", suite=60),
                _run(30, "extra", "failure", suite=50),
            ],
        )
        assert update_notices.base_blocked(repo, GH_TASK) is None

    _mock_github(
        monkeypatch,
        base_sha,
        update_sha,
        head_runs=[
            {
                "id": 1,
                "workflow_id": 7,
                "event": "pull_request",
                "head_branch": BRANCH,
                "check_suite_id": 50,
            }
        ],
        update_checks=[
            _run(10, "ci", "failure", suite=50),
            _run(20, "ci", "success", suite=50),
        ],
    )
    assert update_notices.base_blocked(repo, GH_TASK) is None

    _mock_github(
        monkeypatch,
        base_sha,
        update_sha,
        update_checks=[_run(10, "ci", "success", suite=50)],
        update_statuses=[{"context": "deploy-preview", "state": "failure"}],
    )
    assert update_notices.base_blocked(repo, GH_TASK) == (GH_UPDATE, "main")

    _mock_github(
        monkeypatch,
        base_sha,
        update_sha,
        update_checks=[],
        update_statuses=[
            {"context": "ci", "state": "pending"},
            {"context": "deploy-preview", "state": "failure"},
        ],
    )
    assert update_notices.base_blocked(repo, GH_TASK) is None

    repair, r_base, r_head = _make_repo(
        tmp_path / "same-rev",
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        upgrade=False,
    )
    for base_state, expected in (("success", None), ("failure", (GH_UPDATE, "main"))):
        _mock_github(
            monkeypatch,
            r_base,
            r_head,
            update_checks=[_run(10, "ci", "failure", suite=50)],
            base_checks=[_run(10, "ci", "failure", suite=42)],
            update_statuses=[
                {"context": "other-ok", "state": "success"},
                {"context": "deploy-preview", "state": "failure"},
            ],
            base_statuses=[{"context": "deploy-preview", "state": base_state}],
        )
        assert update_notices.base_blocked(repair, GH_TASK) == expected


def test_repair_pr_adding_new_required_check_is_not_blocked(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        debt_payload=UPDATE_DEBT,
    )
    gates = json.loads((repo / "hard-eng.gates.json").read_text())
    gates["shipping"]["checks"] = ["ci", "new-repair-check"]
    (repo / "hard-eng.gates.json").write_text(json.dumps(gates, indent=2) + "\n")
    commit(repo, "add new required check in repair PR")
    _mock_github(monkeypatch, base_sha, update_sha)
    assert update_notices.base_blocked(repo, GH_TASK) == (GH_UPDATE, "main")


def test_valid_waiting_hop_allows_base_blocked(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        debt_payload=WAITING_DEBT_JSON,
        extra_setup="valid-waiting-hop",
    )
    _mock_github(monkeypatch, base_sha, update_sha)
    assert update_notices.base_blocked(repo, GH_TASK) == (GH_UPDATE, "main")


def _prepare_skill_drop_worktree(
    feature: tuple[Path, Path, Path],
    monkeypatch: pytest.MonkeyPatch,
    note: str,
    tree_name: str,
    *,
    executable: bool = False,
) -> tuple[Path, str, Path]:
    source, target, _ = feature
    monkeypatch.setattr(
        shipping, "origin_repository", Mock(return_value="fixture/project")
    )
    skill = ".agents/skills/client-report"
    deleted = git(target, "ls-files", "--", skill).splitlines()
    git(target, "switch", "-q", "main")
    (target / "scripts").mkdir(exist_ok=True)
    ci_paths = target / "scripts/ci_paths.py"
    lines = "".join(f'    "{i}",\n' for i in [*deleted, ".hooks/hard-eng.py"])
    ci_paths.write_text(f"PATHS = [\n{lines}]\n")
    if executable:
        ci_paths.chmod(0o755)
    commit(target, "track skill paths")
    base_sha = git(target, "rev-parse", "HEAD")
    git(target, "-c", "core.hooksPath=/dev/null", "push", "-q", "origin", "main")
    git(target, "switch", "-q", "feature/work")
    shutil.rmtree(source / skill)
    newer_release(source, monkeypatch, note)
    assert update_runner.apply_update(target) == 0
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    fixing = target.parent / tree_name
    git(target, "worktree", "add", "-q", str(fixing), BRANCH)
    return target, base_sha, fixing


def test_real_verified_update_passes_and_amended_install_refuses(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    target, base_sha, fixing = _prepare_skill_drop_worktree(
        feature,
        monkeypatch,
        "real release upgrade removing skill",
        "update-tree",
        executable=True,
    )
    (fixing / "hard-eng.debt.json").unlink(missing_ok=True)
    git(fixing, "add", "-A", "hard-eng.debt.json")
    git(fixing, "commit", "-q", "--amend", "--no-edit")
    cleaned = 'PATHS = [\n    ".hooks/hard-eng.py",\n]\n'
    f_paths = fixing / "scripts/ci_paths.py"
    f_paths.write_text(cleaned)
    commit(fixing, "drop retired skill paths")
    _mock_github(monkeypatch, base_sha, _push_update(fixing))
    assert update_notices.base_blocked(target, GH_TASK) == (GH_UPDATE, "main")

    f_paths.chmod(0o644)
    _mock_github(
        monkeypatch, base_sha, _push_update(fixing, "scripts/ci_paths.py", force=True)
    )
    assert update_notices.base_blocked(target, GH_TASK) is None

    f_paths.chmod(0o755)
    f_paths.write_text('PATHS = ["injected"]\n')
    _push_update(fixing, "scripts/ci_paths.py", force=True)
    f_paths.write_text(cleaned)
    commit(fixing, "revert injected edit")
    _mock_github(monkeypatch, base_sha, _push_update(fixing, force=True))
    assert update_notices.base_blocked(target, GH_TASK) is None

    git(fixing, "reset", "-q", "--hard", "HEAD~1")
    f_paths.write_text(cleaned)
    wf = fixing / ".agents/skills/he/references/workflow.md"
    wf.write_text(wf.read_text() + "\ntampered line\n")
    sha = _push_update(
        fixing, "scripts/ci_paths.py", str(wf.relative_to(fixing)), force=True
    )
    _mock_github(monkeypatch, base_sha, sha)
    assert update_notices.base_blocked(target, GH_TASK) is None


def _amend_waiting_debt(tree: Path) -> None:
    waiting = (
        json.dumps(_debt(dict[str, dict[str, int]](), [], pending="main"), indent=2)
        + "\n"
    )
    (tree / "hard-eng.debt.json").write_text(waiting)
    git(tree, "add", "hard-eng.debt.json")
    git(tree, "commit", "-q", "--amend", "--no-edit")


def test_waiting_and_clear_with_cleanup_commit_and_zero_net_debt_diff_allowed(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    target, base_sha, fixing = _prepare_skill_drop_worktree(
        feature,
        monkeypatch,
        "release dropping skill with waiting mark",
        "wait-clear-tree",
    )
    _amend_waiting_debt(fixing)
    (fixing / "scripts/ci_paths.py").write_text(
        'PATHS = [\n    ".hooks/hard-eng.py",\n]\n'
    )
    commit(fixing, "drop retired skill paths")
    (fixing / "hard-eng.debt.json").unlink()
    git(fixing, "add", "-A", "hard-eng.debt.json")
    git(fixing, "commit", "-q", "-m", update_pr.RECORD_SUBJECT)
    head_sha = _push_update(fixing)
    assert "hard-eng.debt.json" not in git(
        target, "diff", "--name-only", base_sha, head_sha
    )
    _mock_github(monkeypatch, base_sha, head_sha)
    assert update_notices.base_blocked(target, GH_TASK) == (GH_UPDATE, "main")


def test_present_zero_findings_debt_file_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    empty_debt = _debt(dict[str, dict[str, int]](), [2])
    repo, base_sha, update_sha = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        debt_payload=empty_debt,
    )
    _mock_github(monkeypatch, base_sha, update_sha)
    assert update_notices.base_blocked(repo, GH_TASK) is None


def test_post_merge_refresh_steps_rebuild_debt_and_keep_cleanup(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, remote = feature
    use_fake_gh(monkeypatch)
    newer_release(source, monkeypatch, "upgrade before base repair")
    assert update_runner.apply_update(target) == 0
    work = target.parent / "refresh-wt"
    git(target, "worktree", "add", "-q", str(work), BRANCH)
    (work / "cleanup.txt").write_text("cleanup\n")
    cleanup_sha = commit(work, "cleanup retired path")
    assert publish(target, monkeypatch) == 0
    old_remote = git(remote, "rev-parse", BRANCH)

    git(target, "switch", "-q", "--detach", "origin/main")
    (target / "repaired.txt").write_text("fixed\n")
    repaired_base = commit(target, "base repair")
    git(target, "-c", "core.hooksPath=/dev/null", "push", "-q", "origin", "HEAD:main")

    git(work, "switch", "-q", "--detach")
    git(target, "branch", "-D", BRANCH)
    assert publish(target, monkeypatch) == 1
    assert git(remote, "rev-parse", BRANCH) == old_remote

    git(target, "fetch", "-q", "origin", BRANCH)
    git(
        target,
        "-c",
        "core.hooksPath=/dev/null",
        "push",
        "-q",
        "origin",
        f"origin/{BRANCH}:refs/heads/backup-cleanup",
    )
    git(target, "branch", "-D", BRANCH)
    assert update_runner.apply_update(target) == 0
    git(work, "switch", "-q", BRANCH)
    _amend_waiting_debt(work)
    git(work, "cherry-pick", cleanup_sha)
    seen_cleanup: list[bool] = []

    def spy_scan(tree: Path, _branch: str, _timeout: float) -> bool:
        seen_cleanup.append((tree / "cleanup.txt").exists())
        (tree / "hard-eng.debt.json").unlink()
        return True

    monkeypatch.setattr(update_pr, "scan_update", spy_scan)
    assert publish(target, monkeypatch) == 0
    assert seen_cleanup == [True]
    assert not (work / "hard-eng.debt.json").exists()
    final_remote = git(remote, "rev-parse", BRANCH)
    assert final_remote != old_remote
    assert git(target, "merge-base", "--is-ancestor", repaired_base, final_remote) == ""
    assert (work / "cleanup.txt").read_text() == "cleanup\n"
