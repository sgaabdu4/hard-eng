"""A request into the release branch starts no staging deploy job and no job that needs one, in a GitHub workflow or a GitLab pipeline (#1617)."""

import json
import sys
from pathlib import Path

import pytest
from conftest import default_policy
from release_deploys import release_hits
from release_fixture import released_root

WORKFLOW = ".github/workflows/staging.yml"
released = pytest.fixture(released_root)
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
DONE = "; that commit already deployed to staging and ran its journeys on the `develop` push. "
UNREAD = ", and the reader cannot read its trigger or condition as one that stops such a request"
GITHUB_FIX = "Set the job's condition to `if: github.base_ref != 'main'`"
GITLAB_RULES_FIX = (
    "Put these lines first under its `rules:`: "
    '`- if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"` and `  when: never`'
)
GITLAB_NEW_RULES_FIX = (
    "Give it these `rules:` lines in place of any `only` or `except`: "
    '`- if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"`, `  when: never` and `- when: on_success`'
)
GITLAB_MOVE_FIX = (
    "Give it its own `rules:` with these lines first: "
    '`- if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"` and `  when: never`, '
    "then rules for the pipelines that its only, except or template rules allow now"
)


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


def hits(root: Path, name: str, text: str, base: str = "develop") -> list[str]:
    return release_hits(root, {name: text}, gates(base))


def test_a_staging_deploy_that_a_release_request_starts_is_refused_on_github(
    released: Path,
) -> None:
    text = github(extra=journeys())
    assert hits(released, WORKFLOW, text) == [
        (
            ".github/workflows/staging.yml: job `deploy` deploys to staging on a pull request into `main`; "
            "that commit already deployed to staging and ran its journeys on the `develop` push. "
            "Set the job's condition to `if: github.base_ref != 'main'`"
        ),
        (
            ".github/workflows/staging.yml: job `journeys` runs after the staging deploy job `deploy` "
            "on a pull request into `main`; that commit already deployed to staging and ran its journeys "
            "on the `develop` push. Set the job's condition to `if: github.base_ref != 'main'`"
        ),
    ]


def test_a_staging_deploy_that_a_release_request_starts_is_refused_on_gitlab(
    released: Path,
) -> None:
    text = gitlab(
        f"  rules:\n{MR_RULE}journeys:\n  needs: [deploy]\n  script: ./journeys.sh\n"
    )
    assert hits(released, PIPELINE, text) == [
        (
            ".gitlab-ci.yml: job `deploy` deploys to staging on a merge request into `main`; "
            "that commit already deployed to staging and ran its journeys on the `develop` push. "
            'Put these lines first under its `rules:`: `- if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"` '
            "and `  when: never`"
        ),
        (
            ".gitlab-ci.yml: job `journeys` runs after the staging deploy job `deploy` on a merge request "
            "into `main`; that commit already deployed to staging and ran its journeys on the `develop` push. "
            "Give it these `rules:` lines in place of any `only` or `except`: "
            '`- if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"`, `  when: never` and `- when: on_success`'
        ),
    ]


@pytest.mark.parametrize(
    ("name", "text", "found"),
    [
        (WORKFLOW, github(environment="preview"), 1),
        (
            WORKFLOW,
            github(environment="{name: staging, url: 'https://example.com'}"),
            1,
        ),
        (WORKFLOW, github(environment="{name: staging, action: prepare}"), 0),
        (
            WORKFLOW,
            github(environment="review").replace("deploy:", "staging-deploy:"),
            0,
        ),
        (
            WORKFLOW,
            github(environment="review").replace("./deploy.sh", "./staging.sh"),
            0,
        ),
        (PIPELINE, gitlab(f"  rules:\n{MR_RULE}", environment="Staging"), 1),
        (
            PIPELINE,
            gitlab(
                f"  rules:\n{MR_RULE}",
                environment="\n    name: preview/$CI_COMMIT_REF_SLUG",
            ),
            1,
        ),
        (
            PIPELINE,
            gitlab(
                f"  rules:\n{MR_RULE}",
                environment="\n    name: staging\n    action: stop",
            ),
            0,
        ),
        (PIPELINE, gitlab(f"  rules:\n{MR_RULE}", environment="review"), 0),
    ],
)
def test_a_staging_job_is_read_from_its_environment_name_only(
    released: Path, name: str, text: str, found: int
) -> None:
    assert len(hits(released, name, text)) == found


def test_a_job_that_needs_a_staging_deploy_is_judged_through_a_chain_of_two(
    released: Path,
) -> None:
    chain = journeys(name="seed") + journeys(needs="[build, seed]")
    guarded = github(deploy_if="github.base_ref != 'main'", extra=chain)
    assert hits(released, WORKFLOW, guarded) == []
    always = github(
        deploy_if="github.base_ref != 'main'",
        extra=journeys(name="seed") + journeys(needs="seed", condition="always()"),
    )
    assert [hit.split(" on ")[0] for hit in hits(released, WORKFLOW, always)] == [
        ".github/workflows/staging.yml: job `journeys` runs after the staging deploy job `deploy`"
    ]
    pipeline = gitlab(
        f"  rules:\n{NEVER_ON_RELEASE}{MR_RULE}"
        f"seed:\n  needs: [deploy]\n  rules:\n{NEVER_ON_RELEASE}{MR_RULE}"
        "journeys:\n  needs:\n    - job: seed\n  script: ./journeys.sh\n"
    )
    assert [hit.split(" on ")[0] for hit in hits(released, PIPELINE, pipeline)] == [
        ".gitlab-ci.yml: job `journeys` runs after the staging deploy job `deploy`"
    ]


@pytest.mark.parametrize(
    ("triggers", "deploy_if", "extra"),
    [
        ("  pull_request:\n    branches: [develop]\n", "", ""),
        ("  pull_request_target:\n    branches: [develop]\n", "", ""),
        ("  pull_request:\n    branches-ignore: [main]\n", "", ""),
        ("  pull_request:\n    branches: ['release/*']\n", "", ""),
        ("  push:\n    branches: [develop]\n", "", ""),
        (PR, "github.base_ref != 'main'", ""),
        (PR, "${{ github.event.pull_request.base.ref != 'main' }}", ""),
        (PR, "github.event_name == 'push' || github.base_ref != \"main\"", ""),
        (PR, "${{ !cancelled() && (github.base_ref != 'main') }}", ""),
        (PR, "github.event_name != 'pull_request'", ""),
        (PR, "github.event_name == 'push'", ""),
        (PR, "github.ref == 'refs/heads/develop'", ""),
        (PR, "github.ref_name == 'develop' || github.ref == 'refs/heads/next'", ""),
        (
            PR,
            "",
            "",
        ),
    ],
    ids=[
        "branches-without-release",
        "target-branches-without-release",
        "branches-ignore-with-release",
        "branches-glob-without-release",
        "no-pull-request-event",
        "base-ref",
        "pull-request-base-ref",
        "every-or-arm-stops",
        "and-arm-in-brackets",
        "event-not-pull-request",
        "event-is-push",
        "ref-is-another-branch",
        "ref-name-is-another-branch",
        "guard-on-the-needed-job",
    ],
)
def test_a_github_pass_form_passes(
    released: Path, triggers: str, deploy_if: str, extra: str
) -> None:
    text = github(triggers, deploy_if, extra=extra)
    if not deploy_if and triggers == PR:
        text = (
            f"on:\n{PR}jobs:\n  gate:\n    if: github.base_ref != 'main'\n    runs-on: ubuntu-latest\n"
            "  deploy:\n    needs: gate\n    environment: staging\n    runs-on: ubuntu-latest\n"
        )
    assert hits(released, WORKFLOW, text) == []


@pytest.mark.parametrize(
    ("triggers", "deploy_if"),
    [
        (PR, "github.base_ref == 'main'"),
        (PR, "github.event.pull_request.base.ref == 'main'"),
        (PR, "github.base_ref != 'develop'"),
        ("  pull_request:\n    branches: [main]\n", ""),
        ("  pull_request:\n    branches: ['**']\n", ""),
        ("  pull_request:\n    branches-ignore: [develop]\n", ""),
        ("  pull_request_target:\n", ""),
        ("  push:\n  pull_request:\n    types: [closed]\n", ""),
        (PR, "github.base_ref != 'main' || github.event_name == 'pull_request'"),
        (PR, "github.ref == 'refs/heads/main'"),
        (PR, "github.ref_name == 'main' || github.ref == 'refs/heads/develop'"),
        (PR, "${{ !(github.base_ref == 'main') }}"),
    ],
    ids=[
        "equals-in-place-of-not-equals",
        "pull-request-base-ref-equals",
        "not-equals-another-branch",
        "branches-with-release",
        "branches-glob-with-release",
        "branches-ignore-without-release",
        "target-event-with-no-filter",
        "closed-pull-request",
        "or-arm-lets-the-request-through",
        "ref-is-the-release-branch",
        "ref-name-is-the-release-branch",
        "negated-group",
    ],
)
def test_a_github_near_miss_is_refused(
    released: Path, triggers: str, deploy_if: str
) -> None:
    assert len(hits(released, WORKFLOW, github(triggers, deploy_if))) == 1


def test_a_github_ref_arm_on_the_default_branch_is_refused_for_a_target_event(
    released: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    event = released / "event.json"
    event.write_text(json.dumps({"repository": {"default_branch": "develop"}}))
    monkeypatch.setenv("GITHUB_EVENT_PATH", str(event))
    text = github("  pull_request_target:\n", "github.ref == 'refs/heads/develop'")
    assert len(hits(released, WORKFLOW, text)) == 1
    assert (
        hits(released, WORKFLOW, github(PR, "github.ref == 'refs/heads/develop'")) == []
    )


@pytest.mark.parametrize(
    ("job", "pipeline"),
    [
        (f"  rules:\n{NEVER_ON_RELEASE}{MR_RULE}", MR_PIPELINE),
        (
            '  rules:\n    - if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"\n      when: never\n'
            + MR_RULE,
            MR_PIPELINE,
        ),
        (
            (
                '  rules:\n    - if: $CI_PIPELINE_SOURCE == "merge_request_event" && '
                '$CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"\n      when: never\n    - when: on_success\n'
            ),
            MR_PIPELINE,
        ),
        ("", "workflow:\n  rules:\n" + NEVER_ON_RELEASE + MR_RULE),
        (f"  rules:\n{MR_RULE}", "workflow:\n  rules:\n" + NEVER_ON_RELEASE + MR_RULE),
        ("  only: [develop]\n", MR_PIPELINE),
        ('  rules:\n    - if: $CI_COMMIT_BRANCH == "develop"\n', MR_PIPELINE),
        ('  rules:\n    - if: $CI_PIPELINE_SOURCE == "push"\n', MR_PIPELINE),
        (
            '  rules:\n    - if: $CI_PIPELINE_SOURCE != "merge_request_event"\n',
            MR_PIPELINE,
        ),
        (
            '  rules:\n    - if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME != "main"\n',
            MR_PIPELINE,
        ),
        ("", 'workflow:\n  rules:\n    - if: $CI_COMMIT_BRANCH == "develop"\n'),
        ("", ""),
    ],
    ids=[
        "never-on-the-default-branch",
        "never-on-the-branch-by-name",
        "never-with-the-pipeline-source",
        "never-first-in-the-workflow",
        "never-first-in-the-workflow-and-job-rules",
        "only-without-merge-requests",
        "commit-branch",
        "another-pipeline-source",
        "not-a-merge-request-source",
        "target-is-not-the-release-branch",
        "workflow-makes-no-merge-request-pipeline",
        "no-rules-and-no-workflow",
    ],
)
def test_a_gitlab_pass_form_passes(released: Path, job: str, pipeline: str) -> None:
    assert hits(released, PIPELINE, gitlab(job, pipeline)) == []


@pytest.mark.parametrize(
    ("job", "pipeline"),
    [
        (f"  rules:\n{MR_RULE}{NEVER_ON_RELEASE}", MR_PIPELINE),
        (
            "  rules:\n    - if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME != $CI_DEFAULT_BRANCH\n"
            "      when: never\n" + MR_RULE,
            MR_PIPELINE,
        ),
        (
            '  rules:\n    - if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "develop"\n'
            "      when: never\n" + MR_RULE,
            MR_PIPELINE,
        ),
        ("  only: [merge_requests]\n", MR_PIPELINE),
        ("", MR_PIPELINE),
        ('  rules:\n    - if: $CI_COMMIT_REF_NAME == "develop"\n', MR_PIPELINE),
        ("  rules:\n    - when: on_success\n", ""),
        (
            "  rules:\n    - if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == $CI_DEFAULT_BRANCH\n"
            "      changes: [src/**]\n      when: never\n" + MR_RULE,
            MR_PIPELINE,
        ),
    ],
    ids=[
        "never-after-a-matching-rule",
        "not-equals-in-place-of-equals",
        "never-on-another-branch",
        "only-merge-requests",
        "no-rules-in-a-merge-request-pipeline",
        "ref-name-is-the-source-branch",
        "rule-with-no-if",
        "never-only-on-some-changes",
    ],
)
def test_a_gitlab_near_miss_is_refused(released: Path, job: str, pipeline: str) -> None:
    assert len(hits(released, PIPELINE, gitlab(job, pipeline))) == 1


@pytest.mark.parametrize(
    ("name", "text", "fix"),
    [
        (
            WORKFLOW,
            github(PR, "needs.check.outputs.ready == 'true'"),
            (
                "Set the job's condition to "
                "`if: ${{ (needs.check.outputs.ready == 'true') && github.base_ref != 'main' }}`"
            ),
        ),
        (
            WORKFLOW,
            github("  pull_request:\n    branches: ['!old', main]\n"),
            GITHUB_FIX,
        ),
        (
            PIPELINE,
            gitlab('  rules:\n    - if: $DEPLOY_PREVIEW == "yes"\n'),
            GITLAB_RULES_FIX,
        ),
        (PIPELINE, gitlab("  extends: .elsewhere\n"), GITLAB_MOVE_FIX),
        (
            PIPELINE,
            gitlab("  rules:\n    - !reference [.shared, rules]\n" + MR_RULE),
            GITLAB_RULES_FIX,
        ),
        (
            "workflow",
            gitlab("", "workflow:\n  rules:\n    - !reference [.shared, rules]\n"),
            GITLAB_NEW_RULES_FIX,
        ),
    ],
    ids=[
        "github-condition",
        "github-filter",
        "gitlab-rule",
        "gitlab-outside-template",
        "gitlab-reference-rule",
        "gitlab-reference-workflow-rule",
    ],
)
def test_a_condition_the_reader_cannot_follow_is_refused(
    released: Path, name: str, text: str, fix: str
) -> None:
    way = "a pull request" if name == WORKFLOW else "a merge request"
    name = PIPELINE if name == "workflow" else name
    assert hits(released, name, text) == [
        f"{name}: job `deploy` deploys to staging on {way} into `main`{UNREAD}{DONE}{fix}"
    ]


def printed(hit: str) -> list[str]:
    return [part for i, part in enumerate(hit.split("`")) if i % 2][-3:]


def fixed(text: str, hit: str) -> str:
    """The text with the lines that `hit` prints added to its job, as a person adds them."""
    job, lines = hit.split("`")[1], printed(hit)
    on_github = hit.startswith(WORKFLOW)
    header, end = (f"  {job}:", 2) if on_github else (f"{job}:", 0)
    rules = [f"    {line}" for line in lines if line.strip().startswith(("-", "when"))]
    first = "Put these lines first" in hit
    out: list[str] = []
    inside = False
    for line in text.split("\n"):
        if line == header:
            inside = True
            out.append(line)
            out += (
                [f"    {lines[-1]}"]
                if on_github
                else []
                if first
                else ["  rules:", *rules]
            )
            continue
        inside = inside and not (line and len(line) - len(line.lstrip()) <= end)
        if inside and line.startswith(("    if:", "  only:", "  except:")):
            continue
        out.append(line)
        if inside and first and line == "  rules:":
            out += rules
    return "\n".join(out)


@pytest.mark.parametrize("default", ["main", "develop"])
@pytest.mark.parametrize(
    ("name", "text"),
    [
        (WORKFLOW, github()),
        (
            WORKFLOW,
            github(
                PR,
                "github.event_name != 'schedule'",
                extra=journeys(condition="always()"),
            ),
        ),
        (PIPELINE, gitlab(f"  rules:\n{MR_RULE}")),
        (
            PIPELINE,
            gitlab("") + "journeys:\n  needs: [deploy]\n  script: ./journeys.sh\n",
        ),
    ],
    ids=[
        "github-no-condition",
        "github-condition-and-always",
        "gitlab-rules",
        "gitlab-no-rules",
    ],
)
def test_the_printed_lines_make_the_refused_job_pass(
    released: Path, monkeypatch: pytest.MonkeyPatch, name: str, text: str, default: str
) -> None:
    monkeypatch.setenv("GITLAB_CI", "true")
    monkeypatch.setenv("CI_DEFAULT_BRANCH", default)
    found = hits(released, name, text)
    assert len(found) == text.count("needs:") + 1
    for hit in found:
        text = fixed(text, hit)
    assert hits(released, name, text) == []


@pytest.mark.parametrize(
    "job",
    [
        "  only: [develop, merge_requests]\n",
        "  except: [tags]\n",
        "  extends: .deploy\n",
    ],
    ids=["only", "except", "template-rules"],
)
def test_a_gitlab_job_with_only_or_template_rules_is_told_to_keep_its_limits(
    released: Path, job: str
) -> None:
    template = f".deploy:\n  rules:\n{MR_RULE}"
    text = template + gitlab(job)
    assert hits(released, PIPELINE, text) == [
        f"{PIPELINE}: job `deploy` deploys to staging on a merge request into `main`{DONE}{GITLAB_MOVE_FIX}"
    ]
    kept = (
        '  rules:\n    - if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"\n      when: never\n'
        '    - if: $CI_COMMIT_BRANCH == "develop"\n' + MR_RULE
    )
    assert hits(released, PIPELINE, template + gitlab(kept)) == []


@pytest.mark.parametrize(
    ("name", "text"),
    [
        (
            WORKFLOW,
            github("  pull_request:\n    branches: [develop]\n", extra=journeys()),
        ),
        (
            PIPELINE,
            gitlab(
                '  rules:\n    - if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "develop"\n'
                '    - if: $CI_COMMIT_BRANCH == "develop"\n'
            ),
        ),
    ],
)
def test_a_task_request_into_develop_with_a_staging_deploy_passes(
    released: Path, name: str, text: str
) -> None:
    assert hits(released, name, text) == []


@pytest.mark.parametrize(
    ("name", "text", "base"),
    [
        (WORKFLOW, github(environment="review"), "develop"),
        (
            PIPELINE,
            gitlab(f"  rules:\n{MR_RULE}", environment="review/$CI_COMMIT_REF_SLUG"),
            "develop",
        ),
        (WORKFLOW, github(), "main"),
        (PIPELINE, gitlab(f"  rules:\n{MR_RULE}"), "main"),
    ],
    ids=[
        "github-no-staging",
        "gitlab-no-staging",
        "github-base-main",
        "gitlab-base-main",
    ],
)
def test_a_project_with_no_staging_job_gets_no_new_line(
    released: Path, name: str, text: str, base: str
) -> None:
    assert hits(released, name, text, base) == []
    assert release_hits(released, {name: text}) == []


def test_the_staging_lines_print_under_the_production_header(released: Path) -> None:
    from release_deploys import RELEASE_HEADER
    from whole_project import workflow_kinds

    production = github("  push:\n    branches: [main]\n", environment="production")
    texts = {
        ".github/workflows/release.yml": production,
        WORKFLOW: github(),
        "hard-eng.gates.json": gates(),
    }
    kinds = dict(workflow_kinds(released, texts, set()))
    assert [hit.split(";")[0] for hit in kinds[RELEASE_HEADER]] == [
        ".github/workflows/staging.yml: job `deploy` deploys to staging on a pull request into `main`"
    ]
    assert (
        "a request into the release branch starts no staging deploy" in RELEASE_HEADER
    )
    alone = {WORKFLOW: github(), "hard-eng.gates.json": gates()}
    assert workflow_kinds(released, alone, set()) == []


def test_the_staging_reader_needs_no_yaml_library(
    released: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setitem(sys.modules, "yaml", None)
    assert len(hits(released, WORKFLOW, github())) == 1
    assert len(hits(released, PIPELINE, gitlab(f"  rules:\n{MR_RULE}"))) == 1
