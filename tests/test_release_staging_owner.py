"""One run owns staging from its deploy to the end of its smoke test, in a GitHub workflow and a GitLab pipeline (#1665)."""

import json
from collections import Counter
from pathlib import Path

import debt
import debt_rules
import pytest
import whole_project
from conftest import git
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
HEADER = "CI staging owner"
PROD = ".github/workflows/prod.yml"
PRODUCTION = (
    "on:\n  push:\n    branches: [main]\njobs:\n  web:\n"
    "    runs-on: ubuntu-latest\n    environment: production\n"
)
OTHER = ".github/workflows/other.yml"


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


def kinds(root: Path, files: dict[str, str]) -> list[tuple[str, list[str]]]:
    texts = {PROD: PRODUCTION, **files, "hard-eng.gates.json": gates()}
    return [
        (header, hits)
        for header, hits in whole_project.workflow_kinds(root, texts, set())
        if header.startswith("CI ")
    ]


def owned(root: Path, files: dict[str, str]) -> list[str]:
    return [
        hit
        for header, hits in kinds(root, files)
        if header.split(":")[0] == HEADER
        for hit in hits
    ]


def why(root: Path, files: dict[str, str]) -> str:
    """The reasons under the header, which no record holds."""
    return "\n".join(
        header for header, _ in kinds(root, files) if header.startswith(HEADER)
    )


def found(root: Path, name: str, text: str) -> list[str]:
    return owned(root, {name: text})


def place(name: str, text: str, job: str = "deploy") -> str:
    lines = text.split("\n")
    head = f"  {job}:" if name != PIPELINE else f"{job}:"
    return f"{name}:{lines.index(head) + 1}: "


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
    assert lines[0].startswith(
        place(WORKFLOW, text) + "job `deploy` deploys to staging"
    )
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
    assert lines[0].startswith(
        place(PIPELINE, text) + "job `deploy` deploys to staging"
    )
    assert "`resource_group`" in lines[0]
    assert "`oldest_first`" in lines[0]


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


BOTH = PUSH + "  pull_request:\n    branches: [develop]\n"
TARGET = PUSH + "  pull_request_target:\n    branches: [develop]\n"
TWO = "  push:\n    branches: [develop, release]\n"
ONLY_DEVELOP = "    if: github.ref == 'refs/heads/develop'\n"
CANCELS = [
    "${{ github.event_name == 'pull_request' }}",
    "${{ github.event_name != 'push' }}",
    "${{ github.ref != 'refs/heads/develop' }}",
]


@pytest.mark.parametrize("cancel", CANCELS, ids=["request", "not-push", "not-develop"])
def test_a_pull_request_run_that_shares_the_group_can_cancel_the_deploy(
    released: Path, cancel: str
) -> None:
    shared = workflow(top=mapping(cancel=cancel), on=BOTH)
    assert len(found(released, WORKFLOW, shared)) == 1
    for group in (
        "staging-${{ github.ref }}",
        "staging-${{ github.head_ref || github.ref }}",
        "staging-${{ github.event.pull_request.number || github.ref }}",
    ):
        apart = workflow(top=mapping(group, cancel), on=BOTH)
        assert found(released, WORKFLOW, apart) == []


@pytest.mark.parametrize(
    ("group", "count"),
    [
        ("checks-${{ github.head_ref || github.run_id }}", 0),
        ("checks-${{ github.event.pull_request.number || github.sha }}", 0),
        ("checks-${{ github.head_ref || github.ref }}", 1),
        ("checks-${{ github.ref || github.run_id }}", 1),
    ],
    ids=["run", "commit", "ref", "ref-before-run"],
)
def test_a_workflow_group_of_one_push_cannot_cancel_the_deploy_job(
    released: Path, group: str, count: int
) -> None:
    text = workflow(top=mapping(group, "true"), job=ON_DEPLOY, on=BOTH)
    assert len(found(released, WORKFLOW, text)) == count


def test_a_target_event_run_has_the_ref_of_the_base_branch(released: Path) -> None:
    cancel = CANCELS[1]
    text = workflow(
        top=mapping("staging-${{ github.ref }}", cancel),
        on=TARGET,
    )
    assert len(found(released, WORKFLOW, text)) == 1
    apart = workflow(
        top=mapping("staging-${{ github.head_ref || github.ref }}", cancel), on=TARGET
    )
    assert found(released, WORKFLOW, apart) == []


def test_two_workflows_with_different_groups_name_each_file(released: Path) -> None:
    files = {
        WORKFLOW: workflow(top="concurrency: a\n"),
        OTHER: workflow(top="concurrency: b\n"),
    }
    assert len(owned(released, files)) == 2
    assert f"`{WORKFLOW}` job `deploy` holds `a`" in why(released, files)
    assert f"`{OTHER}` job `deploy` holds `b`" in why(released, files)
    same = {WORKFLOW: workflow(top=OWNED), OTHER: workflow(top=OWNED)}
    assert owned(released, same) == []
    named = "concurrency: staging-${{ github.workflow }}\n"
    own = {WORKFLOW: workflow(top=named), OTHER: workflow(top=named)}
    assert len(owned(released, own)) == 2


def test_a_group_of_the_ref_does_not_own_staging_for_two_branches(
    released: Path,
) -> None:
    top = mapping("staging-${{ github.ref }}")
    two = {WORKFLOW: workflow(top=top, on=TWO)}
    assert len(owned(released, two)) == 1
    assert "one group with no branch name" in why(released, two)
    one = workflow(top=top, job=ONLY_DEVELOP, on=TWO)
    assert found(released, WORKFLOW, one) == []
    assert found(released, WORKFLOW, workflow(top=OWNED, on=TWO)) == []


STAGES = "stages: [ship, check, live]\n"
HELD = "  resource_group: s\n"


def staged_pipeline(test: str = "", more: str = "") -> str:
    return (
        f"{STAGES}deploy:\n  stage: ship\n  environment: staging\n{HELD}"
        f"  script: ./deploy.sh\njourneys:\n  stage: check\n{test}"
        f"  script: ./journeys.sh\n{more}"
    )


def test_a_later_stage_job_with_no_needs_runs_after_the_deploy(
    released: Path,
) -> None:
    assert len(found(released, PIPELINE, staged_pipeline())) == 1
    assert "`journeys` ends" in why(released, {PIPELINE: staged_pipeline()})
    assert found(released, PIPELINE, staged_pipeline(HELD)) == []
    assert found(released, PIPELINE, staged_pipeline("  needs: []\n")) == []


def test_a_production_job_is_not_a_test_of_staging(released: Path) -> None:
    production = (
        "web:\n  stage: live\n  environment: production\n"
        "  resource_group: production\n  script: ./deploy.sh\n"
    )
    after = "smoke:\n  stage: live\n  needs: [web]\n  script: ./smoke.sh\n"
    assert found(released, PIPELINE, staged_pipeline(HELD, production + after)) == []
    needs = (
        "  web:\n    needs: deploy\n    runs-on: ubuntu-latest\n"
        "    environment: production\n"
    )
    text = workflow(job=ON_DEPLOY, extra=needs)
    assert found(released, WORKFLOW, text) == []


def test_a_job_of_requests_alone_is_not_judged(released: Path) -> None:
    base = workflow(on=BOTH, job="    if: github.base_ref == 'develop'\n")
    assert found(released, WORKFLOW, base) == []
    rules = (
        '  rules:\n    - if: $CI_PIPELINE_SOURCE == "merge_request_event"\n'
        "    - when: never\n"
    )
    deploy = f"deploy:\n  environment: staging\n  script: ./deploy.sh\n{rules}"
    assert found(released, PIPELINE, deploy) == []
    assert found(released, PIPELINE, staged_pipeline(rules)) == []


def recorded(
    root: Path, monkeypatch: pytest.MonkeyPatch, files: dict[str, str]
) -> list[tuple[str, list[str]]]:
    """Record the findings of `files` as an update does."""

    def whole(*_: object) -> list[tuple[str, list[str]]]:
        return kinds(root, files)

    monkeypatch.setattr(whole_project, "whole_kinds", whole)
    rules = debt_rules.rule_lines(root, None)
    gate_lines: dict[str, int] = {}
    record = {"version": 1, "gates": gate_lines, "rules": rules}
    (root / debt.DEBT_FILE).write_text(json.dumps(record))
    assert rules[HEADER].total() == len(owned(root, files))
    return whole()


def test_an_update_records_the_old_lines_and_new_ones_are_refused(
    released: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    git(released, "init", "-q")
    old = {WORKFLOW: workflow()}
    now = recorded(released, monkeypatch, old)
    assert all(
        hits == []
        for _, hits in debt_rules.recorded_rules(released, now, {}, None, None)
    )
    new = kinds(released, {**old, OTHER: workflow()})
    left = debt_rules.recorded_rules(released, new, {}, None, None)
    assert Counter(len(hits) for _, hits in left if hits) == {1: 1}
    number = int(place(WORKFLOW, old[WORKFLOW]).split(":")[1])
    added = {WORKFLOW: [(number, "  deploy:")]}
    edited = debt_rules.recorded_rules(
        released, now, added, None, None, check_fixed=False
    )
    assert [hits for _, hits in edited if hits] == [owned(released, old)]


def test_an_environment_expression_names_the_branch_that_deploys_staging(
    released: Path,
) -> None:
    both = "  push:\n    branches: [develop, main]\n"
    top = mapping("staging-${{ github.ref }}")
    for chosen in (
        "${{ github.ref == 'refs/heads/develop' && 'staging' || 'production' }}",
        "${{ github.ref_name == 'main' && 'production' || 'staging' }}",
    ):
        text = workflow(top=top, on=both, environment=f'"{chosen}"')
        assert found(released, WORKFLOW, text) == []
        smoke = workflow(
            job=ON_DEPLOY, on=both, environment=f'"{chosen}"', extra=journeys()
        )
        assert len(found(released, WORKFLOW, smoke)) == 1
        assert "`journeys` ends" in why(released, {WORKFLOW: smoke})
