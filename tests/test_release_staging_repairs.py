"""Right set-ups of staging ownership that were refused, a test job that never runs in the staging pipeline, and a record that another job changed (#1665)."""

import json
import sys
from pathlib import Path
from types import ModuleType

import debt
import debt_rules
import pytest
import whole_project
from conftest import git
from release_fixture import PIPELINE, WORKFLOW, gates, journeys, released_root
from test_release_staging_owner import (
    HEADER,
    ON_DEPLOY,
    OTHER,
    PROD,
    PRODUCTION,
    mapping,
    owned,
    why,
    workflow,
)

released = pytest.fixture(released_root)

BY_WORKFLOW = "concurrency: ${{ github.workflow }}-${{ github.ref }}\n"


def test_a_job_group_that_covers_deploy_and_test_counts_beside_the_workflow_group(
    released: Path,
) -> None:
    own = workflow(top=BY_WORKFLOW, job=ON_DEPLOY)
    assert owned(released, {WORKFLOW: own, OTHER: own}) == []
    plain = workflow(top=BY_WORKFLOW)
    assert len(owned(released, {WORKFLOW: own, OTHER: plain})) == 2
    other = workflow(top=BY_WORKFLOW, job="    concurrency: other\n")
    assert len(owned(released, {WORKFLOW: own, OTHER: other})) == 2
    later = workflow(top=BY_WORKFLOW, job=ON_DEPLOY, extra=journeys())
    assert len(owned(released, {WORKFLOW: later, OTHER: later})) == 2


def gitlab(
    after: str, head: str = '  rules:\n    - if: $CI_COMMIT_BRANCH == "develop"\n'
) -> str:
    return (
        "deploy:\n  environment: staging\n  resource_group: s\n  script: ./deploy.sh\n"
        f"{head}smoke:\n  needs: [deploy]\n  script: ./smoke.sh\n{after}"
    )


def rule(condition: str) -> str:
    return f"  rules:\n    - if: {condition}\n"


@pytest.mark.parametrize(
    "after",
    [
        rule("$CI_COMMIT_TAG"),
        rule('$CI_COMMIT_BRANCH == "main"'),
        rule("$CI_COMMIT_BRANCH == $CI_DEFAULT_BRANCH"),
        "  only: [main]\n",
        "  only: [tags]\n",
        "  except: [develop]\n",
        "  environment: prod\n",
        rule("$DEPLOY_TARGET == $OTHER"),
        "  only:\n    variables:\n      - $RUN\n",
    ],
    ids=[
        "tag",
        "release-branch",
        "default-branch",
        "only-release",
        "only-tags",
        "except-staging",
        "prod-environment",
        "unread-rule",
        "unread-only",
    ],
)
def test_a_gitlab_job_that_no_staging_pipeline_runs_is_no_test(
    released: Path, after: str
) -> None:
    assert owned(released, {PIPELINE: gitlab(after)}) == []


@pytest.mark.parametrize(
    "after",
    [
        "",
        rule('$CI_COMMIT_BRANCH == "develop"'),
        rule('$CI_COMMIT_BRANCH == "main" || $CI_COMMIT_BRANCH == "develop"'),
        rule('$CI_PIPELINE_SOURCE == "push"'),
        "  only: [develop]\n",
        "  except: [main]\n",
        "  environment: qa\n",
    ],
    ids=[
        "no-limit",
        "staging-branch",
        "either-branch",
        "push",
        "only-staging",
        "except-release",
        "other-environment",
    ],
)
def test_a_gitlab_job_of_the_staging_pipeline_stays_a_test(
    released: Path, after: str
) -> None:
    assert len(owned(released, {PIPELINE: gitlab(after)})) == 1


BOTH_BRANCHES = "  push:\n    branches: [develop, main]\n"


def smoke(condition: str) -> str:
    return workflow(
        job=ON_DEPLOY, extra=journeys(condition=condition), on=BOTH_BRANCHES
    )


@pytest.mark.parametrize(
    "condition",
    [
        "github.ref == 'refs/heads/main'",
        "github.ref_name == 'main'",
        "startsWith(github.ref, 'refs/tags/')",
        "github.ref_type == 'tag'",
        "failure()",
        "needs.deploy.outputs.changed == 'true'",
    ],
    ids=["release", "release-name", "tag", "tag-type", "on-failure", "unread"],
)
def test_a_github_job_that_no_staging_run_shows_is_no_test(
    released: Path, condition: str
) -> None:
    assert owned(released, {WORKFLOW: smoke(condition)}) == []


@pytest.mark.parametrize(
    "condition",
    [
        "github.ref == 'refs/heads/develop'",
        "github.ref != 'refs/heads/main'",
        "always()",
        "needs.deploy.result == 'success'",
        "${{ !cancelled() && github.event_name == 'push' }}",
        "github.repository == 'owner/name'",
    ],
    ids=["staging-branch", "not-release", "always", "result", "push", "repository"],
)
def test_a_github_job_of_the_staging_run_stays_a_test(
    released: Path, condition: str
) -> None:
    assert len(owned(released, {WORKFLOW: smoke(condition)})) == 1


def test_a_job_behind_a_gate_of_the_release_branch_is_no_test(released: Path) -> None:
    gate = (
        "  gate:\n    if: github.ref == 'refs/heads/main'\n    runs-on: ubuntu-latest\n"
    )
    text = smoke("").replace(journeys(), gate + journeys(needs="[deploy, gate]"))
    assert owned(released, {WORKFLOW: text}) == []


BY_REF = mapping("staging-${{ github.ref }}")
NOT_MAIN = "    if: github.ref != 'refs/heads/main'\n"
CHAIN = (
    "\"${{ github.ref == 'refs/heads/main' && 'production' || "
    "github.ref == 'refs/heads/develop' && 'staging' || 'preview' }}\""
)
GATE = "  gate:\n    if: github.ref != 'refs/heads/main'\n    runs-on: ubuntu-latest\n"
THREE = "  push:\n    branches: [develop, release, main]\n"


def gated(on: str) -> str:
    return workflow(top=BY_REF, job="    needs: gate\n", extra=GATE, on=on)


@pytest.mark.parametrize(
    "text",
    [
        workflow(top=BY_REF, job=NOT_MAIN, on=BOTH_BRANCHES),
        gated(BOTH_BRANCHES),
        workflow(top=BY_REF, environment=CHAIN, on=BOTH_BRANCHES),
        workflow(top=BY_REF, environment=CHAIN, on="  push:\n"),
        workflow(top=BY_REF, job="    if: vars.DEPLOY == 'true'\n", on=BOTH_BRANCHES),
        workflow(top=BY_REF, on="  push:\n    branches: ['release/*']\n"),
    ],
    ids=[
        "if",
        "gate-job",
        "environment",
        "environment-any-branch",
        "unread-if",
        "glob",
    ],
)
def test_a_group_of_the_ref_passes_when_one_branch_deploys(
    released: Path, text: str
) -> None:
    assert owned(released, {WORKFLOW: text}) == []


@pytest.mark.parametrize(
    "text",
    [
        workflow(top=BY_REF, job=NOT_MAIN, on=THREE),
        gated(THREE),
        workflow(top=BY_REF, job=NOT_MAIN, on="  push:\n"),
        workflow(
            top=BY_REF, environment=CHAIN.replace("'preview'", "'staging'"), on=THREE
        ),
    ],
    ids=["if", "gate-job", "any-branch", "environment"],
)
def test_a_group_of_the_ref_is_refused_when_two_branches_deploy(
    released: Path, text: str
) -> None:
    assert len(owned(released, {WORKFLOW: text})) == 1


def test_the_advice_keeps_the_waiting_run(released: Path) -> None:
    [line] = owned(released, {WORKFLOW: workflow()})
    assert "`queue: max`" in line


def test_two_named_staging_environments_are_two_environments(released: Path) -> None:
    api = workflow(top="concurrency: api\n", environment="api-staging")
    web = workflow(top="concurrency: web\n", environment="web-staging")
    assert owned(released, {WORKFLOW: api, OTHER: web}) == []
    same = workflow(top="concurrency: web\n", environment="API-Staging")
    assert len(owned(released, {WORKFLOW: api, OTHER: same})) == 2
    unread = '"${{ matrix.part }}-staging"'
    one = workflow(top="concurrency: a\n", environment=unread)
    two = workflow(top="concurrency: b\n", environment=unread)
    assert owned(released, {WORKFLOW: one, OTHER: two}) == []


def test_an_environment_with_no_deployment_is_no_deploy(released: Path) -> None:
    secrets = "{name: staging, deployment: false}"
    assert owned(released, {WORKFLOW: workflow(environment=secrets)}) == []
    real = "{name: staging, deployment: true}"
    assert len(owned(released, {WORKFLOW: workflow(environment=real)})) == 1


def test_a_workflow_that_cannot_be_read_gives_no_finding(released: Path) -> None:
    unread = workflow(top=mapping(cancel="${{ vars.CANCEL == 'true' }}"))
    assert owned(released, {WORKFLOW: unread}) == []
    cancels = workflow(top=mapping(cancel="${{ github.ref != 'refs/heads/main' }}"))
    assert len(owned(released, {WORKFLOW: cancels})) == 1
    extended = (
        "deploy:\n  extends: .elsewhere\n  environment: staging\n  script: ./d.sh\n"
    )
    assert owned(released, {PIPELINE: extended}) == []


def no_provisioning(*_: object) -> None:
    return None


def project(root: Path, files: dict[str, str]) -> None:
    tools = {"lint": "eslint", "ci-security": "zizmor", "workflows": "actionlint"}
    shared = [
        {"name": role, "role": role, "command": [sys.executable, "-c", "", tool]}
        for role, tool in tools.items()
    ]
    policy = json.dumps({**json.loads(gates()), "shared": shared})
    every = {PROD: PRODUCTION, **files, "hard-eng.gates.json": policy}
    for name, text in every.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    git(root, "add", "-A")
    git(root, "commit", "-qm", "change", "--no-verify")


def refused(root: Path) -> list[str]:
    found = whole_project.whole_kinds(root)
    left = debt_rules.recorded_rules(root, found, {}, None, None)
    return [hit for header, hits in left if header.startswith(HEADER) for hit in hits]


def test_a_recorded_line_stays_when_a_later_job_or_a_third_workflow_comes(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for name in ("GITHUB_EVENT_PATH", "CI_DEFAULT_BRANCH", "GITLAB_CI"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setattr(runner, "ROOT", tmp_path)
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    git(tmp_path, "init", "-q", "-b", "main")
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    (tmp_path / ".hooks").mkdir()
    (tmp_path / ".hooks/hard-eng-source.json").write_text("{}")
    first = {
        WORKFLOW: workflow(top="concurrency: a\n"),
        OTHER: workflow(top="concurrency: b\n"),
    }
    project(tmp_path, first)
    debt.OUTPUTS.clear()
    assert runner.adopt() == 0
    recorded = json.loads((tmp_path / debt.DEBT_FILE).read_text())["rules"][HEADER]
    assert sum(recorded.values()) == 2
    assert refused(tmp_path) == []
    third = ".github/workflows/third.yml"
    later = {
        WORKFLOW: workflow(top="concurrency: a\n", extra=journeys()),
        third: workflow(top="concurrency: c\n"),
    }
    project(tmp_path, {**first, **later})
    [new] = refused(tmp_path)
    assert new.startswith(f"{third}:")
    assert f"`{third}` job `deploy` holds `c`" in why(tmp_path, {**first, **later})
    assert sys.modules["debt_rules"].rule_form(new) not in recorded
