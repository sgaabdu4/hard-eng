"""#1256: a pull request run compares with the base tip that its merge commit holds, not with an older base of the event."""

import json
import subprocess
import sys
from pathlib import Path
from types import ModuleType
from typing import NamedTuple
from unittest.mock import Mock

import debt_rules
import gate_config
import gitleaks_scan
import pytest
from ci_setup import push_base
from conftest import commit, git
from plan_order import order_problem
from test_plan_order import FIX, PLAN, TEST, fix_plan, write

TAX = "def test_tax():\n    assert True\n"
OWN = "branch.txt"
KNOWN = {"GITHUB_ACTIONS": "true", "GITHUB_EVENT_NAME": "pull_request"}
MERGED = {
    "GITLAB_CI": "true",
    "CI_PIPELINE_SOURCE": "merge_request_event",
    "CI_MERGE_REQUEST_EVENT_TYPE": "merged_result",
}


class Request(NamedTuple):
    stale: str
    tip: str
    head: str
    merge: str


def land(root: Path, hour: int, *steps: tuple[str, str]) -> str:
    with pytest.MonkeyPatch.context() as clock:
        for name in ("GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"):
            clock.setenv(name, f"2026-01-02T{hour:02}:00:00Z")
        for name, text in steps:
            write(root, name, text)
            commit(root, f"{git(root, 'branch', '--show-current')}: {name}")
    return git(root, "rev-parse", "HEAD")


def request(
    root: Path, landed: list[tuple[str, str]], own: list[tuple[str, str]]
) -> Request:
    """Two branches from one base. `own` is the older work of the pull request, and `landed` is on the base branch since then; the checkout is the merge of the request into the new base tip."""
    stale = land(root, 1, (FIX, "TOTAL = 0\n\n\n\n\nLAST = 0\n"))
    git(root, "switch", "-qc", "task")
    head = land(root, 2, *own)
    git(root, "switch", "-qc", "develop", stale)
    tip = land(root, 3, *landed)
    git(root, "switch", "-q", "--detach", tip)
    git(root, "merge", "-q", "--no-ff", "-m", "Merge task into develop", head)
    return Request(stale, tip, head, git(root, "rev-parse", "HEAD"))


def as_run(monkeypatch: pytest.MonkeyPatch, facts: dict[str, str], sha: str) -> None:
    name = "GITHUB_SHA" if "GITHUB_ACTIONS" in facts else "CI_COMMIT_SHA"
    for key, value in {**facts, name: sha}.items():
        monkeypatch.setenv(key, value)


ORDERED = [
    (PLAN, fix_plan()),
    (TEST, TAX),
    (FIX, "TOTAL = 1\n\n\n\n\nLAST = 0\n"),
]
OWN_FIX = [(FIX, "TOTAL = 0\n\n\n\n\nLAST = 1\n")]


def test_a_merge_checkout_with_a_stale_base_refuses_no_landed_plan(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    made = request(repository, ORDERED, OWN_FIX)
    as_run(monkeypatch, KNOWN, made.merge)
    assert order_problem(repository, push_base(repository, made.stale)) is None


def test_a_merge_checkout_still_refuses_the_wrong_order_of_its_own_branch(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    late = [ORDERED[0], ORDERED[2], ORDERED[1]]
    made = request(repository, [("landed.txt", "other work\n")], late)
    as_run(monkeypatch, KNOWN, made.merge)
    with pytest.raises(ValueError, match=f"{PLAN}: regression first .*{TEST}"):
        order_problem(repository, push_base(repository, made.stale))


@pytest.mark.parametrize("facts", [KNOWN, MERGED], ids=["github", "gitlab"])
def test_the_base_moves_only_for_a_request_merge_that_holds_a_newer_tip(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    facts: dict[str, str],
) -> None:
    """The four facts of the plan: each one that does not hold leaves the base as it was given."""
    made = request(repository, [("landed.txt", "one\n")], [(OWN, "own\n")])
    as_run(monkeypatch, facts, made.merge)
    assert push_base(repository, made.stale) == made.tip
    said = capsys.readouterr().err
    assert said == (
        f"Request base {made.stale[:12]} is older than the base tip {made.tip[:12]} "
        "in the merge commit that this run checks; checking changes since that tip.\n"
    )
    for given in (made.tip, made.head, "HEAD", "b" * 40, "missing", "", None):
        assert push_base(repository, given) == given
    as_run(monkeypatch, facts, made.stale)
    assert push_base(repository, made.stale) == made.stale
    git(repository, "switch", "-q", "task")
    as_run(monkeypatch, facts, made.head)
    assert push_base(repository, made.stale) == made.stale
    assert capsys.readouterr().err == ""


@pytest.mark.parametrize(
    "facts",
    [
        {},
        {**KNOWN, "GITHUB_EVENT_NAME": "push"},
        {**KNOWN, "GITHUB_EVENT_NAME": "pull_request_target"},
        {**MERGED, "CI_MERGE_REQUEST_EVENT_TYPE": "detached"},
        {**MERGED, "CI_MERGE_REQUEST_EVENT_TYPE": "merge_train"},
    ],
)
def test_a_branch_that_merged_its_base_keeps_the_given_base_outside_a_request_run(
    repository: Path, monkeypatch: pytest.MonkeyPatch, facts: dict[str, str]
) -> None:
    """The first parent of such a merge is the branch's own work, which a moved base would skip."""
    made = request(repository, [("landed.txt", "one\n")], [(OWN, "own\n")])
    as_run(monkeypatch, facts, made.merge)
    assert push_base(repository, made.stale) == made.stale


def test_a_run_that_checks_no_request_asks_git_nothing(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(subprocess, "run", Mock(side_effect=AssertionError))
    assert push_base(repository, "develop") == "develop"


def test_the_check_and_impact_select_only_the_packages_of_the_request(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """The landed change is in package `landed`, whose gate fails; the request changes only a document."""
    monkeypatch.setattr(gate_config, "validate_required_checks", Mock())
    fails = {"name": "fails", "command": [sys.executable, "-c", "raise SystemExit(1)"]}
    passes = {"name": "passes", "command": [sys.executable, "-c", "pass"]}
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps(
            {
                "packages": [{"path": "landed", "checks": [fails], "depends_on": []}],
                "shared": [passes],
            }
        )
    )
    commit(tmp_path, "gates")
    made = request(
        tmp_path, [("landed/code.py", "VALUE = 1\n")], [("README.md", "New words\n")]
    )
    as_run(monkeypatch, KNOWN, made.merge)
    capsys.readouterr()
    assert runner.impact(made.stale) == 0
    assert "docs_only=true\n" in capsys.readouterr().out
    assert runner.check(base=made.stale, verify_plan=False) == 0
    assert "landed/fails" not in capsys.readouterr().out


def test_the_history_scan_and_the_added_lines_start_at_the_base_tip(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    made = request(repository, [("landed.txt", "one\n")], [(OWN, "own\n")])
    as_run(monkeypatch, KNOWN, made.merge)
    base = push_base(repository, made.stale)
    assert base is not None
    assert set(debt_rules.added_places(repository, base)) == {OWN}
    full = ["gitleaks", "git", ".", "--log-opts=--all"]
    named = gitleaks_scan.new_commits_command(full, base)
    ran = gitleaks_scan.history_range("secrets-history", named, repository)
    assert ran == [*full[:3], f"--log-opts={made.tip}..HEAD"]
