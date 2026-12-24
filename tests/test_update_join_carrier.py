"""A repair ships ahead of a failing join that brings the newer Hard Eng release into the shipping base (#1441)."""

from __future__ import annotations

import json
import subprocess
from dataclasses import dataclass
from pathlib import Path
from unittest.mock import Mock

import forge
import gitlab_tools
import pytest
import ship_record
import shipping
import update
import update_pr
from conftest import commit, default_policy, git
from test_base_blocked import (
    GH_TASK,
    GL_ENC,
    GL_HOST,
    GL_PROJECT,
    GL_TASK,
    NEW_REV,
    NEWER_REV,
    OLD_REV,
    _job,
    _run,
)
from test_gitlab_ship import _api_router
from test_update_carriers import CANCELLED, PASSED, RUNNING, Checks, refused, releases

JOIN = "chore/join-main"
GH_JOIN = "https://github.com/fixture/project/pull/7"
GL_JOIN = f"https://{GL_HOST}/{GL_PROJECT}/-/merge_requests/21"
FAILED = Checks([_run(100, "ci", "failure", suite=50)], [_job(101, "ci", "failed")])
MISSING = Checks(
    [_run(100, "extra", "failure", suite=50)], [_job(101, "extra", "failed")]
)


@dataclass(frozen=True)
class Case:
    checks: Checks = FAILED
    edit: str = ""
    later: str = ""
    branch: str = JOIN
    fork: bool = False
    task_into: str = "develop"
    newest: str = NEWER_REV
    before: str = NEW_REV


def push_change(root: Path, branch: str, file: str, text: str, subject: str) -> str:
    git(root, "switch", "-q", branch)
    (root / file).write_text(text)
    commit(root, subject)
    git(root, "push", "-q", "origin", branch)
    return git(root, "rev-parse", "HEAD")


def marker(revision: str) -> str:
    return json.dumps({"revision": revision}) + "\n"


def make_join(other: Path, edit: str) -> None:
    """The branch that merges main into develop, with this kind of conflict or own edit."""
    if edit == "conflict":
        push_change(other, "main", "app.py", "VALUE = 3\n", "value on main")
        push_change(other, "develop", "app.py", "VALUE = 4\n", "value on develop")
    if edit == "deletion":
        push_change(other, "main", "app.py", "VALUE = 3\n", "value on main")
        git(other, "switch", "-q", "develop")
        git(other, "rm", "-q", "app.py")
        commit(other, "develop drops the file")
        git(other, "push", "-q", "origin", "develop")
    git(other, "switch", "-qc", JOIN)
    join = ["git", "merge", "-q", "--no-ff", "--no-commit", "-X", "ours", "main"]
    subprocess.run(join, cwd=other, check=edit != "deletion", capture_output=True)
    if edit == "deletion":
        git(other, "rm", "-q", "app.py")
    if edit == "hooks":
        (other / ".hooks/extra.py").write_text("EDITED = 1\n")
    if edit == "merge":
        (other / "app.py").write_text("EDITED = 1\n")
    commit(other, "Merge main into develop")
    if edit == "commit":
        (other / "own.py").write_text("OWN = 1\n")
        commit(other, "own work")


def joined_project(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, forge_kind: str, case: Case
) -> tuple[Path, Path, str]:
    """A project that ships to develop, whose default branch main took the new release; a clone with a repair, the clone that made the join, and the head of the join."""
    bare, other, repo = (tmp_path / name for name in ("origin.git", "other", "work"))
    git(tmp_path, "init", "--bare", "-q", "-b", "main", str(bare))
    git(tmp_path, "init", "-q", "-b", "main", str(other))
    git(other, "remote", "add", "origin", str(bare))
    policy = {**default_policy(), "base": "develop", "checks": ["ci"]}
    policy["forge"] = forge_kind
    gates: dict[str, object] = {"shared": [], "packages": [], "shipping": policy}
    (other / "hard-eng.gates.json").write_text(json.dumps(gates) + "\n")
    (other / ".hooks").mkdir()
    (other / update.SOURCE_FILE).write_text(marker(OLD_REV))
    (other / "app.py").write_text("VALUE = 1\n")
    for key, value in (("user.name", "Fixture"), ("user.email", "f@example.test")):
        git(other, "config", key, value)
    commit(other, "install")
    git(other, "branch", "develop")
    push_change(other, "main", update.SOURCE_FILE, marker(NEW_REV), "Update Hard Eng")
    push_change(other, "develop", "work.py", "WORK = 1\n", "work on develop")
    git(tmp_path, "clone", "-q", str(bare), str(repo))
    for key, value in (("user.name", "Fixture"), ("user.email", "f@example.test")):
        git(repo, "config", key, value)
    git(repo, "switch", "-qc", "fix/repair", "origin/develop")
    (repo / "app.py").write_text("VALUE = 2\n")
    commit(repo, "repair")
    make_join(other, case.edit)
    git(other, "push", "-q", "origin", JOIN)
    if case.edit == "back-merge":
        git(other, "switch", "-q", "main")
        git(other, "merge", "-q", "--no-edit", "develop")
        git(other, "push", "-q", "origin", "main")
    head = git(other, "rev-parse", "main" if case.branch == "main" else JOIN)
    if case.later:
        push_change(other, case.later, "later.py", "LATER = 1\n", "later work")
    if forge_kind == "github":
        use_github(monkeypatch, head, case)
    else:
        use_gitlab(monkeypatch, head, case)
    releases(monkeypatch, case.newest, case.before)
    return repo, other, head


def use_github(monkeypatch: pytest.MonkeyPatch, head: str, case: Case) -> None:
    opened = {
        "url": GH_JOIN,
        "headRefOid": head,
        "headRefName": case.branch,
        "isCrossRepository": case.fork,
        "baseRefName": "develop",
    }
    task = {
        "baseRefName": case.task_into,
        "headRefName": "fix/repair",
        "isCrossRepository": False,
    }
    run = {
        "workflow_id": 7,
        "event": "pull_request",
        "head_branch": case.branch,
        "check_suite_id": 50,
    }

    def gh(_root: Path, *args: str) -> str:
        if args[:2] == ("pr", "list"):
            return json.dumps([] if "--head" in args else [opened])
        if args[:2] == ("pr", "view"):
            return json.dumps(task)
        endpoint = args[-1]
        if "/actions/runs" in endpoint:
            return json.dumps([{"total_count": 1, "workflow_runs": [run]}])
        if "/status" in endpoint:
            return json.dumps([{"sha": head, "total_count": 0, "statuses": []}])
        assert f"/commits/{head}/check-runs" in endpoint
        runs = [{"head_sha": head, **entry} for entry in case.checks.github]
        return json.dumps([{"total_count": len(runs), "check_runs": runs}])

    monkeypatch.setattr(shipping, "gh", gh)
    monkeypatch.setattr(update_pr, "gh", gh)
    monkeypatch.setattr(
        shipping, "origin_repository", Mock(return_value="fixture/project")
    )


def use_gitlab(monkeypatch: pytest.MonkeyPatch, head: str, case: Case) -> None:
    project = f"projects/{GL_ENC}"
    opened = {
        "iid": 21,
        "state": "opened",
        "source_branch": case.branch,
        "target_branch": "develop",
        "source_project_id": 99 if case.fork else 10,
        "target_project_id": 10,
        "sha": head,
        "web_url": GL_JOIN,
    }
    task = {
        **opened,
        "iid": 19,
        "source_branch": "fix/repair",
        "source_project_id": 10,
        "target_branch": case.task_into,
        "web_url": GL_TASK,
    }
    router = _api_router(
        {
            project: {"id": 10, "ci_config_path": None},
            f"{project}/merge_requests/19": task,
            f"{project}/merge_requests/21/pipelines": [
                {"id": 500, "sha": head, "status": "failed"}
            ],
            f"{project}/merge_requests": [opened],
            f"{project}/pipelines/500/jobs": case.checks.gitlab,
        },
        [],
    )
    origin = Mock(return_value=(GL_HOST, GL_PROJECT))
    for module in (forge, gitlab_tools):
        monkeypatch.setattr(module, "glab", router)
        monkeypatch.setattr(module, "gitlab_origin", origin)


TASKS = {"github": (GH_TASK, GH_JOIN), "gitlab": (GL_TASK, GL_JOIN)}


@pytest.mark.parametrize("forge_kind", ["github", "gitlab"])
@pytest.mark.parametrize("edit", ["", "conflict", "deletion"])
def test_a_repair_ships_ahead_of_a_failing_join_that_brings_the_release(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, forge_kind: str, edit: str
) -> None:
    repo, _, _ = joined_project(tmp_path, monkeypatch, forge_kind, Case(edit=edit))
    task, join = TASKS[forge_kind]
    assert update.freshness_notice(repo, "2026-12-05T12:00:00Z", task) == (
        f"Hard Eng: newer verified revision {NEW_REV} came before this PR opened. {join} "
        "joins main into develop, brings that revision and fails its checks, so this "
        "repair ships first. After it merges, merge origin/develop into "
        f"{JOIN} and push it: its checks then run on the repair."
    )


REFUSALS = {
    "the checks still run": Case(RUNNING),
    "the checks passed": Case(PASSED),
    "a check was cancelled": Case(CANCELLED),
    "a required check has no result": Case(MISSING),
    "the join holds a commit of its own": Case(edit="commit"),
    "the join edits the installed hooks": Case(edit="hooks"),
    "the join edits a file inside its merge commit": Case(edit="merge"),
    "the shipping base moved on": Case(later="develop"),
    "the default branch moved on": Case(later="main"),
    "the join is the default branch itself": Case(branch="main"),
    "the join is the default branch, which holds the shipping base": Case(
        branch="main", edit="back-merge"
    ),
    "the join comes from a fork": Case(fork=True),
    "the task goes into another branch": Case(task_into="main"),
    "the join brings another release": Case(newest="d" * 40, before="c" * 40),
}


@pytest.mark.parametrize("forge_kind", ["github", "gitlab"])
@pytest.mark.parametrize("cause", REFUSALS)
def test_a_join_that_is_no_failing_carrier_still_refuses(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, forge_kind: str, cause: str
) -> None:
    repo, _, _ = joined_project(tmp_path, monkeypatch, forge_kind, REFUSALS[cause])
    assert refused(repo, TASKS[forge_kind][0])


@dataclass(frozen=True)
class Joining:
    head_sha: str
    head_ref: str = JOIN
    base_ref: str = "develop"
    rebaseable: bool | None = False
    default_branch: str | None = "main"


def test_the_printed_step_keeps_the_join_a_join_that_holds_the_repair(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, other, _ = joined_project(tmp_path, monkeypatch, "github", Case())
    assert update.freshness_notice(repo, "2026-12-05T12:00:00Z", GH_TASK)
    repair = git(repo, "rev-parse", "HEAD")
    git(repo, "push", "-q", "origin", "HEAD:develop")
    git(other, "fetch", "-q", "origin")
    git(other, "switch", "-q", JOIN)
    git(other, "merge", "-q", "--no-edit", "origin/develop")
    joined = git(other, "rev-parse", "HEAD")
    assert ship_record.is_join(other, Joining(joined), "main")
    assert git(other, "merge-base", repair, joined) == repair
