"""A request into the release branch starts no staging deploy job and no job that needs one, in a GitHub workflow or a GitLab pipeline (#1617)."""

from pathlib import Path

import pytest
from release_deploys import release_hits
from release_fixture import (
    COMMIT_BRANCH,
    DONE,
    GITHUB_WORDS,
    GITLAB_MOVE_FIX,
    MR_PIPELINE,
    MR_RULE,
    NEVER_ON_MAIN,
    NEVER_ON_RELEASE,
    ON_PUSH,
    PIPELINE,
    PR,
    UNLOADED,
    UNREAD,
    WORKFLOW,
    fixed,
    gates,
    github,
    gitlab,
    hits,
    journeys,
    on_default,
    printed,
    refused_on_request,
    released_root,
)

released = pytest.fixture(released_root)


def test_a_staging_deploy_that_a_release_request_starts_is_refused_on_github(
    released: Path,
) -> None:
    text = github(extra=journeys())
    assert hits(released, WORKFLOW, text) == [
        (
            ".github/workflows/staging.yml: job `deploy` deploys to staging on a pull request into `main`; "
            "that commit already deployed to staging and ran its journeys on the `develop` push. "
            "Set the job's condition to `if: github.base_ref != 'main'`. If the job also runs checks "
            "that the release request needs, move the deploy steps to a job of their own first"
        ),
        (
            ".github/workflows/staging.yml: job `journeys` runs after the staging deploy job `deploy` "
            "on a pull request into `main`; that commit already deployed to staging and ran its journeys "
            "on the `develop` push. Set the job's condition to `if: github.base_ref != 'main'`. If the job "
            "also runs checks that the release request needs, move the deploy steps to a job of their own first"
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
            "and `  when: never`. Change `deploy` and `journeys` together, as a job whose needed job "
            "is absent from the pipeline is an error"
        ),
        (
            ".gitlab-ci.yml: job `journeys` runs after the staging deploy job `deploy` on a merge request "
            "into `main`; that commit already deployed to staging and ran its journeys on the `develop` push. "
            "Give it these `rules:` lines: "
            '`- if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"`, `  when: never` and `- when: on_success`. '
            "Change `deploy` and `journeys` together, as a job whose needed job is absent from the pipeline is an error"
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
        f"  rules:\n{NEVER_ON_MAIN}{MR_RULE}"
        f"seed:\n  needs: [deploy]\n  rules:\n{NEVER_ON_MAIN}{MR_RULE}"
        "journeys:\n  needs:\n    - job: seed\n  script: ./journeys.sh\n"
    )
    assert hits(released, PIPELINE, pipeline) == []
    ruled = pipeline + f"  rules:\n{MR_RULE}"
    assert [hit.split(" on ")[0] for hit in hits(released, PIPELINE, ruled)] == [
        ".gitlab-ci.yml: job `journeys` runs after the staging deploy job `deploy`"
    ]


TARGET = "  push:\n    branches: [develop]\n  pull_request:\n  pull_request_target:\n"


@pytest.mark.parametrize(
    ("triggers", "deploy_if"),
    [
        ("  push:\n    branches: [develop]\n  workflow_dispatch:\n", ""),
        ("  pull_request:\n    branches: [develop, 'release-2']\n", ""),
        ("  pull_request_target:\n    branches: [develop]\n", ""),
        ("  pull_request:\n    branches-ignore: [main, 'feature/**']\n", ""),
        (PR, "github.base_ref != 'main'"),
        (PR, "${{ github.event.pull_request.base.ref != 'main' }}"),
        (PR, "github.event_name != 'pull_request'"),
        (PR, "github.event_name == 'push'"),
        (PR, "github.event_name=='push'"),
        (PR, "github.base_ref != 'MAIN'"),
        (PR, "${{ !cancelled() && (github.base_ref != 'main') }}"),
        (
            PR,
            "(github.actor == 'a' || github.actor == 'b') && github.base_ref != 'main'",
        ),
        (
            PR,
            "vars.on == 'true' && !inputs.only && github.event_name != 'pull_request'",
        ),
        (TARGET, "github.base_ref != 'main'"),
    ],
    ids=[
        "no-pull-request-event",
        "branches-of-literal-names-without-release",
        "target-branches-without-release",
        "branches-ignore-with-release-by-name",
        "base-ref",
        "pull-request-base-ref",
        "event-not-pull-request",
        "event-is-push",
        "event-is-push-without-spaces",
        "base-ref-in-another-case",
        "and-arm-in-brackets",
        "or-group-in-brackets-and-base-ref",
        "event-arm-among-others",
        "base-ref-with-a-target-event",
    ],
)
def test_a_github_pass_form_passes(
    released: Path, triggers: str, deploy_if: str
) -> None:
    assert hits(released, WORKFLOW, github(triggers, deploy_if)) == []


def test_a_github_guard_on_a_needed_job_passes_a_job_with_no_condition(
    released: Path,
) -> None:
    text = (
        f"on:\n{PR}jobs:\n  gate:\n    if: github.base_ref != 'main'\n    runs-on: ubuntu-latest\n"
        "  deploy:\n    needs: gate\n    environment: staging\n    runs-on: ubuntu-latest\n"
    )
    assert hits(released, WORKFLOW, text) == []


@pytest.mark.parametrize(
    ("triggers", "deploy_if", "unread"),
    [
        ("  push:\n  pull_request:\n    types: [closed]\n", "", False),
        ("  pull_request_target:\n", "", False),
        ("  pull_request:\n    branches: [main]\n", "", False),
        ("  pull_request:\n    branches: [Main]\n", "", False),
        ("  pull_request:\n    branches: ['**']\n", "", True),
        ("  pull_request:\n    branches: ['release/*']\n", "", True),
        ("  pull_request:\n    branches-ignore: [develop]\n", "", False),
        ("  pull_request:\n    branches-ignore: ['ma*']\n", "", True),
        (
            "  pull_request:\n    branches: [develop]\n    branches-ignore: [main]\n",
            "",
            True,
        ),
        (PR, "github.base_ref == 'main'", False),
        (PR, "github.base_ref != 'develop'", False),
        (PR, "github.head_ref != 'main'", False),
        (PR, "${{ 'main' != github.base_ref }}", False),
        (PR, "${{ !(github.base_ref != 'main') }}", False),
        (PR, 'github.base_ref != "main"', False),
        (PR, "github.event.pull_request.base.ref == 'main'", False),
        (PR, "github.event.pull_request.head.ref != 'main'", False),
        (TARGET, "github.event_name != 'pull_request'", False),
        (PR, "github.event_name != 'pull_request_target'", False),
        (TARGET, "github.event_name == 'push'", False),
        (PR, "github.event_name != 'push'", False),
        (PR, "github.base_ref != 'main' || github.event_name == 'pull_request'", False),
        (
            PR,
            "(github.actor == 'a') || (github.actor == 'b') && github.base_ref != 'main'",
            False,
        ),
        (PR, "github.ref == 'refs/heads/develop'", False),
        (PR, "github.ref_name == 'develop'", False),
    ],
    ids=[
        "closed-pull-request",
        "target-event-with-no-filter",
        "branches-with-release",
        "branches-with-release-in-another-case",
        "branches-glob-with-release",
        "branches-glob-without-release",
        "branches-ignore-without-release",
        "branches-ignore-glob",
        "branches-and-branches-ignore",
        "base-ref-equals",
        "base-ref-not-another-branch",
        "head-ref-in-place-of-base-ref",
        "base-ref-on-the-right",
        "base-ref-negated",
        "base-ref-in-double-quotes",
        "pull-request-base-ref-equals",
        "pull-request-head-ref",
        "event-not-pull-request-with-a-target-event",
        "event-not-the-target-event",
        "event-is-push-with-a-target-event",
        "event-is-not-push",
        "or-arm-lets-the-request-through",
        "or-at-the-top-level",
        "ref-is-another-branch",
        "ref-name-is-another-branch",
    ],
)
def test_a_github_near_miss_is_refused(
    released: Path, triggers: str, deploy_if: str, unread: bool
) -> None:
    found = hits(released, WORKFLOW, github(triggers, deploy_if))
    assert [hit.split(DONE)[0] for hit in found] == [
        f"{WORKFLOW}: job `deploy` deploys to staging on a pull request into `main`{UNREAD if unread else ''}"
    ]


@pytest.mark.parametrize(
    ("job", "pipeline"),
    [
        (f"  rules:\n{NEVER_ON_RELEASE}{MR_RULE}", MR_PIPELINE),
        (f"  rules:\n{NEVER_ON_MAIN}{MR_RULE}", MR_PIPELINE),
        ("", "workflow:\n  rules:\n" + NEVER_ON_RELEASE + MR_RULE),
        (f"  rules:\n{MR_RULE}", "workflow:\n  rules:\n" + NEVER_ON_MAIN + MR_RULE),
        ("  only: [develop]\n", MR_PIPELINE),
        ("  only:\n    refs: [develop, schedules]\n", MR_PIPELINE),
        ("  except: [merge_requests]\n", MR_PIPELINE),
        (f"  rules:\n{COMMIT_BRANCH}{ON_PUSH}", MR_PIPELINE),
        (f"  rules:\n{COMMIT_BRANCH}      when: never\n{ON_PUSH}", MR_PIPELINE),
        ("", f"workflow:\n  rules:\n{COMMIT_BRANCH}"),
        ("", ""),
    ],
    ids=[
        "never-on-the-default-branch",
        "never-on-the-branch-by-name",
        "never-first-in-the-workflow",
        "never-first-in-the-workflow-and-job-rules",
        "only-without-merge-requests",
        "only-refs-without-merge-requests",
        "except-merge-requests-and-no-only",
        "every-rule-a-branch-or-push-rule",
        "every-rule-a-branch-or-push-rule-with-when",
        "workflow-every-rule-a-branch-rule",
        "no-limits-and-no-workflow-rules",
    ],
)
def test_a_gitlab_pass_form_passes(
    released: Path, monkeypatch: pytest.MonkeyPatch, job: str, pipeline: str
) -> None:
    on_default(monkeypatch, "main")
    assert hits(released, PIPELINE, gitlab(job, pipeline)) == []


@pytest.mark.parametrize(
    ("job", "pipeline", "default", "unread"),
    [
        (f"  rules:\n{MR_RULE}{NEVER_ON_MAIN}", MR_PIPELINE, "main", False),
        (
            '  rules:\n    - if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"\n'
            + MR_RULE,
            MR_PIPELINE,
            "main",
            False,
        ),
        (
            '  rules:\n    - if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME != "main"\n      when: never\n'
            + MR_RULE,
            MR_PIPELINE,
            "main",
            False,
        ),
        (
            '  rules:\n    - if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "develop"\n      when: never\n'
            + MR_RULE,
            MR_PIPELINE,
            "main",
            False,
        ),
        (
            '  rules:\n    - if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"\n'
            "      changes: [src/**]\n      when: never\n" + MR_RULE,
            MR_PIPELINE,
            "main",
            False,
        ),
        (
            "  rules:\n    - if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == 'main'\n      when: never\n"
            + MR_RULE,
            MR_PIPELINE,
            "main",
            False,
        ),
        (
            (
                '  rules:\n    - if: $CI_PIPELINE_SOURCE == "merge_request_event" && '
                '$CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"\n      when: never\n    - when: on_success\n'
            ),
            MR_PIPELINE,
            "main",
            False,
        ),
        (f"  rules:\n{NEVER_ON_RELEASE}{MR_RULE}", MR_PIPELINE, "develop", False),
        ("  only: [merge_requests]\n", MR_PIPELINE, "main", False),
        ("  except: [tags]\n", MR_PIPELINE, "main", False),
        (
            f"  rules:\n{COMMIT_BRANCH}    - changes: [src/**]\n",
            MR_PIPELINE,
            "main",
            False,
        ),
        ("  rules:\n    - if: $CI_COMMIT_BRANCH == null\n", MR_PIPELINE, "main", False),
        (
            '  rules:\n    - if: $CI_COMMIT_BRANCH != "develop"\n',
            MR_PIPELINE,
            "main",
            False,
        ),
        (
            '  rules:\n    - if: $CI_COMMIT_BRANCH=="develop"\n',
            MR_PIPELINE,
            "main",
            False,
        ),
        (
            '  rules:\n    - if: $CI_COMMIT_REF_NAME == "develop"\n',
            MR_PIPELINE,
            "main",
            False,
        ),
        (f"  rules:\n{MR_RULE}", MR_PIPELINE, "main", False),
        (
            '  rules:\n    - if: $CI_PIPELINE_SOURCE != "merge_request_event"\n',
            MR_PIPELINE,
            "main",
            False,
        ),
        ("", MR_PIPELINE, "main", False),
        ("", "include: [{local: ci/rules.yml}]\n", "main", True),
    ],
    ids=[
        "never-after-a-matching-rule",
        "target-rule-without-never",
        "never-with-not-equals",
        "never-on-another-branch",
        "never-with-changes",
        "never-with-single-quotes-inside",
        "never-with-the-pipeline-source",
        "never-on-the-default-branch-when-it-is-develop",
        "only-merge-requests",
        "except-without-merge-requests",
        "a-rule-with-no-if",
        "commit-branch-is-null",
        "commit-branch-not-equals",
        "commit-branch-without-spaces",
        "ref-name-is-the-source-branch",
        "merge-request-source",
        "not-a-merge-request-source",
        "no-limits-in-a-merge-request-pipeline",
        "no-limits-and-an-included-workflow",
    ],
)
def test_a_gitlab_near_miss_is_refused(
    released: Path,
    monkeypatch: pytest.MonkeyPatch,
    job: str,
    pipeline: str,
    default: str,
    unread: bool,
) -> None:
    on_default(monkeypatch, default)
    found = hits(released, PIPELINE, gitlab(job, pipeline))
    assert [hit.split(DONE)[0] for hit in found] == [
        f"{PIPELINE}: job `deploy` deploys to staging on a merge request into `main`{UNREAD if unread else ''}"
    ]


@pytest.mark.parametrize(
    ("name", "text"),
    [
        (WORKFLOW, "on: 5\njobs:\n  deploy:\n    environment: staging\n"),
        (WORKFLOW, github("  pull_request:\n    branches: main\n")),
        (WORKFLOW, github(PR, "true")),
        (WORKFLOW, github(PR, "github.base_ref != 'main' && (github.actor")),
        (
            WORKFLOW,
            github(PR).replace(
                "    environment:", "    needs: {gate: 1}\n    environment:"
            ),
        ),
        (PIPELINE, gitlab("", 'workflow:\n  rules: "never"\n')),
        (PIPELINE, gitlab("  rules:\n    - !reference [.shared, rules]\n" + MR_RULE)),
        (PIPELINE, gitlab("  rules:\n    - if: true\n")),
        (PIPELINE, gitlab("  needs: [{name: build}]\n")),
        (PIPELINE, gitlab("  only: 5\n")),
        (PIPELINE, gitlab('  only:\n    variables: [$DEPLOY == "yes"]\n')),
        (PIPELINE, gitlab("  extends: .elsewhere\n")),
    ],
    ids=[
        "github-triggers",
        "github-branch-filter",
        "github-condition-type",
        "github-condition-brackets",
        "github-needs",
        "gitlab-workflow-rules",
        "gitlab-reference-rule",
        "gitlab-condition-type",
        "gitlab-needs",
        "gitlab-only",
        "gitlab-only-without-refs",
        "gitlab-template-outside-the-file",
    ],
)
def test_an_unknown_shape_is_refused_as_one_the_reader_cannot_read(
    released: Path, name: str, text: str
) -> None:
    found, way = refused_on_request(released, name, text)
    assert found == [
        f"{name}: job `deploy` deploys to staging on {way} into `main`{UNREAD}"
    ]


@pytest.mark.parametrize(
    ("name", "text"),
    [
        (
            WORKFLOW,
            github(PR, "github.base_ref != 'main'")
            + "  journeys:\n    needs: {deploy: 1}\n    runs-on: ubuntu-latest\n",
        ),
        (
            WORKFLOW,
            github(PR, "github.base_ref != 'main'")
            + "  journeys:\n    needs: [deploy, 5]\n    runs-on: ubuntu-latest\n",
        ),
        (
            PIPELINE,
            gitlab(
                f"  rules:\n{NEVER_ON_MAIN}{MR_RULE}journeys:\n  needs: [{{name: deploy}}]\n"
                f"  rules:\n{MR_RULE}  script: ./journeys.sh\n"
            ),
        ),
        (
            PIPELINE,
            gitlab(
                f"  rules:\n{NEVER_ON_MAIN}{MR_RULE}journeys:\n  needs: deploy\n"
                f"  rules:\n{MR_RULE}  script: ./journeys.sh\n"
            ),
        ),
    ],
    ids=["github-mapping", "github-number", "gitlab-mapping", "gitlab-one-name"],
)
def test_a_job_whose_needs_the_reader_cannot_read_is_refused_beside_a_staging_deploy(
    released: Path, name: str, text: str
) -> None:
    found, way = refused_on_request(released, name, text)
    assert found == [
        (
            f"{name}: job `journeys` may run after the staging deploy job `deploy`, "
            f"as the reader cannot read its `needs`, on {way} into `main`"
        )
    ]


@pytest.mark.parametrize(
    "job",
    [
        "  needs: [{pipeline: $PARENT_PIPELINE_ID, job: prep}]\n"
        + f"  rules:\n{MR_RULE}",
        "  needs: [{project: group/other, job: prep, ref: main}]\n"
        + f"  rules:\n{MR_RULE}",
        "  rules: !reference [.from_an_include, rules]\n",
    ],
    ids=["pipeline-need", "project-need", "rules-from-an-include"],
)
def test_a_job_that_names_no_local_need_gets_no_line_beside_a_guarded_staging_deploy(
    released: Path, job: str
) -> None:
    text = gitlab(f"  rules:\n{NEVER_ON_MAIN}{MR_RULE}build:\n{job}  script: ./b.sh\n")
    assert hits(released, PIPELINE, text) == []


@pytest.mark.parametrize(
    ("name", "text"),
    [
        (WORKFLOW, "on: [push\njobs:\n  deploy:\n    environment: staging\n"),
        (PIPELINE, "deploy:\n  environment: staging\n  script: [./deploy.sh\n"),
    ],
    ids=["github", "gitlab"],
)
def test_a_staging_file_that_does_not_load_is_refused(
    released: Path, name: str, text: str
) -> None:
    assert hits(released, name, text) == [f"{name}: {UNLOADED}"]


@pytest.mark.parametrize(
    ("name", "text"),
    [
        (WORKFLOW, github()),
        (PIPELINE, gitlab(f"  rules:\n{MR_RULE}")),
        (WORKFLOW, "on: [push\njobs:\n  deploy:\n    environment: staging\n"),
    ],
    ids=["github", "gitlab", "unloaded"],
)
def test_without_pyyaml_the_staging_rule_leaves_the_file_to_the_run_that_has_it(
    released: Path, monkeypatch: pytest.MonkeyPatch, name: str, text: str
) -> None:
    import sys

    monkeypatch.setitem(sys.modules, "yaml", None)
    assert hits(released, name, text) == []


def kept_events(before: str, after: str, hit: str) -> None:
    """The printed lines change only the job's condition, and the new condition holds wherever the old one held but on a request into the release branch."""
    import yaml

    job = hit.split("`")[1]
    old, new = yaml.safe_load(before), yaml.safe_load(after)
    old_job, new_job = (
        (old["jobs"][job], new["jobs"][job])
        if hit.startswith(WORKFLOW)
        else (old[job], new[job])
    )
    key = "if" if hit.startswith(WORKFLOW) else "rules"
    was, now = old_job.pop(key, None), new_job.pop(key)
    assert (old, old_job) == (new, new_job)
    if key == "if":
        guard = "github.base_ref != 'main'"
        inner = (
            None if was is None else was.removeprefix("${{").removesuffix("}}").strip()
        )
        assert now == (guard if inner is None else f"${{{{ ({inner}) && {guard} }}}}")
    else:
        never = {
            "if": '$CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"',
            "when": "never",
        }
        assert now == [never, *(was or [{"when": "on_success"}])]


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
        (WORKFLOW, github(PR, "${{ github.actor != 'bot' }}")),
        (PIPELINE, gitlab(f"  rules:\n{MR_RULE}")),
        (
            PIPELINE,
            gitlab("") + "journeys:\n  needs: [deploy]\n  script: ./journeys.sh\n",
        ),
    ],
    ids=[
        "github-no-condition",
        "github-condition-and-always",
        "github-whole-expression",
        "gitlab-rules",
        "gitlab-no-rules",
    ],
)
def test_the_printed_lines_make_the_refused_job_pass(
    released: Path, monkeypatch: pytest.MonkeyPatch, name: str, text: str, default: str
) -> None:
    import yaml

    on_default(monkeypatch, default)
    found = hits(released, name, text)
    assert len(found) == text.count("needs:") + 1
    for hit in found:
        lines = printed(hit)
        assert yaml.safe_load("\n".join(lines)) is not None
        after = fixed(text, hit)
        kept_events(text, after, hit)
        text = after
    assert hits(released, name, text) == []


@pytest.mark.parametrize(
    ("name", "text", "fix"),
    [
        (
            WORKFLOW,
            github(PR, "\"contains(github.event.pull_request.title, 'deploy: ')\""),
            GITHUB_WORDS,
        ),
        (WORKFLOW, github(PR, "\"github.actor != 'bot'\""), GITHUB_WORDS),
        (
            WORKFLOW,
            github(PR, ">-\n      github.actor != 'bot'"),
            GITHUB_WORDS,
        ),
        (PIPELINE, gitlab("  when: manual\n"), GITLAB_MOVE_FIX),
        (PIPELINE, gitlab("  only: [develop, merge_requests]\n"), GITLAB_MOVE_FIX),
        (PIPELINE, gitlab("  except: [tags]\n"), GITLAB_MOVE_FIX),
        (
            PIPELINE,
            f".deploy:\n  rules:\n{MR_RULE}" + gitlab("  extends: .deploy\n"),
            GITLAB_MOVE_FIX,
        ),
        (
            PIPELINE,
            ".deploy:\n  only: [merge_requests]\n"
            + gitlab(f"  extends: .deploy\n  rules:\n{MR_RULE}"),
            GITLAB_MOVE_FIX,
        ),
        (PIPELINE, gitlab(f"  when: manual\n  rules:\n{MR_RULE}"), GITLAB_MOVE_FIX),
        (
            PIPELINE,
            gitlab(
                "  rules:\n    - !reference [.shared, rules]\n",
                "workflow:\n  rules:\n    - !reference [.shared, rules]\n",
            ),
            GITLAB_MOVE_FIX,
        ),
    ],
    ids=[
        "github-colon-in-a-quoted-condition",
        "github-quoted-condition",
        "github-block-condition",
        "gitlab-manual-job",
        "gitlab-only",
        "gitlab-except",
        "gitlab-template-rules",
        "gitlab-template-only",
        "gitlab-manual-job-with-rules",
        "gitlab-reference-rules",
    ],
)
def test_a_job_whose_exact_lines_the_check_cannot_print_gets_the_rule_in_words(
    released: Path, name: str, text: str, fix: str
) -> None:
    found = hits(released, name, text)
    assert len(found) == 1
    assert found[0].endswith(DONE + fix)


@pytest.mark.parametrize(
    ("name", "text"),
    [
        (
            WORKFLOW,
            github("  pull_request:\n    branches: [develop]\n", extra=journeys()),
        ),
        (
            PIPELINE,
            gitlab(f"  rules:\n{NEVER_ON_MAIN}{MR_RULE}{COMMIT_BRANCH}"),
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
