"""One run owns staging from its deploy to the end of its smoke test, in a GitHub workflow and a GitLab pipeline (#1665)."""

from pathlib import Path

import pytest
from release_deploys import release_hits
from release_fixture import (
    NEVER_ON_MAIN,
    PIPELINE,
    WORKFLOW,
    gates,
    journeys,
    released_root,
)

released = pytest.fixture(released_root)

PUSH = "  push:\n    branches: [develop]\n"
OWNED = "concurrency: staging\n"
OWNS = "no one run owns staging"


def workflow(
    top: str = "",
    job: str = "",
    extra: str = "",
    environment: str = "staging",
    on: str = PUSH,
) -> str:
    return (
        f"on:\n{on}{top}jobs:\n  deploy:\n    runs-on: ubuntu-latest\n{job}"
        f"    environment: {environment}\n    steps:\n      - run: ./deploy.sh\n{extra}"
    )


def mapping(group: str = "staging", cancel: str = "") -> str:
    tail = f"  cancel-in-progress: {cancel}\n" if cancel else ""
    return f"concurrency:\n  group: {group}\n{tail}"


def pipeline(deploy: str = "", after: str = "", head: str = "") -> str:
    return (
        f"{head}deploy:\n  environment: staging\n{deploy}  script: ./deploy.sh\n"
        f"  rules:\n{NEVER_ON_MAIN}"
        + (
            f"journeys:\n  needs: [deploy]\n{after}  script: ./journeys.sh\n"
            f"  rules:\n{NEVER_ON_MAIN}"
            if after != "-"
            else ""
        )
    )


def found(root: Path, name: str, text: str) -> list[str]:
    return [hit for hit in release_hits(root, {name: text}, gates()) if OWNS in hit]


ON_DEPLOY = "    concurrency: staging\n"
JOURNEYS_HELD = journeys() + ON_DEPLOY


@pytest.mark.parametrize(
    "text",
    [
        workflow(),
        workflow(extra=journeys()),
        workflow(job=ON_DEPLOY, extra=JOURNEYS_HELD),
        workflow(job=ON_DEPLOY, extra=journeys()),
        workflow(top=mapping(cancel="true"), extra=journeys()),
        workflow(top=mapping(cancel="${{ github.ref != 'refs/heads/main' }}")),
        workflow(top=mapping("staging-${{ github.run_id }}")),
        workflow(top=mapping("staging-${{ github.head_ref || github.run_id }}")),
        workflow(top="concurrency: staging-${{ github.sha }}\n"),
        workflow(
            job="    concurrency:\n      group: s\n      cancel-in-progress: true\n"
        ),
        workflow(environment="{name: staging}", extra=journeys()),
    ],
    ids=[
        "no-group",
        "no-group-with-a-test-job",
        "a-group-on-each-job",
        "a-group-on-the-deploy-job-only",
        "cancel-in-progress",
        "cancel-true-on-develop",
        "group-of-the-run",
        "group-of-the-run-on-a-push",
        "group-of-the-commit",
        "one-job-with-cancel",
        "environment-mapping",
    ],
)
def test_a_github_staging_deploy_that_no_run_owns_is_a_finding(
    released: Path, text: str
) -> None:
    lines = found(released, WORKFLOW, text)
    assert len(lines) == 1
    assert lines[0].startswith(f"{WORKFLOW}: job `deploy` deploys to staging")
    assert "compare the served revision with its own commit" in lines[0]


@pytest.mark.parametrize(
    "text",
    [
        pipeline(),
        pipeline("  resource_group: staging\n"),
        pipeline("  resource_group: staging\n", "  resource_group: other\n"),
        pipeline(
            "  resource_group: staging\n  interruptible: true\n",
            "  resource_group: staging\n",
        ),
        pipeline(
            "  resource_group: staging\n",
            "  resource_group: staging\n",
            "default:\n  interruptible: true\n",
        ),
        pipeline("  resource_group: s-$CI_COMMIT_SHA\n", "-"),
    ],
    ids=[
        "no-group",
        "a-group-on-the-deploy-job-only",
        "two-groups",
        "interruptible-deploy",
        "interruptible-by-default",
        "group-of-the-commit",
    ],
)
def test_a_gitlab_staging_deploy_that_no_run_owns_is_a_finding(
    released: Path, text: str
) -> None:
    lines = found(released, PIPELINE, text)
    assert len(lines) == 1
    assert lines[0].startswith(f"{PIPELINE}: job `deploy` deploys to staging")
    assert "`resource_group`" in lines[0]


@pytest.mark.parametrize(
    ("name", "text"),
    [
        (WORKFLOW, workflow(top=OWNED, extra=journeys())),
        (WORKFLOW, workflow(top=mapping(cancel="false"), extra=journeys())),
        (
            WORKFLOW,
            workflow(top=mapping("staging-${{ github.ref }}"), extra=journeys()),
        ),
        (
            WORKFLOW,
            workflow(top=mapping(cancel="${{ github.event_name == 'pull_request' }}")),
        ),
        (
            WORKFLOW,
            workflow(top=mapping(cancel="${{ github.event_name != 'push' }}")),
        ),
        (
            WORKFLOW,
            workflow(top=mapping(cancel="${{ github.ref != 'refs/heads/develop' }}")),
        ),
        (WORKFLOW, workflow(job=ON_DEPLOY)),
        (WORKFLOW, workflow(environment="preview", extra=journeys())),
        (WORKFLOW, workflow(environment="production")),
        (WORKFLOW, workflow(on="  pull_request:\n    branches: [develop]\n")),
        (
            WORKFLOW,
            workflow(
                on=PUSH + "  pull_request:\n    branches: [develop]\n",
                job="    if: github.event_name == 'pull_request'\n",
            ),
        ),
        (PIPELINE, pipeline("  resource_group: s\n", "  resource_group: s\n")),
        (PIPELINE, pipeline("  resource_group: s\n", "-")),
        (
            PIPELINE,
            pipeline(
                "  extends: .held\n",
                "  extends: .held\n",
                ".held:\n  resource_group: s\n",
            ),
        ),
    ],
    ids=[
        "workflow-group",
        "cancel-false",
        "group-of-the-ref",
        "cancel-only-a-pull-request",
        "cancel-all-but-a-push",
        "cancel-all-but-develop",
        "one-job-with-its-own-group",
        "preview",
        "production",
        "only-pull-requests",
        "a-job-of-pull-requests",
        "gitlab-shared-group",
        "gitlab-one-job",
        "gitlab-group-from-a-template",
    ],
)
def test_a_right_set_up_of_staging_ownership_passes(
    released: Path, name: str, text: str
) -> None:
    assert found(released, name, text) == []
