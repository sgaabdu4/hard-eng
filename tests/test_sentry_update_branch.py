"""The Sentry notice reads the update branch when that branch holds this commit."""

import json
from pathlib import Path

import local_stack_setup
import pytest
from conftest import git
from test_env_config import (
    SENTRY_DSN,
    _commit_all,
    _deploy_workflow,
    _make_clean_hosted_repo,
    _write,
)

SETTINGS = "environments/production.json"
STAGING = "environments/staging.json"
BOTH = "${{ inputs.target == 'staging' && 'staging' || 'production' }}"


def values(environment: str, dsn: str | None = SENTRY_DSN) -> str:
    sentry = {"dsn": dsn, "environment": environment}
    return json.dumps({"apiUrl": "https://x.example.com", "sentry": sentry}) + "\n"


def project(root: Path, deploys: str = "production") -> None:
    _make_clean_hosted_repo(root, with_staging=True)
    _deploy_workflow(root, deploys)
    _write(root, SETTINGS, values("production", None))
    _write(root, STAGING, values("staging", None))
    _commit_all(root, "deploy")


def notice(root: Path, capsys: pytest.CaptureFixture[str]) -> bool:
    capsys.readouterr()
    local_stack_setup.plan_local_stack(root, {})
    return "Sentry setup pending:" in capsys.readouterr().err


def commit_on(root: Path, branch: str, files: dict[str, str]) -> None:
    git(root, "switch", "-q", "-c", branch)
    for name, text in files.items():
        _write(root, name, text)
    _commit_all(root, "settings")
    git(root, "switch", "-q", "-")


@pytest.mark.parametrize(
    ("branch", "files", "deploys", "printed"),
    [
        ("hard-eng/update", {SETTINGS: values("production")}, "production", False),
        (
            "hard-eng/update",
            {SETTINGS: values("production"), STAGING: values("staging")},
            BOTH,
            False,
        ),
        ("hard-eng/update", {SETTINGS: values("production")}, BOTH, True),
        ("hard-eng/update", {"notes.txt": "x\n"}, "production", True),
        ("hard-eng/update", {SETTINGS: values("production", "")}, "production", True),
        ("hard-eng/update", {SETTINGS: values("staging")}, "production", True),
        ("hard-eng/update", {SETTINGS: "{not json\n"}, "production", True),
        ("hard-eng/update", {SETTINGS: "{}\n"}, "production", True),
        ("hard-eng/updates", {SETTINGS: values("production")}, "production", True),
        ("update", {SETTINGS: values("production")}, "production", True),
    ],
    ids=[
        "branch-has-the-dsn",
        "branch-has-each-dsn",
        "branch-has-one-of-two",
        "branch-without-a-dsn",
        "branch-with-an-empty-dsn",
        "branch-with-a-dsn-of-another-environment",
        "branch-with-bad-json",
        "branch-with-empty-settings",
        "near-branch-name",
        "other-branch",
    ],
)
def test_the_notice_reads_the_update_branch_head(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    branch: str,
    files: dict[str, str],
    deploys: str,
    printed: bool,
) -> None:
    project(tmp_path, deploys)
    assert notice(tmp_path, capsys)
    commit_on(tmp_path, branch, files)
    assert notice(tmp_path, capsys) is printed


def test_an_update_branch_that_lacks_this_commit_does_not_count(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    project(tmp_path)
    commit_on(tmp_path, "hard-eng/update", {SETTINGS: values("production")})
    _write(tmp_path, "src/later.txt", "later\n")
    _commit_all(tmp_path, "later")
    assert notice(tmp_path, capsys)


def test_a_tag_of_the_update_branch_name_does_not_count(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    project(tmp_path)
    commit_on(tmp_path, "side", {SETTINGS: values("production")})
    git(tmp_path, "tag", "hard-eng/update", "side")
    assert notice(tmp_path, capsys)
