"""Regression and anti-loophole tests for base_blocked on GitHub and GitLab (#1298)."""

from __future__ import annotations

import json
import shutil
from dataclasses import replace
from pathlib import Path
from unittest.mock import Mock

import forge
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
from test_update_pr import BRANCH, newer_release, publish, use_fake_gh

OLD_REV = "a" * 40
NEW_REV = "b" * 40
NEWER_REV = "c" * 40
GH_TASK = "https://github.com/fixture/project/pull/1"
GH_UPDATE = "https://github.com/fixture/project/pull/9"
GL_HOST = "gitlab.com"
GL_PROJECT = "acme/sub/app"
GL_ENC = "acme%2Fsub%2Fapp"
GL_TASK = f"https://{GL_HOST}/{GL_PROJECT}/-/merge_requests/19"
GL_UPDATE = f"https://{GL_HOST}/{GL_PROJECT}/-/merge_requests/20"
BASE_DEBT: dict[str, object] = {
    "version": 1,
    "gates": {"./lint": {"app.py: E1": 2}},
    "rules": dict[str, object](),
    "schedules": [{"total": 2, "prs": 0}],
}
UPDATE_DEBT: dict[str, object] = {
    "version": 1,
    "gates": {"./lint": {"app.py: E1": 2, "app.py: E2": 1}},
    "rules": dict[str, object](),
    "schedules": [{"total": 2, "prs": 0}, {"total": 1, "prs": 0}],
}
RUFF_TOOL_OLD = 'TOOL_VERSIONS: dict[str, str] = {"ruff": "0.14.0"}\n'
RUFF_TOOL_NEW = 'TOOL_VERSIONS: dict[str, str] = {"ruff": "0.15.0"}\n'


def _accept_all_written(
    _root: Path,
    _base: str,
    names: set[str],
    _found: tuple[str, str],
    **_kwargs: object,
) -> set[str]:
    return set(names)


def _apply_debt_edit(repo: Path, debt_payload: object, extra_setup: str) -> None:
    if extra_setup in {"deleted-debt-file", "deleted-debt-changed-gate"}:
        (repo / "hard-eng.debt.json").unlink()
    elif debt_payload is not None:
        text = (
            debt_payload
            if isinstance(debt_payload, str)
            else json.dumps(debt_payload, indent=2) + "\n"
        )
        (repo / "hard-eng.debt.json").write_text(text)


def _commit_update_branch(
    repo: Path,
    base_sha: str,
    *,
    upgrade: bool,
    debt_payload: object,
    extra_setup: str,
    bump_ruff: bool,
) -> str:
    marker = repo / update.SOURCE_FILE
    git(repo, "checkout", "-qb", BRANCH)
    if extra_setup == "extra-commit-below":
        (repo / "stray.txt").write_text("stray\n")
        commit(repo, "project work under update")
    if upgrade:
        marker.write_text(json.dumps({"revision": NEW_REV}) + "\n")
        subject = f"{update_runner.UPDATE_SUBJECT}{NEW_REV}"
    else:
        subject = update_runner.REPAIR_SUBJECT
    (repo / ".agents/skills/he/references/workflow.md").write_text("updated\n")
    if bump_ruff:
        (repo / ".hooks/tool_setup.py").write_text(RUFF_TOOL_NEW)
    if extra_setup == "update-adds-required-check":
        gates = json.loads((repo / "hard-eng.gates.json").read_text())
        gates["shipping"]["checks"] = ["ci", "hard-eng"]
        (repo / "hard-eng.gates.json").write_text(json.dumps(gates, indent=2) + "\n")
    if extra_setup in {"amended-project-file", "edit-then-revert"}:
        (repo / "app.py").write_text("VALUE = 999\n")
    _apply_debt_edit(repo, debt_payload, extra_setup)
    commit(repo, subject)
    if extra_setup == "edit-then-revert":
        (repo / "app.py").write_text("VALUE = 1\n")
        commit(repo, update_runner.REPAIR_SUBJECT)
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
    update_sha = git(repo, "rev-parse", "HEAD")
    git(repo, "push", "-q", "origin", BRANCH)
    return update_sha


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
) -> tuple[Path, str, str]:
    bare = tmp_path / "origin.git"
    repo = tmp_path / "work"
    git(tmp_path, "init", "--bare", "-q", "-b", "main", str(bare))
    git(tmp_path, "init", "-q", "-b", "main", str(repo))
    git(repo, "config", "user.name", "Fixture")
    git(repo, "config", "user.email", "fixture@example.test")
    policy = {**default_policy(), "checks": checks or ["ci"], "forge": forge_kind}
    gates: dict[str, object] = {
        "shared": [{"name": "lint", "role": "lint", "command": ["ruff", "check", "."]}],
        "packages": list[object](),
        "shipping": policy,
    }
    (repo / "hard-eng.gates.json").write_text(json.dumps(gates, indent=2) + "\n")
    marker = repo / update.SOURCE_FILE
    marker.parent.mkdir(parents=True, exist_ok=True)
    marker.write_text(json.dumps({"revision": OLD_REV}) + "\n")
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
        repo,
        base_sha,
        upgrade=upgrade,
        debt_payload=debt_payload,
        extra_setup=extra_setup,
        bump_ruff=bump_ruff,
    )
    git(repo, "checkout", "-qb", "fix/repair", base_sha)
    base_sha = _advance_base_for_case(repo, base_sha, extra_setup)
    (repo / "app.py").write_text("VALUE = 3\n")
    commit(repo, "repair")

    monkeypatch.setattr(update, "update_wrote", _accept_all_written)
    if forge_kind == "gitlab":
        monkeypatch.setattr(
            forge, "gitlab_origin", Mock(return_value=(GL_HOST, GL_PROJECT))
        )
        monkeypatch.setattr(
            gitlab_tools, "gitlab_origin", Mock(return_value=(GL_HOST, GL_PROJECT))
        )
    return repo, base_sha, update_sha


def _mock_github(
    monkeypatch: pytest.MonkeyPatch,
    head_sha: str,
    *,
    update_checks: list[dict[str, str]] | None = None,
    base_checks: list[dict[str, object]] | None = None,
    push_runs: list[dict[str, object]] | None = None,
    update_base_ref: str = "main",
    task_base_ref: str = "main",
    task_head_ref: str = "fix/repair",
    api_error: bool = False,
) -> None:
    checks = update_checks or [
        {"name": "ci", "status": "COMPLETED", "conclusion": "FAILURE"}
    ]
    on_base: list[dict[str, object]] = (
        [{"id": 10, "name": "ci", "status": "completed", "conclusion": "success"}]
        if base_checks is None
        else base_checks
    )
    runs_payload: list[dict[str, object]] = [] if push_runs is None else push_runs

    def fake_gh(_root: Path, *args: str) -> str:
        if args[:2] == ("pr", "list"):
            return json.dumps(
                [
                    {
                        "url": GH_UPDATE,
                        "title": "Update",
                        "isCrossRepository": False,
                        "baseRefName": update_base_ref,
                        "headRefOid": head_sha,
                        "statusCheckRollup": checks,
                    }
                ]
            )
        if args[:2] == ("pr", "view"):
            return json.dumps(
                {"baseRefName": task_base_ref, "headRefName": task_head_ref}
            )
        if args[0] == "api":
            if api_error:
                raise shipping.ShippingError("API unavailable")
            if "/actions/runs" in args[-1]:
                return json.dumps(
                    [{"total_count": len(runs_payload), "workflow_runs": runs_payload}]
                )
            return json.dumps([{"total_count": len(on_base), "check_runs": on_base}])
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
    update_source_pid: int = 10,
    update_iid: int = 20,
) -> None:
    jobs = update_jobs or [{"id": 101, "name": "ci", "status": "failed"}]
    b_jobs = (
        [{"id": 201, "name": "ci", "status": "success"}]
        if base_jobs is None
        else base_jobs
    )
    mr_row: dict[str, object] = {
        "iid": update_iid,
        "state": "opened",
        "target_branch": update_target,
        "source_project_id": update_source_pid,
        "target_project_id": 10,
        "sha": update_sha,
        "web_url": GL_UPDATE,
    }
    if update_source_branch is not None:
        mr_row["source_branch"] = update_source_branch
    base_pipelines: list[dict[str, object]] = (
        [{"id": 600, "sha": base_sha, "status": "success", "source": "push"}]
        if b_jobs
        else []
    )
    if extra_base_pipelines:
        base_pipelines.extend(extra_base_pipelines)
    responses: dict[str, object] = {
        f"projects/{GL_ENC}/merge_requests/19": {
            "iid": 19,
            "state": "opened",
            "source_branch": task_source_branch,
            "target_branch": task_target,
            "source_project_id": task_source_pid,
            "target_project_id": 10,
            "web_url": GL_TASK,
        },
        f"projects/{GL_ENC}/merge_requests/{update_iid}/pipelines": [
            {"id": 500, "sha": update_sha, "status": update_pipeline_status}
        ],
        f"projects/{GL_ENC}/merge_requests": [mr_row],
        f"projects/{GL_ENC}/pipelines/500/jobs": jobs,
        f"projects/{GL_ENC}/pipelines/600/jobs": b_jobs,
        f"projects/{GL_ENC}/pipelines": base_pipelines,
    }
    for pid, pjobs in (extra_pipeline_jobs or {}).items():
        responses[f"projects/{GL_ENC}/pipelines/{pid}/jobs"] = pjobs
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
        upgrade=True,
        debt_payload=UPDATE_DEBT,
    )
    _mock_gitlab(monkeypatch, base_sha, update_sha)
    assert update_pr.base_blocked(repo, GL_TASK) == (GL_UPDATE, "main")
    note = update_notices.base_first_note(repo, NEW_REV, GL_TASK)
    assert note is not None
    assert GL_UPDATE in note
    assert "newer Hard Eng revision" in note
    assert f"After it merges, run `{update_runner.UPDATE_COMMAND}`" in note


@pytest.mark.parametrize(
    (
        "update_target",
        "update_source_branch",
        "task_target",
        "task_source_pid",
        "task_source_branch",
        "task_url",
    ),
    [
        pytest.param(
            "other", BRANCH, "main", 10, "fix/repair", GL_TASK, id="update-wrong-target"
        ),
        pytest.param(
            "main", None, "main", 10, "fix/repair", GL_TASK, id="update-missing-source"
        ),
        pytest.param(
            "main", BRANCH, "release", 10, "fix/repair", GL_TASK, id="task-wrong-target"
        ),
        pytest.param(
            "main", BRANCH, "main", 99, "fix/repair", GL_TASK, id="task-cross-project"
        ),
        pytest.param(
            "main",
            BRANCH,
            "main",
            10,
            "fix/repair",
            "https://other.gitlab.example/acme/sub/app/-/merge_requests/19",
            id="task-wrong-host",
        ),
        pytest.param(
            "main", BRANCH, "main", 10, "fix/repair", GL_UPDATE, id="self-targeted-mr"
        ),
        pytest.param(
            "main", BRANCH, "main", 10, BRANCH, GL_TASK, id="task-is-update-branch"
        ),
    ],
)
def test_gitlab_refuses_mismatched_target_or_cross_project_mr(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    update_target: str,
    update_source_branch: str | None,
    task_target: str,
    task_source_pid: int,
    task_source_branch: str,
    task_url: str,
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path, monkeypatch, forge_kind="gitlab", with_debt=True, upgrade=True
    )
    _mock_gitlab(
        monkeypatch,
        base_sha,
        update_sha,
        update_target=update_target,
        update_source_branch=update_source_branch,
        task_target=task_target,
        task_source_pid=task_source_pid,
        task_source_branch=task_source_branch,
    )
    assert update_pr.base_blocked(repo, task_url) is None


def test_github_repair_pr_ships_ahead_of_new_release_upgrade_failure(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, _, update_sha = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        upgrade=True,
        debt_payload=UPDATE_DEBT,
    )
    _mock_github(monkeypatch, update_sha)
    assert update_pr.base_blocked(repo, GH_TASK) == (GH_UPDATE, "main")
    note = update_notices.base_first_note(repo, NEW_REV, GH_TASK)
    assert note is not None
    assert GH_UPDATE in note
    assert "newer Hard Eng revision" in note
    assert f"After it merges, run `{update_runner.UPDATE_COMMAND}`" in note


@pytest.mark.parametrize("forge_kind", ["github", "gitlab"])
def test_repair_ships_ahead_when_base_lacks_debt_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, forge_kind: str
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind=forge_kind,
        with_debt=False,
        upgrade=False,
        debt_payload=None,
    )
    if forge_kind == "gitlab":
        _mock_gitlab(monkeypatch, base_sha, update_sha, base_jobs=[])
        task_url, expected = GL_TASK, GL_UPDATE
    else:
        _mock_github(monkeypatch, update_sha)
        task_url, expected = GH_TASK, GH_UPDATE
    assert update_pr.base_blocked(repo, task_url) == (expected, "main")
    note = update_notices.base_first_note(repo, NEW_REV, task_url)
    assert note is not None
    assert "origin/main has no hard-eng.debt.json yet" in note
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
        base_jobs=[{"id": 201, "name": "ci", "status": "failed"}],
        extra_base_pipelines=[
            {"id": 700, "sha": base_sha, "status": "success", "source": "schedule"}
        ],
        extra_pipeline_jobs={700: [{"id": 301, "name": "ci", "status": "success"}]},
    )
    assert update_pr.base_blocked(repo, GL_TASK) == (GL_UPDATE, "main")
    note = update_notices.base_first_note(repo, NEW_REV, GL_TASK)
    assert note is not None
    assert "fails only on checks that also fail on origin/main" in note

    _mock_gitlab(
        monkeypatch,
        base_sha,
        update_sha,
        base_jobs=[{"id": 201, "name": "ci", "status": "success"}],
    )
    assert update_pr.base_blocked(repo, GL_TASK) is None

    _mock_gitlab(
        monkeypatch,
        base_sha,
        update_sha,
        base_jobs=[
            {"id": 201, "name": "ci", "status": "success"},
            {"id": 202, "name": "lint", "status": "failed"},
        ],
    )
    assert update_pr.base_blocked(repo, GL_TASK) is None


def test_gitlab_sharded_pipeline_allows_shard_failure_and_refuses_true_skip(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, base_sha, update_sha = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind="gitlab",
        with_debt=True,
        upgrade=True,
        checks=["hard-eng"],
    )
    _mock_gitlab(
        monkeypatch,
        base_sha,
        update_sha,
        update_jobs=[
            {"id": 101, "name": "hard-eng-checks", "status": "failed"},
            {"id": 102, "name": "hard-eng-tests 1/2", "status": "success"},
            {"id": 103, "name": "hard-eng", "status": "skipped"},
        ],
    )
    assert update_pr.base_blocked(repo, GL_TASK) == (GL_UPDATE, "main")

    _mock_gitlab(
        monkeypatch,
        base_sha,
        update_sha,
        update_jobs=[
            {"id": 101, "name": "hard-eng-checks", "status": "canceled"},
            {"id": 102, "name": "hard-eng-tests 1/2", "status": "failed"},
            {"id": 103, "name": "hard-eng", "status": "skipped"},
        ],
    )
    assert update_pr.base_blocked(repo, GL_TASK) is None

    _mock_gitlab(
        monkeypatch,
        base_sha,
        update_sha,
        update_jobs=[
            {"id": 101, "name": "hard-eng-checks", "status": "success"},
            {"id": 102, "name": "other", "status": "failed"},
            {"id": 103, "name": "hard-eng", "status": "skipped"},
        ],
    )
    assert update_pr.base_blocked(repo, GL_TASK) is None


def test_upgrade_allows_scan_empty_debt_deletion_and_base_push_suite_selection(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, _, update_sha = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind="github",
        with_debt=True,
        upgrade=True,
        extra_setup="deleted-debt-changed-gate",
        bump_ruff=True,
    )
    _mock_github(
        monkeypatch,
        update_sha,
        push_runs=[{"id": 1, "head_branch": "main", "check_suite_id": 42}],
        base_checks=[
            {
                "id": 10,
                "name": "ci",
                "status": "completed",
                "conclusion": "failure",
                "check_suite": {"id": 42},
            },
            {
                "id": 20,
                "name": "ci",
                "status": "completed",
                "conclusion": "success",
                "check_suite": {"id": 99},
            },
        ],
    )
    assert update_pr.base_blocked(repo, GH_TASK) == (GH_UPDATE, "main")
    note = update_notices.base_first_note(repo, NEW_REV, GH_TASK)
    assert note is not None
    assert "fails only on checks that also fail on origin/main" in note


TAMPER_CASES = [
    ("github", "extra-commit-above"),
    ("gitlab", "extra-commit-above"),
    ("github", "extra-commit-below"),
    ("gitlab", "extra-commit-below"),
    ("github", "amended-project-file"),
    ("gitlab", "amended-project-file"),
    ("github", "edit-then-revert"),
    ("gitlab", "edit-then-revert"),
    ("github", "head-sha-mismatch"),
    ("gitlab", "head-sha-mismatch"),
    ("github", "stale-behind-base"),
    ("gitlab", "stale-behind-base"),
    ("github", "waiting-debt-mark"),
    ("gitlab", "waiting-debt-mark"),
    ("github", "deleted-debt-file"),
    ("gitlab", "deleted-debt-file"),
    ("github", "unchanged-gate-debt"),
    ("gitlab", "unchanged-gate-debt"),
    ("github", "same-rev-first-debt"),
    ("gitlab", "same-rev-first-debt"),
    ("github", "invalid-debt-schedule"),
    ("gitlab", "invalid-debt-schedule"),
    ("github", "canceled-only"),
    ("gitlab", "canceled-only"),
    ("github", "canceled-required-beside-failure"),
    ("gitlab", "canceled-required-beside-failure"),
    ("gitlab", "canceled-pipeline-with-failure"),
    ("github", "missing-required-check"),
    ("gitlab", "missing-required-check"),
    ("github", "update-adds-required-check"),
    ("gitlab", "update-adds-required-check"),
    ("github", "skipped-required"),
    ("gitlab", "skipped-required"),
    ("github", "base-already-updated"),
    ("gitlab", "base-already-updated"),
    ("github", "merge-commit-on-update"),
    ("gitlab", "merge-commit-on-update"),
    ("github", "record-subject-non-debt"),
    ("gitlab", "record-subject-non-debt"),
    ("gitlab", "allow-failure-only"),
    ("gitlab", "required-allow-failure"),
    ("github", "self-targeted-branch"),
    ("github", "base-api-error"),
]


def _github_tamper_checks(case: str) -> list[dict[str, str]]:
    if case == "canceled-only":
        return [{"name": "ci", "status": "COMPLETED", "conclusion": "CANCELLED"}]
    if case == "canceled-required-beside-failure":
        return [
            {"name": "ci", "status": "COMPLETED", "conclusion": "CANCELLED"},
            {"name": "extra", "status": "COMPLETED", "conclusion": "FAILURE"},
        ]
    if case == "missing-required-check":
        return [{"name": "extra", "status": "COMPLETED", "conclusion": "FAILURE"}]
    if case == "skipped-required":
        return [
            {"name": "ci", "status": "COMPLETED", "conclusion": "SKIPPED"},
            {"name": "extra", "status": "COMPLETED", "conclusion": "FAILURE"},
        ]
    return [{"name": "ci", "status": "COMPLETED", "conclusion": "FAILURE"}]


def _gitlab_tamper_jobs(case: str) -> list[dict[str, object]]:
    if case == "canceled-only":
        return [{"id": 101, "name": "ci", "status": "canceled"}]
    if case == "canceled-required-beside-failure":
        return [
            {"id": 101, "name": "ci", "status": "canceled"},
            {"id": 102, "name": "extra", "status": "failed"},
        ]
    if case == "missing-required-check":
        return [{"id": 102, "name": "extra", "status": "failed"}]
    if case == "skipped-required":
        return [
            {"id": 101, "name": "ci", "status": "skipped"},
            {"id": 102, "name": "extra", "status": "failed"},
        ]
    if case == "allow-failure-only":
        return [
            {"id": 101, "name": "ci", "status": "success"},
            {"id": 102, "name": "opt-lint", "status": "failed", "allow_failure": True},
        ]
    if case == "required-allow-failure":
        return [{"id": 101, "name": "ci", "status": "failed", "allow_failure": True}]
    return [{"id": 101, "name": "ci", "status": "failed"}]


@pytest.mark.parametrize(("forge_kind", "case"), TAMPER_CASES)
def test_tampered_or_invalid_update_refuses_base_blocked(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, forge_kind: str, case: str
) -> None:
    same_rev_debt = case == "same-rev-first-debt"
    debt_payload: object = BASE_DEBT if same_rev_debt else UPDATE_DEBT
    if case == "waiting-debt-mark":
        debt_payload = json.dumps({**BASE_DEBT, "pending": "main"}, indent=2) + "\n"
    elif case == "invalid-debt-schedule":
        debt_payload = {**UPDATE_DEBT, "schedules": [{"total": 99, "prs": 0}]}
    bump_ruff = case not in {"deleted-debt-file", "unchanged-gate-debt"}
    repo, base_sha, update_sha = _make_repo(
        tmp_path,
        monkeypatch,
        forge_kind=forge_kind,
        with_debt=not same_rev_debt,
        upgrade=not same_rev_debt,
        debt_payload=debt_payload,
        extra_setup=case,
        bump_ruff=bump_ruff,
    )
    reported_sha = "f" * 40 if case == "head-sha-mismatch" else update_sha
    if forge_kind == "github":
        _mock_github(
            monkeypatch,
            reported_sha,
            update_checks=_github_tamper_checks(case),
            base_checks=[
                {"id": 10, "name": "ci", "status": "completed", "conclusion": "failure"}
            ],
            task_head_ref=BRANCH if case == "self-targeted-branch" else "fix/repair",
            api_error=case == "base-api-error",
        )
        task_url = GH_TASK
    else:
        _mock_gitlab(
            monkeypatch,
            base_sha,
            reported_sha,
            update_jobs=_gitlab_tamper_jobs(case),
            base_jobs=[{"id": 201, "name": "ci", "status": "failed"}],
            update_pipeline_status=(
                "canceled" if case == "canceled-pipeline-with-failure" else "failed"
            ),
        )
        task_url = GL_TASK
    assert update_pr.base_blocked(repo, task_url) is None


def test_real_verified_update_passes_and_amended_install_refuses(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = feature
    skill = ".agents/skills/client-report"
    deleted = git(target, "ls-files", "--", skill).splitlines()
    git(target, "switch", "-q", "main")
    (target / "scripts").mkdir(exist_ok=True)
    (target / "scripts/ci_paths.py").write_text(
        "PATHS = [\n"
        + "".join(f'    "{item}",\n' for item in [*deleted, ".hooks/hard-eng.py"])
        + "]\n"
    )
    commit(target, "track skill paths")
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
    (fixing / "scripts/ci_paths.py").write_text(
        'PATHS = [\n    ".hooks/hard-eng.py",\n]\n'
    )
    commit(fixing, "drop retired skill paths")
    head_sha = git(fixing, "rev-parse", "HEAD")
    git(fixing, "-c", "core.hooksPath=/dev/null", "push", "-q", "origin", BRANCH)
    _mock_github(monkeypatch, head_sha)
    assert update_pr.base_blocked(target, GH_TASK) == (GH_UPDATE, "main")

    workflow = fixing / ".agents/skills/he/references/workflow.md"
    workflow.write_text(workflow.read_text() + "\ntampered line\n")
    git(fixing, "add", str(workflow.relative_to(fixing)))
    git(fixing, "commit", "-q", "--amend", "--no-edit")
    tampered_sha = git(fixing, "rev-parse", "HEAD")
    git(
        fixing,
        "-c",
        "core.hooksPath=/dev/null",
        "push",
        "-q",
        "--force",
        "origin",
        BRANCH,
    )
    _mock_github(monkeypatch, tampered_sha)
    assert update_pr.base_blocked(target, GH_TASK) is None


def test_update_pr_rebuilds_stale_pure_same_revision_repair_after_base_moves(
    feature: tuple[Path, Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    _, target, remote = feature
    use_fake_gh(monkeypatch)
    (target / "appwrite.config.json").write_text("{}\n")
    commit(target, "plan backend")
    git(target, "-c", "core.hooksPath=/dev/null", "push", "-q", "origin", "HEAD:main")
    monkeypatch.setattr(update, "latest_verified", Mock(return_value=None))
    update_runner.locked_update(target, repair=True)
    assert publish(target, monkeypatch) == 0
    old_head = git(remote, "rev-parse", BRANCH)

    git(target, "switch", "-q", "--detach", "origin/main")
    (target / "repair.txt").write_text("base repair\n")
    base_repair = commit(target, "repair base check")
    git(target, "-c", "core.hooksPath=/dev/null", "push", "-q", "origin", "HEAD:main")
    assert publish(target, monkeypatch) == 0
    new_head = git(remote, "rev-parse", BRANCH)
    assert new_head != old_head
    assert git(target, "merge-base", "--is-ancestor", base_repair, new_head) == ""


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
        tmp_path, monkeypatch, forge_kind=forge_kind, with_debt=True, upgrade=True
    )
    if forge_kind == "gitlab":
        _mock_gitlab(monkeypatch, base_sha, update_sha)
        pr_url = GL_TASK
    else:
        _mock_github(monkeypatch, update_sha)
        pr_url = GH_TASK
    shipment = Shipment(
        root=repo,
        plan=None,
        pr_url=pr_url,
        repository="fixture/project",
        remote="origin",
        remote_url=str(tmp_path / "origin.git"),
        branch="fix/repair",
        head_sha=git(repo, "rev-parse", "HEAD"),
        base="main",
        merged_sha=None,
        delivery_target="Merge",
        opened_at="2026-12-05T12:00:00Z",
    )
    proof = Mock(return_value=(replace(shipment), False))
    review = Mock(side_effect=ReviewGateReached)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    monkeypatch.setattr(
        update, "newer_revisions", Mock(return_value=(NEWER_REV, NEW_REV))
    )
    monkeypatch.setattr(ship_actions, "stage_proof", proof)
    monkeypatch.setattr(ship_actions, "pass_review", review)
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
    repo, _, update_sha = _make_repo(
        tmp_path, monkeypatch, forge_kind="github", with_debt=False, upgrade=True
    )
    _mock_github(
        monkeypatch,
        update_sha,
        base_checks=[
            {"id": 10, "name": "ci", "status": "completed", "conclusion": "failure"}
        ],
    )
    note_base = update_notices.base_first_note(repo, NEW_REV, GH_TASK)
    assert note_base is not None
    assert "fails only on checks that also fail on origin/main" in note_base
    assert f"After it merges, run `{update_runner.UPDATE_COMMAND}`" in note_base

    _mock_github(monkeypatch, update_sha)
    note_upgrade = update_notices.base_first_note(repo, NEW_REV, GH_TASK)
    assert note_upgrade is not None
    assert "newer Hard Eng revision" in note_upgrade
    assert f"After it merges, run `{update_runner.UPDATE_COMMAND}`" in note_upgrade
