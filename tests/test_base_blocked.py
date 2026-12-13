"""Regression and anti-loophole tests for base_blocked on GitHub and GitLab (#1298)."""

from __future__ import annotations

import json
import os
import shutil
from dataclasses import replace
from pathlib import Path
from unittest.mock import Mock

import forge
import gitlab_ci
import gitlab_tools
import pytest
import ship_actions
import shipping
import update
import update_notices
import update_pr
import update_runner
from conftest import commit, default_policy, git
from shipping import Shipment
from test_gitlab_ship import _api_router
from test_update_pr import BRANCH, newer_release

OLD_REV, NEW_REV, NEWER_REV = "a" * 40, "b" * 40, "c" * 40
GH_TASK = "https://github.com/fixture/project/pull/1"
GH_UPDATE = "https://github.com/fixture/project/pull/9"
GL_HOST, GL_PROJECT, GL_ENC = "gitlab.com", "acme/sub/app", "acme%2Fsub%2Fapp"
GL_TASK = f"https://{GL_HOST}/{GL_PROJECT}/-/merge_requests/19"
GL_UPDATE = f"https://{GL_HOST}/{GL_PROJECT}/-/merge_requests/20"
RUFF_TOOL_OLD = 'TOOL_VERSIONS: dict[str, str] = {"ruff": "0.14.0"}\n'
RUFF_TOOL_NEW = 'TOOL_VERSIONS: dict[str, str] = {"ruff": "0.15.0"}\n'
MANAGED_SHARDED_CI = (
    gitlab_ci.GITLAB_MANAGED_MARKER
    + "stages:\n  - verify\n  - merge\n\n"
    + "hard-eng-checks:\n  stage: verify\n  script:\n    - echo ok\n\n"
    + "hard-eng-tests:\n  stage: verify\n  parallel: 2\n  script:\n    - echo ok\n\n"
    + "hard-eng:\n  stage: merge\n  needs:\n    - hard-eng-checks\n    - hard-eng-tests\n  script:\n    - echo ok\n"
)


def _debt(
    gates: dict[str, dict[str, int]],
    totals: list[int],
    rules: dict[str, dict[str, int]] | None = None,
    pending: str = "",
) -> dict[str, object]:
    payload: dict[str, object] = {"version": 1}
    if pending:
        payload["pending"] = pending
    payload["schedules"] = [{"total": t, "prs": 0} for t in totals]
    payload["gates"] = gates
    payload["rules"] = rules or dict[str, object]()
    return payload


BASE_DEBT = _debt({"./lint": {"app.py: E1": 2}}, [2])
UPDATE_DEBT = _debt({"./lint": {"app.py: E1": 2, "app.py: E2": 1}}, [2, 1])


def _run(
    run_id: int,
    name: str,
    conclusion: str | None,
    *,
    status: str = "completed",
    suite: int | None = None,
) -> dict[str, object]:
    entry: dict[str, object] = {
        "id": run_id,
        "name": name,
        "status": status,
        "conclusion": conclusion,
    }
    if suite is not None:
        entry["check_suite"] = {"id": suite}
    return entry


def _accept_all_written(
    _root: Path,
    _base: str,
    names: set[str],
    _found: tuple[str, str],
    **_kwargs: object,
) -> set[str]:
    return set(names)


def _apply_debt_edit(repo: Path, debt_payload: object, extra_setup: str) -> None:
    debt_path = repo / "hard-eng.debt.json"
    if extra_setup == "dangling-debt-symlink":
        debt_path.unlink(missing_ok=True)
        os.symlink("missing-target.json", debt_path)
    elif extra_setup in {"deleted-debt-file", "deleted-debt-changed-gate"}:
        debt_path.unlink()
    elif debt_payload is not None:
        text = (
            debt_payload
            if isinstance(debt_payload, str)
            else json.dumps(debt_payload, indent=2) + "\n"
        )
        debt_path.write_text(text)


def _commit_follow_up(
    repo: Path, base_sha: str, orig_gates: str, extra_setup: str
) -> None:
    if extra_setup == "edit-then-revert":
        (repo / "app.py").write_text("VALUE = 1\n")
        commit(repo, update_runner.REPAIR_SUBJECT)
    elif extra_setup == "edit-then-revert-gates":
        (repo / "hard-eng.gates.json").write_text(orig_gates)
        commit(repo, update_runner.REPAIR_SUBJECT)
    elif extra_setup in {"edit-then-revert-debt", "valid-waiting-hop"}:
        (repo / "hard-eng.debt.json").write_text(
            json.dumps(UPDATE_DEBT, indent=2) + "\n"
        )
        commit(repo, update_pr.RECORD_SUBJECT)
    elif extra_setup == "extra-commit-above":
        (repo / "fix.py").write_text("broken\n")
        commit(repo, "stray commit above update")
    elif extra_setup == "record-subject-non-debt":
        (repo / "stray.py").write_text("oops\n")
        commit(repo, update_pr.RECORD_SUBJECT)
    elif extra_setup == "merge-commit-on-update":
        git(repo, "checkout", "-qb", "side", base_sha)
        (repo / "side.txt").write_text("side\n")
        commit(repo, "side commit")
        git(repo, "checkout", "-q", BRANCH)
        git(repo, "merge", "-q", "--no-ff", "side", "-m", "merge side")


def _commit_update_branch(
    repo: Path,
    base_sha: str,
    upgrade: bool,
    debt_payload: object,
    extra_setup: str,
    bump_ruff: bool,
) -> str:
    git(repo, "checkout", "-qb", BRANCH)
    if extra_setup == "extra-commit-below":
        (repo / "stray.txt").write_text("stray\n")
        commit(repo, "project work under update")
    subject = (
        f"{update_runner.UPDATE_SUBJECT}{NEW_REV}"
        if upgrade
        else update_runner.REPAIR_SUBJECT
    )
    if upgrade:
        (repo / update.SOURCE_FILE).write_text(json.dumps({"revision": NEW_REV}) + "\n")
    (repo / ".agents/skills/he/references/workflow.md").write_text("updated\n")
    if bump_ruff:
        (repo / ".hooks/tool_setup.py").write_text(RUFF_TOOL_NEW)
    orig_gates = (repo / "hard-eng.gates.json").read_text()
    if extra_setup in {"update-adds-required-check", "edit-then-revert-gates"}:
        gates = json.loads(orig_gates)
        key, val = (
            ("checks", ["ci", "hard-eng"])
            if extra_setup == "update-adds-required-check"
            else ("ci_seconds", 999)
        )
        gates["shipping"][key] = val
        (repo / "hard-eng.gates.json").write_text(json.dumps(gates, indent=2) + "\n")
    if extra_setup in {"amended-project-file", "edit-then-revert"}:
        (repo / "app.py").write_text("VALUE = 999\n")
    _apply_debt_edit(repo, debt_payload, extra_setup)
    commit(repo, subject)
    _commit_follow_up(repo, base_sha, orig_gates, extra_setup)
    return _push_update(repo)


def _advance_base_for_case(repo: Path, base_sha: str, extra_setup: str) -> str:
    if extra_setup not in {"stale-behind-base", "base-already-updated"}:
        return base_sha
    git(repo, "checkout", "-q", "main")
    if extra_setup == "stale-behind-base":
        (repo / "app.py").write_text("VALUE = 2\n")
        commit(repo, "base moved")
    else:
        (repo / update.SOURCE_FILE).write_text(json.dumps({"revision": NEW_REV}) + "\n")
        commit(repo, "base already updated")
    git(repo, "push", "-q", "origin", "main")
    new_base = git(repo, "rev-parse", "HEAD")
    git(repo, "checkout", "-q", "fix/repair")
    return new_base


def _job(
    job_id: int, name: str, status: str, *, allow_failure: bool = False
) -> dict[str, object]:
    entry: dict[str, object] = {"id": job_id, "name": name, "status": status}
    if allow_failure:
        entry["allow_failure"] = True
    return entry


def _make_repo(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    *,
    forge_kind: str,
    with_debt: bool,
    upgrade: bool = True,
    debt_payload: object = None,
    extra_setup: str = "",
    bump_ruff: bool = True,
    checks: list[str] | None = None,
    gitlab_ci_text: str | None = None,
    shards: int = 0,
) -> tuple[Path, str, str]:
    tmp_path.mkdir(parents=True, exist_ok=True)
    bare, repo = tmp_path / "origin.git", tmp_path / "work"
    git(tmp_path, "init", "--bare", "-q", "-b", "main", str(bare))
    git(tmp_path, "init", "-q", "-b", "main", str(repo))
    for key, val in (("user.name", "Fixture"), ("user.email", "fixture@example.test")):
        git(repo, "config", key, val)
    policy = {**default_policy(), "checks": checks or ["ci"], "forge": forge_kind}
    sharded = {
        "name": "tests",
        "role": "tests",
        "command": ["pytest"],
        "shards": shards,
    }
    gates: dict[str, object] = {
        "shared": [
            {"name": "lint", "role": "lint", "command": ["ruff", "check", "."]},
            {"name": "tests", "role": "tests", "command": ["pytest"]},
        ],
        "packages": [{"path": "pkg", "checks": [sharded]}] if shards else [],
        "shipping": policy,
    }
    (repo / "hard-eng.gates.json").write_text(json.dumps(gates, indent=2) + "\n")
    if gitlab_ci_text is not None:
        (repo / ".gitlab-ci.yml").write_text(gitlab_ci_text)
    (repo / ".hooks").mkdir(exist_ok=True)
    (repo / update.SOURCE_FILE).write_text(json.dumps({"revision": OLD_REV}) + "\n")
    (repo / ".hooks/tool_setup.py").write_text(RUFF_TOOL_OLD)
    (repo / ".agents/skills/he/references").mkdir(parents=True, exist_ok=True)
    (repo / ".agents/skills/he/references/workflow.md").write_text("base\n")
    (repo / "app.py").write_text("VALUE = 1\n")
    if with_debt:
        (repo / "hard-eng.debt.json").write_text(json.dumps(BASE_DEBT, indent=2) + "\n")
    commit(repo, "base")
    git(repo, "remote", "add", "origin", str(bare))
    git(repo, "push", "-q", "origin", "main")
    base_sha = git(repo, "rev-parse", "HEAD")
    update_sha = _commit_update_branch(
        repo, base_sha, upgrade, debt_payload, extra_setup, bump_ruff
    )
    git(repo, "checkout", "-qb", "fix/repair", base_sha)
    base_sha = _advance_base_for_case(repo, base_sha, extra_setup)
    (repo / "app.py").write_text("VALUE = 3\n")
    commit(repo, "repair")
    monkeypatch.setattr(update, "update_wrote", _accept_all_written)
    if forge_kind == "gitlab":
        gl = Mock(return_value=(GL_HOST, GL_PROJECT))
        monkeypatch.setattr(forge, "gitlab_origin", gl)
        monkeypatch.setattr(gitlab_tools, "gitlab_origin", gl)
    else:
        monkeypatch.setattr(
            shipping, "origin_repository", Mock(return_value="fixture/project")
        )
    return repo, base_sha, update_sha


def _mock_github(
    monkeypatch: pytest.MonkeyPatch,
    base_sha: str,
    head_sha: str,
    *,
    update_checks: list[dict[str, object]] | None = None,
    base_checks: list[dict[str, object]] | None = None,
    push_runs: list[dict[str, object]] | None = None,
    task_head_ref: str = "fix/repair",
    task_cross_repo: bool = False,
    api_error: bool = False,
    seen_calls: list[tuple[str, ...]] | None = None,
) -> None:
    u_checks = [
        {"head_sha": head_sha, **e}
        for e in (update_checks or [_run(100, "ci", "failure")])
    ]
    on_base = [
        {"head_sha": base_sha, **e}
        for e in (
            [_run(10, "ci", "success", suite=42)]
            if base_checks is None
            else base_checks
        )
    ]
    runs_payload: list[dict[str, object]] = (
        [{"id": 1, "head_branch": "main", "check_suite_id": 42}]
        if push_runs is None
        else push_runs
    )
    pull = {
        "url": GH_UPDATE,
        "number": 9,
        "isCrossRepository": False,
        "baseRefName": "main",
        "headRefName": BRANCH,
        "headRefOid": head_sha,
    }
    task_view = {
        "baseRefName": "main",
        "headRefName": task_head_ref,
        "isCrossRepository": task_cross_repo,
    }

    def fake_gh(_root: Path, *args: str) -> str:
        if seen_calls is not None:
            seen_calls.append(args)
        if args[:2] == ("pr", "list"):
            return json.dumps([pull])
        if args[:2] == ("pr", "view"):
            return json.dumps(task_view)
        if args[0] == "api":
            if api_error:
                raise shipping.ShippingError("API unavailable")
            if "/actions/runs" in args[-1]:
                return json.dumps(
                    [{"total_count": len(runs_payload), "workflow_runs": runs_payload}]
                )
            items = (
                u_checks if f"/commits/{head_sha}/check-runs" in args[-1] else on_base
            )
            return json.dumps([{"total_count": len(items), "check_runs": items}])
        raise AssertionError(f"Unexpected gh call: {args!r}")

    monkeypatch.setattr(update_pr, "gh", fake_gh)
    monkeypatch.setattr(shipping, "gh", fake_gh)


def _mock_gitlab(
    monkeypatch: pytest.MonkeyPatch,
    base_sha: str,
    update_sha: str,
    *,
    update_jobs: list[dict[str, object]] | None = None,
    base_jobs: list[dict[str, object]] | None = None,
    update_pipeline_status: str = "failed",
    extra_base_pipelines: list[dict[str, object]] | None = None,
    extra_pipeline_jobs: dict[int, list[dict[str, object]]] | None = None,
    update_target: str = "main",
    update_source_branch: str | None = BRANCH,
    task_target: str = "main",
    task_source_branch: str = "fix/repair",
    task_source_pid: int = 10,
    ci_config_path: str | None = None,
) -> None:
    jobs = update_jobs or [_job(101, "ci", "failed")]
    b_jobs = [_job(201, "ci", "success")] if base_jobs is None else base_jobs
    mr_row: dict[str, object] = {
        "iid": 20,
        "state": "opened",
        "target_branch": update_target,
        "source_project_id": 10,
        "target_project_id": 10,
        "sha": update_sha,
        "web_url": GL_UPDATE,
    }
    if update_source_branch is not None:
        mr_row["source_branch"] = update_source_branch
    base_pipelines: list[dict[str, object]] = [
        *(
            [{"id": 600, "sha": base_sha, "status": "success", "source": "push"}]
            if b_jobs
            else []
        ),
        *(extra_base_pipelines or []),
    ]
    responses: dict[str, object] = {
        f"projects/{GL_ENC}": {"id": 10, "ci_config_path": ci_config_path},
        f"projects/{GL_ENC}/merge_requests/19": {
            "iid": 19,
            "state": "opened",
            "source_branch": task_source_branch,
            "target_branch": task_target,
            "source_project_id": task_source_pid,
            "target_project_id": 10,
            "web_url": GL_TASK,
        },
        f"projects/{GL_ENC}/merge_requests/20/pipelines": [
            {"id": 500, "sha": update_sha, "status": update_pipeline_status}
        ],
        f"projects/{GL_ENC}/merge_requests": [mr_row],
        f"projects/{GL_ENC}/pipelines/500/jobs": jobs,
        f"projects/{GL_ENC}/pipelines/600/jobs": b_jobs,
        f"projects/{GL_ENC}/pipelines": base_pipelines,
        **{
            f"projects/{GL_ENC}/pipelines/{pid}/jobs": pjobs
            for pid, pjobs in (extra_pipeline_jobs or {}).items()
        },
    }
    router = _api_router(responses, [])
    monkeypatch.setattr(forge, "glab", router)
    monkeypatch.setattr(gitlab_tools, "glab", router)


def test_gitlab_repair_mr_ships_ahead_of_failing_verified_update_mr(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind="gitlab",
        with_debt=True,
        debt_payload=UPDATE_DEBT,
    )
    _mock_gitlab(monkeypatch, base_sha, update_sha)
    assert update_notices.base_blocked(repo, GL_TASK) == (GL_UPDATE, "main")
    note = update_notices.base_first_note(repo, NEW_REV, GL_TASK)
    assert note and GL_UPDATE in note and "newer Hard Eng revision" in note
    assert f"After it merges, run `{update_runner.UPDATE_COMMAND}`" in note


GL_MISMATCH_CASES = [
    ("other", BRANCH, "main", 10, "fix/repair", GL_TASK),
    ("main", None, "main", 10, "fix/repair", GL_TASK),
    ("main", BRANCH, "release", 10, "fix/repair", GL_TASK),
    ("main", BRANCH, "main", 99, "fix/repair", GL_TASK),
    (
        "main",
        BRANCH,
        "main",
        10,
        "fix/repair",
        "https://other.gitlab.example/acme/sub/app/-/merge_requests/19",
    ),
    ("main", BRANCH, "main", 10, "fix/repair", GL_UPDATE),
    ("main", BRANCH, "main", 10, BRANCH, GL_TASK),
]


@pytest.mark.parametrize(
    ("u_target", "u_source", "t_target", "t_pid", "t_source", "task_url"),
    GL_MISMATCH_CASES,
)
def test_gitlab_refuses_mismatched_target_or_cross_project_mr(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    u_target: str,
    u_source: str | None,
    t_target: str,
    t_pid: int,
    t_source: str,
    task_url: str,
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path, monkeypatch, forge_kind="gitlab", with_debt=True
    )
    _mock_gitlab(
        monkeypatch,
        base_sha,
        update_sha,
        update_target=u_target,
        update_source_branch=u_source,
        task_target=t_target,
        task_source_pid=t_pid,
        task_source_branch=t_source,
    )
    assert update_notices.base_blocked(repo, task_url) is None


def test_github_repair_pr_ships_ahead_of_new_release_upgrade_failure(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        debt_payload=UPDATE_DEBT,
    )
    _mock_github(monkeypatch, base_sha, update_sha)
    assert update_notices.base_blocked(repo, GH_TASK) == (GH_UPDATE, "main")
    note = update_notices.base_first_note(repo, NEW_REV, GH_TASK)
    assert note is not None and GH_UPDATE in note and "newer Hard Eng revision" in note
    assert f"After it merges, run `{update_runner.UPDATE_COMMAND}`" in note


@pytest.mark.parametrize("forge_kind", ["github", "gitlab"])
def test_repair_ships_ahead_when_base_lacks_debt_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, forge_kind: str
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path, monkeypatch, forge_kind=forge_kind, with_debt=False, upgrade=False
    )
    if forge_kind == "gitlab":
        _mock_gitlab(monkeypatch, base_sha, update_sha, base_jobs=[])
        task_url, expected = GL_TASK, GL_UPDATE
    else:
        _mock_github(monkeypatch, base_sha, update_sha)
        task_url, expected = GH_TASK, GH_UPDATE
    assert update_notices.base_blocked(repo, task_url) == (expected, "main")
    note = update_notices.base_first_note(repo, NEW_REV, task_url)
    assert note is not None and "origin/main has no hard-eng.debt.json yet" in note
    assert f"After it merges, run `{update_runner.UPDATE_COMMAND}`" in note


def test_gitlab_same_revision_repair_with_debt_requires_base_failure(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path, monkeypatch, forge_kind="gitlab", with_debt=True, upgrade=False
    )
    _mock_gitlab(
        monkeypatch,
        base_sha,
        update_sha,
        base_jobs=[_job(201, "ci", "failed")],
        extra_base_pipelines=[
            {"id": 700, "sha": base_sha, "status": "success", "source": "schedule"}
        ],
        extra_pipeline_jobs={700: [_job(301, "ci", "success")]},
    )
    assert update_notices.base_blocked(repo, GL_TASK) == (GL_UPDATE, "main")
    note = update_notices.base_first_note(repo, NEW_REV, GL_TASK)
    assert note and "fails only on checks that also fail on origin/main" in note

    for jobs in (
        [_job(201, "ci", "success")],
        [_job(201, "ci", "success"), _job(202, "lint", "failed")],
    ):
        _mock_gitlab(monkeypatch, base_sha, update_sha, base_jobs=jobs)
        assert update_notices.base_blocked(repo, GL_TASK) is None


def test_gitlab_sharded_pipeline_allows_shard_failure_and_refuses_true_skip(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path / "managed",
        monkeypatch,
        forge_kind="gitlab",
        with_debt=True,
        checks=["hard-eng"],
        gitlab_ci_text=MANAGED_SHARDED_CI,
        shards=2,
    )
    full_shards = [
        _job(101, "hard-eng-checks", "failed"),
        _job(102, "hard-eng-tests 1/2", "success"),
        _job(103, "hard-eng-tests 2/2", "success"),
        _job(104, "hard-eng", "skipped"),
    ]
    _mock_gitlab(monkeypatch, base_sha, update_sha, update_jobs=full_shards)
    assert update_notices.base_blocked(repo, GL_TASK) == (GL_UPDATE, "main")

    _mock_gitlab(
        monkeypatch,
        base_sha,
        update_sha,
        update_jobs=full_shards,
        ci_config_path="ci/custom.yml",
    )
    assert update_notices.base_blocked(repo, GL_TASK) is None

    bad_sets = [
        [full_shards[0], full_shards[1], full_shards[3]],
        [
            _job(101, "hard-eng-checks", "canceled"),
            _job(102, "hard-eng-tests 1/2", "failed"),
            full_shards[2],
            full_shards[3],
        ],
        [
            _job(101, "hard-eng-checks", "success"),
            full_shards[1],
            full_shards[2],
            _job(105, "other", "failed"),
            full_shards[3],
        ],
        [*full_shards, _job(106, "injected", "failed")],
    ]
    for jobs in bad_sets:
        _mock_gitlab(monkeypatch, base_sha, update_sha, update_jobs=jobs)
        assert update_notices.base_blocked(repo, GL_TASK) is None

    unmanaged, u_base, u_head = _make_repo(
        tmp_path / "custom",
        monkeypatch,
        forge_kind="gitlab",
        with_debt=True,
        checks=["hard-eng"],
        gitlab_ci_text=MANAGED_SHARDED_CI.removeprefix(gitlab_ci.GITLAB_MANAGED_MARKER),
        shards=2,
    )
    _mock_gitlab(monkeypatch, u_base, u_head, update_jobs=full_shards)
    assert update_notices.base_blocked(unmanaged, GL_TASK) is None


def test_upgrade_allows_scan_empty_debt_deletion_and_base_push_suite_selection(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path / "upgrade",
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        extra_setup="deleted-debt-changed-gate",
    )
    _mock_github(
        monkeypatch,
        base_sha,
        update_sha,
        base_checks=[
            _run(10, "ci", "failure", suite=42),
            _run(20, "ci", "success", suite=99),
        ],
    )
    assert update_notices.base_blocked(repo, GH_TASK) == (GH_UPDATE, "main")
    note = update_notices.base_first_note(repo, NEW_REV, GH_TASK)
    assert note and "fails only on checks that also fail on origin/main" in note

    repair, r_base, r_head = _make_repo(
        tmp_path / "no-push-suite",
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        upgrade=False,
    )
    for push_runs, checks in (
        (list[dict[str, object]](), [_run(10, "ci", "failure", suite=99)]),
        (
            None,
            [
                _run(10, "ci", "success", suite=42),
                _run(20, "ci", "failure", suite=99),
            ],
        ),
    ):
        _mock_github(
            monkeypatch, r_base, r_head, push_runs=push_runs, base_checks=checks
        )
        assert update_notices.base_blocked(repair, GH_TASK) is None


def test_github_retries_cancellation_and_explicit_origin_repository(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        debt_payload=UPDATE_DEBT,
    )
    seen: list[tuple[str, ...]] = []
    _mock_github(monkeypatch, base_sha, update_sha, seen_calls=seen)
    assert update_notices.base_blocked(repo, GH_TASK) == (GH_UPDATE, "main")
    assert any(args[:4] == ("pr", "list", "-R", "fixture/project") for args in seen)
    assert any(
        args[:5] == ("pr", "view", "1", "-R", "fixture/project") for args in seen
    )
    assert all("{owner}" not in args[-1] for args in seen if args and args[0] == "api")
    assert (
        update_notices.base_blocked(repo, "https://github.com/other/project/pull/1")
        is None
    )

    _mock_github(monkeypatch, base_sha, update_sha, task_cross_repo=True)
    assert update_notices.base_blocked(repo, GH_TASK) is None

    for checks in (
        [_run(10, "ci", "failure"), _run(20, "ci", "success")],
        [
            _run(10, "ci", "success"),
            _run(20, "ci", "cancelled"),
            _run(30, "extra", "failure"),
        ],
        [_run(10, "ci", "failure"), _run(20, "ci", None, status="in_progress")],
    ):
        _mock_github(monkeypatch, base_sha, update_sha, update_checks=checks)
        assert update_notices.base_blocked(repo, GH_TASK) is None


BOTH_TAMPER_CASES = [
    "extra-commit-above",
    "extra-commit-below",
    "amended-project-file",
    "edit-then-revert",
    "edit-then-revert-gates",
    "edit-then-revert-debt",
    "head-sha-mismatch",
    "stale-behind-base",
    "waiting-debt-mark",
    "dangling-debt-symlink",
    "deleted-debt-file",
    "unchanged-gate-debt",
    "unchanged-gate-shrink",
    "non-recordable-tests-debt",
    "forbidden-rule-debt",
    "never-recorded-finding",
    "same-rev-first-debt",
    "invalid-debt-schedule",
    "canceled-only",
    "canceled-required-beside-failure",
    "missing-required-check",
    "update-adds-required-check",
    "skipped-required",
    "base-already-updated",
    "merge-commit-on-update",
    "record-subject-non-debt",
]
TAMPER_CASES = [
    *((f, c) for c in BOTH_TAMPER_CASES for f in ("github", "gitlab")),
    ("gitlab", "canceled-pipeline-with-failure"),
    ("gitlab", "allow-failure-only"),
    ("gitlab", "required-allow-failure"),
    ("github", "self-targeted-branch"),
    ("github", "base-api-error"),
]
WAITING_DEBT_JSON = (
    json.dumps(_debt({"./lint": {"app.py: E1": 2}}, [2], pending="main"), indent=2)
    + "\n"
)
TAMPER_DEBT: dict[str, object] = {
    "same-rev-first-debt": BASE_DEBT,
    "waiting-debt-mark": WAITING_DEBT_JSON,
    "invalid-debt-schedule": _debt(
        {"./lint": {"app.py: E1": 2, "app.py: E2": 1}}, [99]
    ),
    "edit-then-revert-debt": _debt(
        {"./lint": {"app.py: E1": 2, "app.py: BOGUS": 5}}, [2, 5]
    ),
    "non-recordable-tests-debt": _debt({"./tests": {"test_a.py failed": 1}}, [1]),
    "forbidden-rule-debt": _debt(
        {"./lint": {"app.py: E1": 2}},
        [2, 1],
        rules={"HE-NO-SWITCH-OFF": {"app.py:1 disabled check": 1}},
    ),
    "never-recorded-finding": _debt(
        {"./lint": {"app.py: E1": 2, "next-frame-call-javascript": 1}}, [2, 1]
    ),
    "unchanged-gate-shrink": _debt({"./lint": {"app.py: E1": 1}}, [2]),
}


def _github_tamper_checks(case: str) -> list[dict[str, object]]:
    table = {
        "canceled-only": [_run(100, "ci", "cancelled")],
        "canceled-required-beside-failure": [
            _run(100, "ci", "cancelled"),
            _run(101, "extra", "failure"),
        ],
        "missing-required-check": [_run(101, "extra", "failure")],
        "skipped-required": [_run(100, "ci", "skipped"), _run(101, "extra", "failure")],
    }
    return table.get(case, [_run(100, "ci", "failure")])


def _gitlab_tamper_jobs(case: str) -> list[dict[str, object]]:
    table = {
        "canceled-only": [_job(101, "ci", "canceled")],
        "canceled-required-beside-failure": [
            _job(101, "ci", "canceled"),
            _job(102, "extra", "failed"),
        ],
        "missing-required-check": [_job(102, "extra", "failed")],
        "skipped-required": [
            _job(101, "ci", "skipped"),
            _job(102, "extra", "failed"),
        ],
        "allow-failure-only": [
            _job(101, "ci", "success"),
            _job(102, "opt-lint", "failed", allow_failure=True),
        ],
        "required-allow-failure": [_job(101, "ci", "failed", allow_failure=True)],
    }
    return table.get(case, [_job(101, "ci", "failed")])


@pytest.mark.parametrize(("forge_kind", "case"), TAMPER_CASES)
def test_tampered_or_invalid_update_refuses_base_blocked(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, forge_kind: str, case: str
) -> None:
    no_base_debt = case in {"same-rev-first-debt", "non-recordable-tests-debt"}
    bump_ruff = case not in {
        "deleted-debt-file",
        "unchanged-gate-debt",
        "unchanged-gate-shrink",
    }
    repo, base_sha, update_sha = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind=forge_kind,
        with_debt=not no_base_debt,
        upgrade=case != "same-rev-first-debt",
        debt_payload=TAMPER_DEBT.get(case, UPDATE_DEBT),
        extra_setup=case,
        bump_ruff=bump_ruff,
    )
    reported = "f" * 40 if case == "head-sha-mismatch" else update_sha
    if forge_kind == "github":
        _mock_github(
            monkeypatch,
            base_sha,
            reported,
            update_checks=_github_tamper_checks(case),
            base_checks=[_run(10, "ci", "failure", suite=42)],
            task_head_ref=BRANCH if case == "self-targeted-branch" else "fix/repair",
            api_error=case == "base-api-error",
        )
        assert update_notices.base_blocked(repo, GH_TASK) is None
    else:
        _mock_gitlab(
            monkeypatch,
            base_sha,
            reported,
            update_jobs=_gitlab_tamper_jobs(case),
            base_jobs=[_job(201, "ci", "failed")],
            update_pipeline_status=(
                "canceled" if case == "canceled-pipeline-with-failure" else "failed"
            ),
        )
        assert update_notices.base_blocked(repo, GL_TASK) is None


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


def _push_update(fixing: Path, *amend_paths: str, force: bool = False) -> str:
    if amend_paths:
        git(fixing, "add", *amend_paths)
        git(fixing, "commit", "-q", "--amend", "--no-edit")
    sha = git(fixing, "rev-parse", "HEAD")
    args = ["-c", "core.hooksPath=/dev/null", "push", "-q"]
    if force:
        args.append("--force")
    git(fixing, *args, "origin", BRANCH)
    return sha


def test_real_verified_update_passes_and_amended_install_refuses(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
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
    ci_paths.chmod(0o755)
    commit(target, "track skill paths")
    base_sha = git(target, "rev-parse", "HEAD")
    git(target, "-c", "core.hooksPath=/dev/null", "push", "-q", "origin", "main")
    git(target, "switch", "-q", "feature/work")
    shutil.rmtree(source / skill)
    newer_release(source, monkeypatch, "real release upgrade removing skill")
    assert update_runner.apply_update(target) == 0
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    fixing = target.parent / "update-tree"
    git(target, "worktree", "add", "-q", str(fixing), BRANCH)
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


@pytest.mark.parametrize("forge_kind", ["github", "gitlab"])
def test_repair_pr_and_mr_still_enforce_ship_gates_and_review(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    forge_kind: str,
) -> None:
    class ReviewGateReached(Exception):
        pass

    repo, base_sha, update_sha = _make_repo(
        tmp_path, monkeypatch, forge_kind=forge_kind, with_debt=True
    )
    if forge_kind == "gitlab":
        _mock_gitlab(monkeypatch, base_sha, update_sha)
        pr_url = GL_TASK
    else:
        _mock_github(monkeypatch, base_sha, update_sha)
        pr_url = GH_TASK
    shipment = Shipment(
        repo,
        None,
        pr_url,
        "fixture/project",
        "origin",
        str(tmp_path / "origin.git"),
        "fix/repair",
        git(repo, "rev-parse", "HEAD"),
        "main",
        None,
        "Merge",
        opened_at="2026-12-05T12:00:00Z",
    )
    proof = Mock(return_value=(replace(shipment), False))
    review = Mock(side_effect=ReviewGateReached)
    for mod, attr, val in (
        (update, "verified_revision", Mock(return_value=True)),
        (update, "newer_revisions", Mock(return_value=(NEWER_REV, NEW_REV))),
        (ship_actions, "stage_proof", proof),
        (ship_actions, "pass_review", review),
    ):
        monkeypatch.setattr(mod, attr, val)
    with pytest.raises(ReviewGateReached):
        ship_actions.run(repo, None, pr_url, "ready", None, None)
    proof.assert_called_once()
    review.assert_called_once()
    assert (
        f"After it merges, run `{update_runner.UPDATE_COMMAND}`"
        in capsys.readouterr().out
    )


def test_base_first_note_explains_reason_and_update_pr_rerun(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path / "upgrade", monkeypatch, forge_kind="github", with_debt=False
    )
    _mock_github(
        monkeypatch,
        base_sha,
        update_sha,
        base_checks=[_run(10, "ci", "failure", suite=42)],
    )
    backup = "git push origin origin/hard-eng/update:refs/heads/<backup>"
    detach = "detach its worktree, delete `hard-eng/update`"
    note_base = update_notices.base_first_note(repo, NEW_REV, GH_TASK)
    assert (
        note_base and "fails only on checks that also fail on origin/main" in note_base
    )
    assert f"After it merges, run `{update_runner.UPDATE_COMMAND}`" in note_base
    assert detach in note_base and backup in note_base
    assert "rebase `hard-eng/update` onto `origin/main`" in note_base

    _mock_github(monkeypatch, base_sha, update_sha)
    note_up = update_notices.base_first_note(repo, NEW_REV, GH_TASK)
    assert note_up and "newer Hard Eng revision" in note_up and backup in note_up

    no_debt, nd_base, nd_head = _make_repo(
        tmp_path / "first-debt",
        monkeypatch,
        forge_kind="github",
        with_debt=False,
        upgrade=False,
    )
    _mock_github(monkeypatch, nd_base, nd_head)
    note_debt = update_notices.base_first_note(no_debt, NEW_REV, GH_TASK)
    assert note_debt and "origin/main has no hard-eng.debt.json yet" in note_debt
    assert detach in note_debt
