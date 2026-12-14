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
from conftest import commit, default_policy, git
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
            {
                "id": 1,
                "workflow_id": 7,
                "event": "pull_request",
                "head_branch": BRANCH,
                "check_suite_id": 50,
            },
            {
                "id": 2,
                "workflow_id": 7,
                "event": "workflow_dispatch",
                "head_branch": BRANCH,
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
    from collections.abc import Callable
    from typing import ParamSpec

    in_debt_commits = False
    gates_reads = 0
    real_read_text = Path.read_text

    def counted_read_text(
        self: Path, encoding: str | None = None, errors: str | None = None
    ) -> str:
        nonlocal gates_reads
        if in_debt_commits and self.name == "hard-eng.gates.json":
            gates_reads += 1
        return real_read_text(self, encoding=encoding, errors=errors)

    params = ParamSpec("params")

    def track_reads(fn: Callable[params, bool]) -> Callable[params, bool]:
        def wrapped(*args: params.args, **kwargs: params.kwargs) -> bool:
            nonlocal in_debt_commits
            in_debt_commits = True
            try:
                return fn(*args, **kwargs)
            finally:
                in_debt_commits = False

        return wrapped

    monkeypatch.setattr(Path, "read_text", counted_read_text)
    monkeypatch.setattr(
        update_notices,
        "_valid_debt_commits",
        track_reads(update_notices._valid_debt_commits),
    )
    assert update_notices.base_blocked(target, GH_TASK) == (GH_UPDATE, "main")
    assert gates_reads == 0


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


PR_RUN: dict[str, object] = {
    "id": 1,
    "workflow_id": 7,
    "event": "pull_request",
    "head_branch": BRANCH,
    "pull_requests": [{"number": 9}],
    "check_suite_id": 50,
}


def test_github_ignores_unrelated_branch_dispatch_and_other_pr_runs(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        debt_payload=UPDATE_DEBT,
    )
    unrelated_runs: tuple[dict[str, object], ...] = (
        {
            "id": 2,
            "workflow_id": 7,
            "event": "push",
            "head_branch": "backup-cleanup",
            "check_suite_id": 60,
        },
        {
            "id": 2,
            "workflow_id": 7,
            "event": "workflow_dispatch",
            "head_branch": BRANCH,
            "check_suite_id": 60,
        },
        {
            "id": 2,
            "workflow_id": 7,
            "event": "pull_request",
            "head_branch": BRANCH,
            "pull_requests": [{"number": 99}],
            "check_suite_id": 60,
        },
    )
    for other in unrelated_runs:
        _mock_github(
            monkeypatch,
            base_sha,
            update_sha,
            head_runs=[PR_RUN, other],
            update_checks=[
                _run(10, "ci", "success", suite=50),
                _run(20, "extra", "failure", suite=60),
            ],
        )
        assert update_notices.base_blocked(repo, GH_TASK) is None

        _mock_github(
            monkeypatch,
            base_sha,
            update_sha,
            head_runs=[PR_RUN, other],
            update_checks=[
                _run(10, "extra", "failure", suite=50),
                _run(20, "ci", "success", suite=60),
            ],
        )
        assert update_notices.base_blocked(repo, GH_TASK) is None


def test_github_base_comparison_preserves_check_type(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        upgrade=False,
    )
    pr_runs: list[dict[str, object]] = [
        {
            "id": 1,
            "workflow_id": 7,
            "event": "pull_request",
            "head_branch": BRANCH,
            "check_suite_id": 50,
        }
    ]
    _mock_github(
        monkeypatch,
        base_sha,
        update_sha,
        head_runs=pr_runs,
        update_checks=[_run(10, "ci", "success", suite=50)],
        update_statuses=[{"context": "ci", "state": "failure"}],
        base_checks=[_run(10, "ci", "failure", suite=42)],
        base_statuses=[],
    )
    assert update_notices.base_blocked(repo, GH_TASK) is None

    _mock_github(
        monkeypatch,
        base_sha,
        update_sha,
        head_runs=pr_runs,
        update_checks=[_run(10, "ci", "failure", suite=50)],
        update_statuses=[],
        base_checks=[_run(10, "ci", "success", suite=42)],
        base_statuses=[{"context": "ci", "state": "failure"}],
    )
    assert update_notices.base_blocked(repo, GH_TASK) is None

    _mock_github(
        monkeypatch,
        base_sha,
        update_sha,
        head_runs=pr_runs,
        update_checks=[
            _run(10, "ci", "success", suite=50),
            _run(20, "ci", "failure", app=99, suite=99),
        ],
        base_checks=[_run(10, "ci", "failure", suite=42)],
    )
    assert update_notices.base_blocked(repo, GH_TASK) is None


def _setup_companion_env_base(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, str]:
    repo, _, _ = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind="github",
        with_debt=False,
        debt_payload=None,
    )
    git(repo, "checkout", "-q", "main")
    (repo / ".gitignore").write_text(
        ".env.local\n.env.*.local\n**/.env.local\n**/.env.*.local\n"
    )
    (repo / "appwrite.config.json").write_text(
        '{"projectId": "demo", "functions": [{"$id": "fn"}]}\n'
    )
    commit(repo, "add appwrite deploy config and gitignore")
    base_sha = git(repo, "rev-parse", "HEAD")
    git(repo, "push", "-q", "origin", "main")
    git(repo, "checkout", "-q", BRANCH)
    git(repo, "rebase", "-q", "main")
    return repo, base_sha


def _write_clean_companion_env(repo: Path) -> Path:
    env_dir = repo / "environments"
    env_dir.mkdir(exist_ok=True)
    local_ok = {
        "environment": "local",
        "sentry": {"dsn": None, "environment": "local"},
    }
    prod_ok = {
        "environment": "production",
        "sentry": {
            "dsn": "https://public@o1.ingest.sentry.io/1",
            "environment": "production",
        },
    }
    (env_dir / "local.json").write_text(json.dumps(local_ok, indent=2) + "\n")
    (env_dir / "production.json").write_text(json.dumps(prod_ok, indent=2) + "\n")
    plan = repo / "features/env-fix/PLAN.md"
    plan.parent.mkdir(parents=True, exist_ok=True)
    plan.write_text("# Env fix\n\nStatus: Complete\n")
    commit(repo, "add clean companion env files")
    return env_dir


def test_first_record_companion_env_fix_allowed_and_invalid_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha = _setup_companion_env_base(tmp_path / "pre-debt", monkeypatch)
    env_dir = _write_clean_companion_env(repo)
    head_ok = _push_update(repo, force=True)
    git(repo, "checkout", "-q", "fix/repair")
    _mock_github(monkeypatch, base_sha, head_ok)
    assert update_notices.base_blocked(repo, GH_TASK) == (GH_UPDATE, "main")

    git(repo, "checkout", "-q", BRANCH)
    (env_dir / "production.json").write_text('{"environment": "production"}\n')
    head_bad = _push_update(repo, "environments/production.json", force=True)
    git(repo, "checkout", "-q", "fix/repair")
    _mock_github(monkeypatch, base_sha, head_bad)
    assert update_notices.base_blocked(repo, GH_TASK) is None

    with_debt, d_base, _ = _make_repo(
        tmp_path / "has-debt",
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        debt_payload=UPDATE_DEBT,
    )
    git(with_debt, "checkout", "-q", BRANCH)
    (with_debt / "environments").mkdir(exist_ok=True)
    (with_debt / "environments/local.json").write_text('{"environment": "local"}\n')
    commit(with_debt, "add env file on existing debt repo")
    d_head = _push_update(with_debt, force=True)
    git(with_debt, "checkout", "-q", "fix/repair")
    _mock_github(monkeypatch, d_base, d_head)
    assert update_notices.base_blocked(with_debt, GH_TASK) is None


def test_same_revision_waiting_and_clear_without_base_debt_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, _ = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind="github",
        with_debt=False,
        upgrade=False,
        debt_payload=None,
    )
    git(repo, "checkout", "-q", BRANCH)
    _amend_waiting_debt(repo)
    (repo / "hard-eng.debt.json").unlink()
    git(repo, "add", "-A", "hard-eng.debt.json")
    git(repo, "commit", "-q", "-m", update_pr.RECORD_SUBJECT)
    head_sha = _push_update(repo, force=True)
    git(repo, "checkout", "-q", "fix/repair")
    assert "hard-eng.debt.json" not in git(
        repo, "diff", "--name-only", base_sha, head_sha
    )
    _mock_github(monkeypatch, base_sha, head_sha)
    assert update_notices.base_blocked(repo, GH_TASK) is None


def test_github_ignores_unrelated_third_party_app_suites(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        debt_payload=UPDATE_DEBT,
    )
    _mock_github(
        monkeypatch,
        base_sha,
        update_sha,
        head_runs=[PR_RUN],
        update_checks=[
            _run(10, "ci", "success", suite=50),
            _run(20, "ext-check", "failure", app=99, suite=80),
        ],
    )
    assert update_notices.base_blocked(repo, GH_TASK) is None

    _mock_github(
        monkeypatch,
        base_sha,
        update_sha,
        head_runs=[PR_RUN],
        update_checks=[
            _run(10, "extra", "failure", suite=50),
            _run(20, "ci", "success", app=99, suite=80),
        ],
    )
    assert update_notices.base_blocked(repo, GH_TASK) is None


def test_same_revision_update_blocks_on_app_failure_and_mismatched_workflow_id(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        upgrade=False,
    )
    cases = (
        (
            7,
            [
                _run(10, "ci", "failure", suite=50),
                _run(20, "ext-check", "failure", app=99, suite=80),
            ],
            [_run(10, "ci", "failure", suite=42)],
            None,
        ),
        (
            8,
            [_run(10, "ci", "failure", suite=50)],
            [_run(10, "ci", "failure", suite=42)],
            None,
        ),
        (
            7,
            [
                _run(10, "ci", "failure", suite=50),
                _run(20, "ext-check", "failure", app=99, suite=80),
            ],
            [
                _run(10, "ci", "failure", suite=42),
                _run(20, "ext-check", "failure", app=99, suite=81),
            ],
            None,
        ),
        (
            7,
            [_run(10, "ci", "failure", suite=50)],
            [_run(10, "ci", "failure", suite=42)],
            (GH_UPDATE, "main"),
        ),
    )
    for wf_id, update_checks, base_checks, expected in cases:
        push_runs: list[dict[str, object]] = [
            {"id": 1, "workflow_id": wf_id, "head_branch": "main", "check_suite_id": 42}
        ]
        _mock_github(
            monkeypatch,
            base_sha,
            update_sha,
            head_runs=[PR_RUN],
            push_runs=push_runs,
            update_checks=update_checks,
            base_checks=base_checks,
        )
        assert update_notices.base_blocked(repo, GH_TASK) == expected


_INITIAL_ENV_DEBT = _debt(
    {"./lint": {"app.py: E1": 1}},
    [3],
    rules={
        "HE-ENV-CONFIG": {
            "environments/local.json:1 is missing": 1,
            "environments/production.json:1 is missing": 1,
        }
    },
)


@pytest.mark.parametrize(
    ("folded", "first_debt", "expected"),
    [
        (True, _INITIAL_ENV_DEBT, (GH_UPDATE, "main")),
        (False, _INITIAL_ENV_DEBT, (GH_UPDATE, "main")),
        (True, _debt({"./tests": {"test_a.py: FAIL": 1}}, [1]), None),
        (False, _debt({"./tests": {"test_a.py: FAIL": 1}}, [1]), None),
        (True, _debt({"./lint": {"app.py: E1": 1}}, [5]), None),
    ],
)
def test_companion_env_validates_folded_and_repeated_first_record_retries(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    folded: bool,
    first_debt: dict[str, object],
    expected: tuple[str, str] | None,
) -> None:
    repo, base_sha = _setup_companion_env_base(tmp_path, monkeypatch)
    if folded:
        (repo / "hard-eng.debt.json").write_text(
            json.dumps(first_debt, indent=2) + "\n"
        )
        git(repo, "add", "hard-eng.debt.json")
        git(repo, "commit", "-q", "--amend", "--no-edit")
    else:
        _amend_waiting_debt(repo)
        (repo / "hard-eng.debt.json").write_text(
            json.dumps(first_debt, indent=2) + "\n"
        )
        commit(repo, update_pr.RECORD_SUBJECT)
        if expected is not None:
            env_dir = repo / "environments"
            env_dir.mkdir(exist_ok=True)
            (env_dir / "local.json").write_text(
                json.dumps(
                    {
                        "environment": "local",
                        "sentry": {"dsn": None, "environment": "local"},
                    },
                    indent=2,
                )
                + "\n"
            )
            commit(repo, "add local env config before retry")
            retry_debt = _debt(
                {"./lint": {"app.py: E1": 1}},
                [2],
                rules={
                    "HE-ENV-CONFIG": {
                        "environments/production.json:1 is missing": 1,
                    }
                },
            )
            (repo / "hard-eng.debt.json").write_text(
                json.dumps(retry_debt, indent=2) + "\n"
            )
            commit(repo, update_pr.RECORD_SUBJECT)
    _write_clean_companion_env(repo)
    second_debt = _debt({"./lint": {"app.py: E1": 1}}, [1])
    (repo / "hard-eng.debt.json").write_text(json.dumps(second_debt, indent=2) + "\n")
    commit(repo, update_pr.RECORD_SUBJECT)
    head_sha = _push_update(repo, force=True)
    git(repo, "checkout", "-q", "fix/repair")
    _mock_github(monkeypatch, base_sha, head_sha)
    import debt
    import debt_update
    from gate_config import Gate

    parse_calls = 0
    gates_reads = 0
    real_table = debt_update.gate_table
    real_git_file = debt.git_file

    def counted_table(text: str) -> dict[str, tuple[str, Gate]]:
        nonlocal parse_calls
        parse_calls += 1
        return real_table(text)

    def counted_git_file(root: Path, rev: str, path: str) -> str | None:
        nonlocal gates_reads
        if path == "hard-eng.gates.json" and rev != base_sha:
            gates_reads += 1
        return real_git_file(root, rev, path)

    monkeypatch.setattr(debt_update, "gate_table", counted_table)
    monkeypatch.setattr(debt, "git_file", counted_git_file)
    assert update_notices.base_blocked(repo, GH_TASK) == expected
    if expected is not None:
        assert gates_reads == 0
        assert parse_calls == 2


def test_freshness_notice_skips_update_notices_import_when_current(
    tmp_path: Path,
) -> None:
    import subprocess
    import sys

    hooks_dir = Path(update.__file__).resolve().parent
    (tmp_path / ".hooks").mkdir()
    (tmp_path / update.SOURCE_FILE).write_text(json.dumps({"revision": "a" * 40}))
    script = (
        "import sys; from pathlib import Path; "
        f"sys.path.insert(0, {str(hooks_dir)!r}); "
        "import update; "
        "assert 'update_notices' not in sys.modules; "
        "update.verified_revision = lambda _r: True; "
        "update.newer_revisions = lambda _p, _o: (None, None); "
        f"assert update.freshness_notice(Path({str(tmp_path)!r}), '2026-01-01T00:00:00Z', {GH_TASK!r}) is None; "
        "assert 'update_notices' not in sys.modules"
    )
    subprocess.run([sys.executable, "-c", script], check=True)


def _seed_shipping_main(target: Path, shared_text: str) -> None:
    orig_branch = git(target, "branch", "--show-current")
    git(target, "fetch", "-q", "origin", "main")
    git(target, "switch", "-q", "--detach", "origin/main")
    gates = json.loads((target / "hard-eng.gates.json").read_text())
    gates["shipping"] = {**default_policy(), "checks": ["ci"], "forge": "github"}
    (target / "hard-eng.gates.json").write_text(json.dumps(gates, indent=2) + "\n")
    (target / "shared.txt").write_text(shared_text)
    commit(target, "seed shared file")
    git(target, "-c", "core.hooksPath=/dev/null", "push", "-q", "origin", "HEAD:main")
    git(target, "switch", "-q", orig_branch)


def _rebuild_update_after_base_repair(
    target: Path, work: Path, repair_file: str, repair_text: str
) -> str:
    git(target, "switch", "-q", "--detach", "origin/main")
    (target / repair_file).write_text(repair_text)
    repaired_base = commit(target, "base repair")
    git(target, "-c", "core.hooksPath=/dev/null", "push", "-q", "origin", "HEAD:main")
    git(target, "fetch", "-q", "origin", BRANCH)
    git(target, "branch", "backup-remote", f"origin/{BRANCH}")
    git(target, "branch", "backup-local", BRANCH)
    git(work, "switch", "-q", "--detach")
    git(target, "branch", "-D", BRANCH)
    assert update_runner.apply_update(target) == 0
    git(work, "switch", "-q", BRANCH)
    _amend_waiting_debt(work)
    return repaired_base


def test_local_backup_and_cherry_pick_replaces_remote_cleanup_without_remote_backup(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, remote = feature
    use_fake_gh(monkeypatch)
    _seed_shipping_main(target, "one\ntwo\nthree\nfour\nfive\n")
    newer_release(source, monkeypatch, "upgrade before local-only backup refresh")
    assert update_runner.apply_update(target) == 0
    work = target.parent / "refresh-local-only-wt"
    git(target, "worktree", "add", "-q", str(work), BRANCH)
    base_update = git(work, "rev-parse", "HEAD")

    (work / "remote-plan.md").write_text("# Companion\n\nStatus: Complete\n")
    (work / "shared.txt").write_text("one-clean\ntwo\nthree\nfour\nfive\n")
    remote_clean = commit(work, "remote companion cleanup")
    assert publish(target, monkeypatch) == 0
    old_remote = git(remote, "rev-parse", BRANCH)

    git(work, "reset", "-q", "--hard", base_update)
    (work / "local-clean.txt").write_text("local cleanup\n")
    local_clean = commit(work, "local clone cleanup")
    assert publish(target, monkeypatch) == 1
    assert git(remote, "rev-parse", BRANCH) == old_remote

    repaired_base = _rebuild_update_after_base_repair(
        target, work, "shared.txt", "one\ntwo\nthree-fixed\nfour\nfive\n"
    )
    git(work, "cherry-pick", remote_clean, local_clean)
    assert publish(target, monkeypatch) == 1
    assert git(remote, "rev-parse", BRANCH) == old_remote

    saved_lease = git(target, "rev-parse", "backup-remote")
    git(
        target,
        "push",
        "-q",
        f"--force-with-lease={BRANCH}:{saved_lease}",
        "origin",
        "--delete",
        BRANCH,
    )

    def clear_debt(tree: Path, _branch: str, _timeout: float) -> bool:
        (tree / "hard-eng.debt.json").unlink()
        return True

    monkeypatch.setattr(update_pr, "scan_update", clear_debt)
    assert publish(target, monkeypatch) == 0
    final_remote = git(remote, "rev-parse", BRANCH)
    assert git(target, "merge-base", "--is-ancestor", repaired_base, final_remote) == ""
    assert (work / "remote-plan.md").read_text() == "# Companion\n\nStatus: Complete\n"
    assert (
        work / "shared.txt"
    ).read_text() == "one-clean\ntwo\nthree-fixed\nfour\nfive\n"
    assert (work / "local-clean.txt").read_text() == "local cleanup\n"


def test_cherry_pick_and_revert_still_refuses_remote_overwrite_on_same_context(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, remote = feature
    use_fake_gh(monkeypatch)
    newer_release(source, monkeypatch, "upgrade before same-context revert safeguard")
    assert update_runner.apply_update(target) == 0
    work = target.parent / "refresh-same-context-wt"
    git(target, "worktree", "add", "-q", str(work), BRANCH)
    (work / "remote-plan.md").write_text("# Companion\n\nStatus: Complete\n")
    remote_clean = commit(work, "remote companion cleanup")
    assert publish(target, monkeypatch) == 0
    old_remote = git(remote, "rev-parse", BRANCH)

    _rebuild_update_after_base_repair(target, work, "repaired.txt", "fixed\n")
    git(work, "cherry-pick", remote_clean)
    git(work, "revert", "--no-edit", "HEAD")
    assert publish(target, monkeypatch) == 1
    assert git(remote, "rev-parse", BRANCH) == old_remote
