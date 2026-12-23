"""On GitLab CI a release request and the push on the default branch after its merge judge only what the shipping base lacks; a task request, another branch, a fork, another project or host and a first push keep the whole range."""

import json
from pathlib import Path

import pytest
from conftest import commit, default_policy, git
from test_plan_order import FIX, PLAN, TEST, fix_plan, plan, write
from test_plan_order_release import (
    RULES,
    TAX,
    covered,
    landed,
    last_release,
    late,
    uncovered,
    verdicts,
)

HOST = "code.example.org"
PROJECT = "base/example"
ORIGIN = f"https://gitlab-ci-token:job-token@{HOST}:8443/{PROJECT}.git"
ZERO = "0" * 40
PREVIEW = json.dumps({"shipping": {**default_policy(), "base": "preview"}})
REQUEST = (
    "CI_MERGE_REQUEST_IID",
    "CI_MERGE_REQUEST_TARGET_BRANCH_NAME",
    "CI_MERGE_REQUEST_PROJECT_PATH",
)


def two_requests(root: Path, *first: tuple[str, str]) -> tuple[str, list[str]]:
    """The last release, any `first` commits, then request A into the shipping base that changes the fixed file, then request B whose Regression test comes before its fix."""
    main = last_release(root, ORIGIN, *first)
    made = []
    for name, text in (
        ("features/other/PLAN.md", plan()),
        (FIX, "TOTAL = 0\nOTHER = 1\n"),
        (PLAN, fix_plan()),
        (TEST, TAX),
        (FIX, "TOTAL = 1\nOTHER = 1\n"),
    ):
        write(root, name, text)
        made.append(commit(root, f"request into develop: {name}"))
    git(root, "switch", "-q", "--detach")
    return main, made


def gitlab_run(
    monkeypatch: pytest.MonkeyPatch, project: str = PROJECT, host: str = HOST
) -> None:
    monkeypatch.setenv("GITLAB_CI", "true")
    monkeypatch.setenv("CI_SERVER_HOST", host)
    monkeypatch.setenv("CI_PROJECT_PATH", project)


def gitlab_request(
    monkeypatch: pytest.MonkeyPatch,
    target: str = "main",
    project: str = PROJECT,
    host: str = HOST,
) -> None:
    """A merge request pipeline of `project` into `target`."""
    gitlab_run(monkeypatch, project, host)
    monkeypatch.setenv("CI_PIPELINE_SOURCE", "merge_request_event")
    monkeypatch.delenv("CI_COMMIT_BRANCH", raising=False)
    monkeypatch.setenv("CI_COMMIT_BEFORE_SHA", ZERO)
    for name, value in zip(REQUEST, ("7", target, project), strict=True):
        monkeypatch.setenv(name, value)


def gitlab_push(
    monkeypatch: pytest.MonkeyPatch, branch: str, before: str, project: str = PROJECT
) -> None:
    """A branch pipeline of a push to `branch` whose tip was `before`."""
    gitlab_run(monkeypatch, project)
    monkeypatch.setenv("CI_PIPELINE_SOURCE", "push")
    for name in REQUEST:
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv("CI_COMMIT_BRANCH", branch)
    monkeypatch.setenv("CI_COMMIT_BEFORE_SHA", before)


def test_a_gitlab_release_request_does_not_judge_again_what_the_shipping_base_holds(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main, made = two_requests(repository)
    git(repository, "update-ref", "refs/remotes/origin/develop", made[-1])
    found = [late(repository, main, monkeypatch)]
    found.append([text == "" for text in verdicts(repository, made[1], monkeypatch)])
    gitlab_request(monkeypatch)
    found.append([text == "" for text in verdicts(repository, main, monkeypatch)])
    assert found == [[True, True], [True, True], [True, True]]


def test_the_gitlab_push_on_the_default_branch_after_the_release_merge_passes(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main, made = two_requests(repository)
    git(repository, "update-ref", "refs/remotes/origin/develop", made[-1])
    git(repository, "switch", "-q", "--detach", main)
    git(repository, "merge", "-q", "--no-ff", "-m", "Merge develop into main", made[-1])
    git(repository, "update-ref", "refs/remotes/origin/main", "HEAD")
    found = [late(repository, main, monkeypatch)]
    gitlab_push(monkeypatch, "main", main)
    found.append([text == "" for text in verdicts(repository, main, monkeypatch)])
    assert found == [[True, True], [True, True]]


def test_a_gitlab_task_request_or_push_into_the_shipping_base_judges_the_whole_range(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main, made = two_requests(repository)
    git(repository, "update-ref", "refs/remotes/origin/develop", made[-1])
    gitlab_request(monkeypatch, "develop")
    found = [late(repository, main, monkeypatch)]
    gitlab_push(monkeypatch, "develop", main)
    found.append(late(repository, main, monkeypatch))
    assert found == [[True, True], [True, True]]


def test_a_gitlab_request_from_another_branch_into_the_default_branch_judges_its_own_commits(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main, made = two_requests(repository)
    git(repository, "update-ref", "refs/remotes/origin/develop", made[0])
    gitlab_request(monkeypatch)
    assert late(repository, main, monkeypatch) == [True, True]


def test_a_gitlab_fork_another_project_or_another_host_judges_the_whole_range(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main, made = two_requests(repository)
    git(repository, "update-ref", "refs/remotes/origin/develop", made[-1])
    found = []
    gitlab_request(monkeypatch)
    git(repository, "remote", "set-url", "origin", f"https://{HOST}/fork/example.git")
    monkeypatch.setenv("CI_PROJECT_PATH", "fork/example")
    found.append(late(repository, main, monkeypatch))
    git(repository, "remote", "set-url", "origin", ORIGIN)
    gitlab_request(monkeypatch, project="other/example")
    found.append(late(repository, main, monkeypatch))
    gitlab_request(monkeypatch, host="gitlab.com")
    found.append(late(repository, main, monkeypatch))
    gitlab_request(monkeypatch)
    monkeypatch.delenv("CI_MERGE_REQUEST_PROJECT_PATH")
    found.append(late(repository, main, monkeypatch))
    gitlab_push(monkeypatch, "main", main, "other/example")
    found.append(late(repository, main, monkeypatch))
    assert found == [[True, True]] * 5


def test_a_parent_pipeline_for_a_fork_request_judges_the_requests_own_commits(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main, made = two_requests(repository)
    git(repository, "update-ref", "refs/remotes/origin/develop", made[0])
    gitlab_request(monkeypatch)
    monkeypatch.setenv("CI_MERGE_REQUEST_SOURCE_PROJECT_PATH", "fork/example")
    assert late(repository, main, monkeypatch) == [True, True]


def test_a_first_gitlab_push_gets_no_shipped_scope(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gitlab_ci import gitlab_push_base
    from ship_record import shipped_scope

    main, made = two_requests(repository)
    git(repository, "update-ref", "refs/remotes/origin/develop", made[-1])
    gitlab_push(monkeypatch, "main", main)
    found = [shipped_scope(repository) is not None]
    gitlab_push(monkeypatch, "main", ZERO)
    parent = git(repository, "rev-parse", "HEAD^")
    found += [shipped_scope(repository), gitlab_push_base(repository, ZERO) == parent]
    assert found == [True, None, True]


def test_a_gitlab_branch_does_not_pick_the_policy_it_is_judged_by(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main, _ = two_requests(repository)
    write(repository, "hard-eng.gates.json", PREVIEW)
    commit(repository, "the branch names its own shipping base")
    git(repository, "update-ref", "refs/remotes/origin/preview", "HEAD")
    git(repository, "update-ref", "refs/remotes/origin/develop", main)
    gitlab_request(monkeypatch)
    found = [late(repository, main, monkeypatch)]
    gitlab_push(monkeypatch, "main", main)
    found.append(late(repository, main, monkeypatch))
    assert found == [[True, True], [True, True]]


def test_the_gitlab_policy_comes_from_the_event_not_the_range_base(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main, made = two_requests(repository, ("hard-eng.gates.json", PREVIEW))
    point = git(repository, "rev-parse", made[0] + "^")
    git(repository, "update-ref", "refs/remotes/origin/develop", made[-1])
    gitlab_request(monkeypatch)
    found = [[text == "" for text in verdicts(repository, point, monkeypatch)]]
    gitlab_push(monkeypatch, "main", main)
    found.append([text == "" for text in verdicts(repository, point, monkeypatch)])
    assert found == [[True, True], [True, True]]


@pytest.mark.parametrize("rule", RULES)
def test_a_gitlab_release_request_does_not_judge_again_a_landed_test_or_screen(
    repository: Path, monkeypatch: pytest.MonkeyPatch, rule: str
) -> None:
    main, _ = landed(repository, ORIGIN, rule)
    gitlab_request(monkeypatch)
    found = [verdicts(repository, main, monkeypatch)]
    covered(repository, rule)
    found.append(verdicts(repository, main, monkeypatch))
    gitlab_push(monkeypatch, "main", main)
    found.append(verdicts(repository, main, monkeypatch))
    assert found == [["", ""]] * 3


@pytest.mark.parametrize("rule", RULES)
def test_a_gitlab_release_request_still_judges_a_test_or_screen_that_the_shipping_base_lacks(
    repository: Path, monkeypatch: pytest.MonkeyPatch, rule: str
) -> None:
    main, made = landed(repository, ORIGIN, rule, mock=False)
    gitlab_request(monkeypatch, "develop")
    task = verdicts(repository, main, monkeypatch)
    gitlab_request(monkeypatch)
    own = uncovered(repository, rule)
    release = verdicts(repository, main, monkeypatch)
    found = [rule in text and made[0][:12] in text for text in task]
    found += [rule in text and own[:12] in text for text in release]
    assert found == [True] * 4
