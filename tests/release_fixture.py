"""The release rule fixtures and helpers that the release test files share: CI file texts, the refusal words, and the lines a refusal prints."""

import json
from pathlib import Path

import pytest
from conftest import default_policy
from release_deploys import release_hits

WORKFLOW = ".github/workflows/staging.yml"
PIPELINE = ".gitlab-ci.yml"
PR = "  push:\n    branches: [develop]\n  pull_request:\n"
MR_PIPELINE = (
    "workflow:\n  rules:\n"
    '    - if: $CI_PIPELINE_SOURCE == "merge_request_event"\n'
    '    - if: $CI_COMMIT_BRANCH == "develop"\n'
)
MR_RULE = '    - if: $CI_PIPELINE_SOURCE == "merge_request_event"\n'
NEVER_ON_RELEASE = (
    "    - if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == $CI_DEFAULT_BRANCH\n"
    "      when: never\n"
)
NEVER_ON_MAIN = (
    '    - if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"\n      when: never\n'
)
DONE = "; that commit already deployed to staging and ran its journeys on the `develop` push. "
UNREAD = ", and the reader cannot read its trigger or condition as one that stops such a request"
CHECKS = (
    ". If the job also runs checks that the release request needs, "
    "move the deploy steps to a job of their own first"
)
SHARED = (
    ". If another job shares the job's lines through an alias, `!reference`, `extends` "
    "or a template, change them so that only the jobs that must not run on the release "
    "request get the guard"
)
GITHUB_WORDS = (
    "Make `github.base_ref != 'main'` one top-level `&&` part of the job's whole condition, "
    "in a form that YAML loads" + SHARED + CHECKS
)
GITLAB_MOVE_FIX = (
    'Give it `rules:` whose first item is `if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"` '
    "with `when: never`, then rules that keep the pipelines it runs in and the `when` it runs with now, "
    "and remove its `only` and `except`, also those it takes from a template" + SHARED
)
NEEDS_UNREAD = ", and the reader cannot read its `needs`"
UNLOADED = "the reader cannot load this file, so it cannot tell which jobs a request into `main` starts; make the file load as YAML"


def chain(*jobs: str) -> str:
    names = [f"`{job}`" for job in jobs]
    return f". Change {', '.join(names[:-1])} and {names[-1]} together, as a job whose needed job is absent from the pipeline is an error"


def gates(base: str = "develop") -> str:
    return json.dumps(
        {"packages": [], "shared": [], "shipping": {**default_policy(), "base": base}}
    )


def github(
    triggers: str = PR,
    deploy_if: str = "",
    environment: str = "staging",
    extra: str = "",
) -> str:
    gate = f"    if: {deploy_if}\n" if deploy_if else ""
    return (
        f"on:\n{triggers}jobs:\n  deploy:\n    runs-on: ubuntu-latest\n{gate}"
        f"    environment: {environment}\n    steps:\n      - run: ./deploy.sh\n{extra}"
    )


def journeys(needs: str = "deploy", condition: str = "", name: str = "journeys") -> str:
    gate = f"    if: {condition}\n" if condition else ""
    return (
        f"  {name}:\n    needs: {needs}\n{gate}    runs-on: ubuntu-latest\n"
        "    steps:\n      - run: ./journeys.sh\n"
    )


def gitlab(job: str, pipeline: str = MR_PIPELINE, environment: str = "staging") -> str:
    return (
        f"{pipeline}deploy:\n  environment: {environment}\n  script: ./deploy.sh\n{job}"
    )


def request_hits(root: Path, ci: dict[str, str], gates_text: str = "") -> list[str]:
    """The release findings without the staging owner lines, which tests/test_release_staging_owner.py judges."""
    found = release_hits(root, ci, gates_text)
    return [hit for hit in found if "no one run owns staging" not in hit]


def hits(root: Path, name: str, text: str, base: str = "develop") -> list[str]:
    return request_hits(root, {name: text}, gates(base))


def refused_on_request(root: Path, name: str, text: str) -> tuple[list[str], str]:
    """Each refusal of the file up to its fix, and the host's words for a request."""
    way = "a pull request" if name == WORKFLOW else "a merge request"
    return [hit.split(DONE)[0] for hit in hits(root, name, text)], way


COMMIT_BRANCH = '    - if: $CI_COMMIT_BRANCH == "develop"\n'
ON_PUSH = '    - if: $CI_PIPELINE_SOURCE == "push"\n'


def on_default(monkeypatch: pytest.MonkeyPatch, default: str) -> None:
    monkeypatch.setenv("GITLAB_CI", "true")
    monkeypatch.setenv("CI_DEFAULT_BRANCH", default)


def staging_jobs(found: list[str]) -> list[str]:
    return [
        hit.split("`")[1]
        for hit in found
        if "` deploys to staging on " in hit
        or "` runs after the staging deploy job `" in hit
    ]


def released_root(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A project folder where no CI event or GitLab default branch names the release branch."""
    monkeypatch.delenv("GITHUB_EVENT_PATH", raising=False)
    monkeypatch.delenv("CI_DEFAULT_BRANCH", raising=False)
    monkeypatch.delenv("GITLAB_CI", raising=False)
    return tmp_path
