"""Whole CI files in the shapes projects write, each with the verdict of its host."""

from pathlib import Path

import pytest
import release_deploys
from release_fixture import WORKFLOW, released_root
from test_production_conditions import (
    DEV_PUSH,
    DEV_REF,
    GITLAB,
    LAB_DEV,
    LAB_MAIN,
    LAB_PUSH,
    MAIN_REF,
    PULL,
    ways,
)

released = pytest.fixture(released_root)
ANY = "a push to any branch"
MAIN = "  push:\n    branches: [main]\n"
BOTH = "  push:\n    branches: [main, develop]\n"
REQUEST = "  pull_request:\n"
DISPATCH = "  workflow_dispatch:\n"
ENVIRONMENT = "    environment: production\n"
CHANGES = (
    "  changes:\n    runs-on: ubuntu-latest\n    outputs:\n"
    "      code: ${{ steps.f.outputs.code }}\n    steps:\n      - id: f\n"
    '        run: echo code=true >> "$GITHUB_OUTPUT"\n'
)
FAR = (
    "  test:\n    needs: changes\n    if: needs.changes.outputs.code == 'true'\n"
    "    runs-on: ubuntu-latest\n  build:\n    needs: test\n    runs-on: ubuntu-latest\n"
)
CONTINUED = f"    if: github.event_name == 'push'\n      && {MAIN_REF}\n" + ENVIRONMENT


def workflow(on: str, job: str, before: str = "") -> str:
    return (
        f"name: Deploy\non:\n{on}jobs:\n{before}  deploy:\n    runs-on: ubuntu-latest\n"
        f"{job}    steps:\n      - uses: actions/checkout@v4\n      - run: ./deploy.sh\n"
    )


def gated(condition: str) -> str:
    return f"    if: {condition}\n" + ENVIRONMENT


def picked(expression: str) -> str:
    return "    environment: ${{ " + expression + " }}\n"


def pipeline(rules: str, before: str = "") -> str:
    return (
        f"{before}deploy:\n  stage: deploy\n  script: ./deploy.sh\n"
        f"  environment:\n    name: production\n  rules:\n{rules}"
    )


def either_main(condition: str, more: str) -> str:
    return workflow(BOTH + more, gated(f"{MAIN_REF} || {condition}"))


FILES: dict[str, tuple[str, str, list[str]]] = {
    "comment-command": (
        WORKFLOW,
        either_main(
            "startsWith(github.event.comment.body, '/deploy')",
            "  issue_comment:\n    types: [created]\n",
        ),
        [],
    ),
    "release-tag": (
        WORKFLOW,
        either_main(
            "startsWith(github.event.release.tag_name, 'v')",
            "  release:\n    types: [published]\n",
        ),
        [],
    ),
    "dispatch-payload": (
        WORKFLOW,
        either_main(
            "contains(github.event.client_payload.env, 'prod')",
            "  repository_dispatch:\n",
        ),
        [],
    ),
    "event-list": (
        WORKFLOW,
        either_main(
            """contains(fromJSON('["workflow_dispatch","schedule"]'), github.event_name)""",
            DISPATCH,
        ),
        [],
    ),
    "event-prefix": (
        WORKFLOW,
        either_main("startsWith(github.event_name, 'workflow_')", DISPATCH),
        [],
    ),
    "event-list-with-push": (
        WORKFLOW,
        workflow(
            BOTH + DISPATCH,
            gated(
                """contains(fromJSON('["push","workflow_dispatch"]'), github.event_name)"""
            ),
        ),
        [DEV_PUSH],
    ),
    "develop-unless-skipped": (
        WORKFLOW,
        either_main(
            f"{DEV_REF} && !contains(github.event.head_commit.message, '[skip ci]')", ""
        ),
        [DEV_PUSH],
    ),
    "push-unless-deleted": (
        WORKFLOW,
        workflow(
            BOTH + DISPATCH,
            gated(
                "github.event_name == 'push' && !github.event.deleted"
                " || github.event_name == 'workflow_dispatch'"
            ),
        ),
        [DEV_PUSH],
    ),
    "develop-unless-scheduled": (
        WORKFLOW,
        either_main(
            f"({DEV_REF} && !(github.event_name == 'schedule'))",
            "  schedule:\n    - cron: '0 1 * * *'\n",
        ),
        [DEV_PUSH],
    ),
    "develop-unless-tag": (
        WORKFLOW,
        either_main(f"{DEV_REF} && !startsWith(github.ref, 'refs/tags/')", ""),
        [DEV_PUSH],
    ),
    "push-unless-develop": (
        WORKFLOW,
        workflow(
            BOTH + DISPATCH,
            gated(
                f"github.event_name == 'push' && !({DEV_REF})"
                " || github.event_name == 'workflow_dispatch'"
            ),
        ),
        [],
    ),
    "first-commit-author": (
        WORKFLOW,
        workflow(
            BOTH + DISPATCH,
            gated(
                "github.event.commits[0].author.name == 'bot'"
                " || github.event_name == 'workflow_dispatch'"
            ),
        ),
        [DEV_PUSH],
    ),
    "preview-inline": (
        WORKFLOW,
        "on: {push: {branches: [main]}, pull_request: {}}\njobs:\n  deploy:\n"
        "    runs-on: ubuntu-latest\n"
        + picked("github.event_name == 'pull_request' && 'preview' || 'production'"),
        [],
    ),
    "preview-by-event": (
        WORKFLOW,
        workflow(
            MAIN + REQUEST,
            picked("github.event_name == 'pull_request' && 'preview' || 'production'"),
        ),
        [],
    ),
    "preview-by-head-ref": (
        WORKFLOW,
        workflow(
            MAIN + REQUEST,
            picked("github.head_ref && 'staging' || 'production'"),
        ),
        [],
    ),
    "preview-by-number": (
        WORKFLOW,
        workflow(
            MAIN + REQUEST,
            picked(
                "github.event_name == 'pull_request'"
                " && format('pr-{0}', github.event.number) || 'production'"
            ),
        ),
        [],
    ),
    "preview-then-staging": (
        WORKFLOW,
        workflow(
            BOTH + REQUEST,
            picked(
                "github.event_name == 'pull_request' && 'preview'"
                f" || {DEV_REF} && 'staging' || 'production'"
            ),
        ),
        [],
    ),
    "staging-then-production": (
        WORKFLOW,
        workflow(
            BOTH + REQUEST,
            picked(
                f"{DEV_REF} && 'staging'"
                " || github.event_name == 'push' && 'production' || 'preview'"
            ),
        ),
        [],
    ),
    "staging-on-request": (
        WORKFLOW,
        workflow(
            BOTH + REQUEST,
            picked("github.event_name == 'pull_request' && 'staging' || 'production'"),
        ),
        [DEV_PUSH],
    ),
    "staging-on-other-pushes": (
        WORKFLOW,
        workflow(
            BOTH + REQUEST,
            picked(
                "github.event_name == 'push' && github.ref != 'refs/heads/main'"
                " && 'staging' || 'production'"
            ),
        ),
        [PULL],
    ),
    "merge-key": (
        GITLAB,
        (
            f".dev: &dev\n  rules:\n    - if: {LAB_DEV}\n"
            "deploy:\n  <<: *dev\n  environment: production\n"
        ),
        [DEV_PUSH],
    ),
    "far-unreadable-need": (
        WORKFLOW,
        workflow(BOTH, "    needs: build\n" + ENVIRONMENT, CHANGES + FAR),
        [DEV_PUSH],
    ),
    "number-branch": (
        WORKFLOW,
        workflow("  push:\n    branches: [main, 1.0]\n", CONTINUED),
        [],
    ),
    "number-branch-open": (
        WORKFLOW,
        workflow(
            "  push:\n    branches: [main, 1.0]\n",
            "    if: github.event_name == 'push'\n      && github.actor == 'me'\n"
            + ENVIRONMENT,
        ),
        ["a push to `1.0`"],
    ),
    "number-ref-continued-rules": (
        GITLAB,
        pipeline(
            f"    - if: {LAB_PUSH}\n        && {LAB_MAIN}\n"
            f"    - if: |\n        {LAB_PUSH}\n        && {LAB_MAIN}\n",
        )
        + "legacy:\n  environment: production\n  only: [1.0]\n",
        ["a push to `1.0`"],
    ),
    "matrix-no-key": (
        WORKFLOW,
        workflow(
            MAIN + REQUEST,
            "    strategy:\n      matrix: {no: [a]}\n"
            f"    if: github.actor == 'me'\n      && {MAIN_REF}\n" + ENVIRONMENT,
        ),
        [],
    ),
    "number-variable": (
        GITLAB,
        pipeline(
            f"    - if: {LAB_PUSH}\n        && {LAB_MAIN}\n", "variables:\n  1: a\n"
        ),
        [],
    ),
    "other-branches-closed": (
        GITLAB,
        pipeline(
            "    - if: $CI_COMMIT_BRANCH !~ /^(main|master)$/\n      when: never\n"
            f"    - if: {LAB_PUSH}\n"
        ),
        [],
    ),
    "tags-closed": (
        GITLAB,
        pipeline(
            f"    - if: $CI_COMMIT_TAG\n      when: never\n    - if: {LAB_PUSH}\n"
        ),
        [ANY],
    ),
    "preview-pick-in-brackets": (
        WORKFLOW,
        workflow(
            MAIN + REQUEST,
            picked(
                "(github.event_name == 'pull_request' && 'preview') || 'production'"
            ),
        ),
        [],
    ),
    "payload-not-null-arm": (
        WORKFLOW,
        workflow(BOTH, gated(f"{MAIN_REF} || github.event.release != null")),
        [],
    ),
    "payload-not-empty-arm": (
        WORKFLOW,
        workflow(BOTH, gated(f"{MAIN_REF} || github.event.release != ''")),
        [],
    ),
    "comment-pick-on-comment": (
        WORKFLOW,
        workflow(
            REQUEST + "  issue_comment:\n",
            picked("github.event.comment && 'production' || 'staging'"),
        ),
        [PULL],
    ),
    "tags-only-by-null": (
        GITLAB,
        pipeline(
            f"    - if: $CI_COMMIT_TAG == null\n      when: never\n    - if: {LAB_PUSH}\n"
        ),
        [],
    ),
    "tags-only-by-pattern": (
        GITLAB,
        pipeline(
            f"    - if: $CI_COMMIT_TAG !~ /^v/\n      when: never\n    - if: {LAB_PUSH}\n"
        ),
        [],
    ),
}


@pytest.mark.parametrize("label", FILES)
def test_a_realistic_file_gets_its_written_verdict(released: Path, label: str) -> None:
    name, text, found = FILES[label]
    assert ways(released, (name, text)) == found, text


def test_a_bracket_that_does_not_close_loses_no_character() -> None:
    assert release_deploys.unwrapped("((a)") == "((a)"
