"""The 17 findings of review round 1 and the real CI forms of installed projects each get their verdict from the staging rule (#1617)."""

from pathlib import Path

import pytest
from release_fixture import (
    DONE,
    GITHUB_WORDS,
    GITLAB_MOVE_FIX,
    MR_RULE,
    NEVER_ON_MAIN,
    PIPELINE,
    PR,
    UNREAD,
    WORKFLOW,
    chain,
    github,
    gitlab,
    hits,
    journeys,
    on_default,
    released_root,
    staging_jobs,
)

released = pytest.fixture(released_root)


@pytest.mark.parametrize(
    ("name", "text", "default", "jobs", "expect"),
    [
        (
            WORKFLOW,
            github(
                PR,
                "github.base_ref != 'main'\n      || github.event_name == 'pull_request'",
            ),
            "main",
            ["deploy"],
            "",
        ),
        (
            PIPELINE,
            gitlab(
                '  rules:\n    - if: $CI_COMMIT_BRANCH == "develop"\n'
                '        || $CI_PIPELINE_SOURCE == "merge_request_event"\n'
            ),
            "main",
            ["deploy"],
            "",
        ),
        (
            PIPELINE,
            gitlab("  rules:\n    - if: $CI_COMMIT_BRANCH == null\n"),
            "main",
            ["deploy"],
            "",
        ),
        (
            PIPELINE,
            gitlab("", "workflow:\n  rules:\n    - if: $CI_COMMIT_BRANCH == null\n"),
            "main",
            ["deploy"],
            "",
        ),
        (
            WORKFLOW,
            github(
                PR,
                "github.base_ref != 'main'",
                extra=journeys(
                    condition="success() || needs.deploy.result == 'skipped'"
                ),
            ),
            "main",
            ["journeys"],
            "",
        ),
        (
            PIPELINE,
            gitlab(
                f"  rules:\n{NEVER_ON_MAIN}{MR_RULE}"
                "journeys:\n  needs: [{job: deploy, optional: true}]\n  script: ./journeys.sh\n"
            ),
            "main",
            ["journeys"],
            "",
        ),
        (
            PIPELINE,
            gitlab(
                f"  rules:\n{NEVER_ON_MAIN}{MR_RULE}"
                "journeys:\n  needs:\n    - optional: true\n      job: deploy\n  script: ./journeys.sh\n"
            ),
            "main",
            ["journeys"],
            "",
        ),
        (
            PIPELINE,
            gitlab(
                f"  rules:\n{MR_RULE}journeys:\n  rules:\n{MR_RULE}      needs: [deploy]\n"
                "  script: ./journeys.sh\n"
            ),
            "main",
            ["deploy", "journeys"],
            "",
        ),
        (
            WORKFLOW,
            (
                "on: {pull_request: {branches: [main]}}\njobs:\n  deploy:\n    runs-on: ubuntu-latest\n"
                "    environment: staging\n"
            ),
            "main",
            ["deploy"],
            "",
        ),
        (
            WORKFLOW,
            github(PR, "'github.event_name == ''pull_request'''"),
            "main",
            ["deploy"],
            "",
        ),
        (WORKFLOW, github(PR, "github.event_name=='push'"), "main", [], ""),
        (
            WORKFLOW,
            github(PR, "github.event_name == 'PULL_REQUEST'"),
            "main",
            ["deploy"],
            "",
        ),
        (
            WORKFLOW,
            github("  pull_request_target:\n", "github.ref_name == 'MAIN'"),
            "main",
            ["deploy"],
            "",
        ),
        (
            WORKFLOW,
            github("  pull_request:\n    branches-ignore: ['*']\n"),
            "release/stable",
            ["deploy"],
            "on a pull request into `release/stable`" + UNREAD,
        ),
        (
            PIPELINE,
            gitlab(f"  rules:\n{NEVER_ON_MAIN}    - !reference [.shared, rules]\n"),
            "main",
            [],
            "",
        ),
        (
            PIPELINE,
            gitlab("  when: manual\n"),
            "main",
            ["deploy"],
            DONE + GITLAB_MOVE_FIX,
        ),
        (
            PIPELINE,
            ".deploy:\n  only: [merge_requests]\n" + gitlab("  extends: .deploy\n"),
            "main",
            ["deploy"],
            DONE + GITLAB_MOVE_FIX,
        ),
        (PIPELINE, gitlab("  except: [merge_requests]\n"), "main", [], ""),
        (
            WORKFLOW,
            github(PR, "\"contains(github.event.pull_request.title, 'deploy: ')\""),
            "main",
            ["deploy"],
            DONE + GITHUB_WORDS,
        ),
    ],
    ids=[
        "finding-01",
        "finding-02",
        "finding-03-job",
        "finding-03-workflow",
        "finding-04",
        "finding-05-inline",
        "finding-05-block",
        "finding-06",
        "finding-07",
        "finding-08-quoted",
        "finding-08-no-spaces",
        "finding-09",
        "finding-10",
        "finding-11",
        "finding-12",
        "finding-13",
        "finding-14",
        "finding-15",
        "finding-16",
    ],
)
def test_a_review_finding_is_judged_right(
    released: Path,
    monkeypatch: pytest.MonkeyPatch,
    name: str,
    text: str,
    default: str,
    jobs: list[str],
    expect: str,
) -> None:
    on_default(monkeypatch, default)
    found = hits(released, name, text)
    assert staging_jobs(found) == jobs
    assert all(expect in hit for hit in found)


def test_finding_17_the_release_flow_line_names_exactly_the_pass_forms() -> None:
    from conftest import SOURCE

    text = (SOURCE / ".agents/skills/he/references/integrations.md").read_text()
    line = next(
        row for row in text.split("\n") if row.startswith("  - Release flow = ")
    )
    for form in (
        "no `pull_request` or `pull_request_target` event",
        "`branches` of literal names without `main`",
        "`branches-ignore` with `main` as a literal name",
        "`github.base_ref != 'main'`",
        "`github.event.pull_request.base.ref != 'main'`",
        "`github.event_name != 'pull_request'`",
        "`github.event_name == 'push'`",
        '`if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"`',
        "`== $CI_DEFAULT_BRANCH`",
        "`when: never`",
        "`only` without `merge_requests`",
        "`except` with `merge_requests`",
        '`$CI_COMMIT_BRANCH == "<branch>"`',
        '`$CI_PIPELINE_SOURCE == "push"`',
        "does not take a needed job's guard",
    ):
        assert form in line
    assert "ref_name" not in line
    assert "refs/heads/<branch>" not in line


REAL_GITHUB = {
    "form-1": (
        "on:\n  push:\n    branches:\n      - main\n  pull_request:\n  workflow_dispatch:\n"
        "jobs:\n  deploy:\n    runs-on: ubuntu-latest\n"
        "    if: github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name == github.repository\n"
        "    environment: ${{ github.event_name == 'push' && 'production' || 'staging' }}\n"
        "    steps:\n      - run: ./deploy.sh\n"
    ),
    "form-2": (
        "on:\n  push:\n    branches: [main]\n    paths:\n      - 'p1/**'\n      - 'p2/**'\n  workflow_dispatch:\n"
        "jobs:\n  deploy:\n    runs-on: ubuntu-latest\n    if: github.ref == 'refs/heads/main'\n"
        "    environment: app-staging\n    steps:\n      - run: ./deploy.sh\n"
    ),
    "form-3": (
        "on:\n  push:\n    branches:\n      - main\n      - develop\n  pull_request:\n  workflow_dispatch:\n"
        "jobs:\n  job1:\n    runs-on: ubuntu-latest\n"
        "    if: github.event_name == 'push' && github.ref == 'refs/heads/develop'\n"
        "    steps:\n      - run: ./check.sh\n"
        "  deploy:\n    runs-on: ubuntu-latest\n    needs: job1\n"
        "    if: (!cancelled()) && (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name == github.repository)\n"
        "    environment: ${{ github.event_name == 'push' && github.ref == 'refs/heads/main' && 'production' || 'staging' }}\n"
        "    steps:\n      - run: ./deploy.sh\n"
    ),
    "form-4": (
        "on:\n  push:\n    branches: [develop, main]\n  pull_request:\n"
        '    branches: [develop, main, "**"]\n  workflow_dispatch:\n    inputs:\n'
        "      verification_only:\n        description: Run verification without any deploy job.\n"
        "        type: boolean\n        default: false\n"
        "jobs:\n  job1:\n    runs-on: ubuntu-latest\n    steps:\n      - run: ./check.sh\n"
        + "".join(
            f"  {job}:\n"
            "    if: github.event_name != 'pull_request' && !inputs.verification_only && "
            "needs.job1.outputs.ci_only != 'true' && "
            "(github.ref == 'refs/heads/develop' || github.ref == 'refs/heads/main')\n"
            "    needs: job1\n"
            "    environment: ${{ github.ref == 'refs/heads/develop' && 'staging' || 'production' }}\n"
            "    runs-on: ubuntu-latest\n    steps:\n      - run: ./deploy.sh\n"
            for job in ("deploy1", "deploy2")
        )
    ),
    "form-5": (
        'on:\n  schedule:\n    - cron: "0 23 * * *"\n  workflow_dispatch:\n'
        "jobs:\n  deploy:\n    runs-on: ubuntu-latest\n"
        "    if: github.ref == 'refs/heads/develop' || github.ref == 'refs/heads/main'\n"
        "    environment: staging\n    steps:\n      - run: ./deploy.sh\n"
    ),
}


@pytest.mark.parametrize(
    ("form", "base", "jobs"),
    [
        ("form-1", "main", []),
        ("form-2", "develop", []),
        ("form-3", "develop", ["deploy"]),
        ("form-4", "develop", []),
        ("form-5", "develop", []),
    ],
)
def test_a_real_github_form_gets_its_verdict(
    released: Path, form: str, base: str, jobs: list[str]
) -> None:
    found = hits(released, WORKFLOW, REAL_GITHUB[form], base)
    assert staging_jobs(found) == jobs


def test_the_real_github_refusal_names_the_form_that_makes_it_pass(
    released: Path,
) -> None:
    text = REAL_GITHUB["form-3"]
    found = hits(released, WORKFLOW, text)
    [hit] = [hit for hit in found if " deploys to staging " in hit]
    assert hit.endswith(DONE + GITHUB_WORDS)
    condition = "github.event.pull_request.head.repo.full_name == github.repository)"
    after = hits(
        released,
        WORKFLOW,
        text.replace(condition, condition + " && github.base_ref != 'main'"),
    )
    assert after == [other for other in found if other != hit]


REAL_RULES = (
    "  rules:\n    - if: '$CI_COMMIT_BRANCH == \"main\"'\n      when: never\n"
    "    - changes:\n        paths: *paths1\n  script: ./run.sh\n"
)
REAL_GITLAB = (
    "workflow:\n  rules:\n"
    "    - if: '$CI_PIPELINE_SOURCE == \"merge_request_event\"'\n"
    "    - if: '$CI_COMMIT_BRANCH == \"main\"'\n"
    "    - if: '$CI_COMMIT_BRANCH == \"develop\"'\n"
    ".paths1: &paths1\n  - a1/a2\n  - a1/a3/**/*\n  - a11*a12\n  - a25\n"
    ".template1:\n  image: alpine\n"
    ".template2:\n  extends: .template1\n"
    ".template3:\n  extends: .template2\n"
    ".template4:\n  extends: .template2\n"
    "job1:\n  extends: .template1\n  script: ./build.sh\n"
    "job2:\n  extends: .template1\n  rules:\n    - changes:\n        paths:\n          - a26/**/*\n"
    "  script: ./other.sh\n"
    "deploy1:\n  extends: .template3\n  environment:\n    name: staging\n"
    "  needs:\n    - job: job1\n    - job: job2\n      optional: true\n"
    + REAL_RULES
    + "deploy2:\n  extends: .template4\n  environment:\n    name: staging\n"
    "  needs:\n    - job: deploy1\n"
    + REAL_RULES
    + "journeys:\n  extends: .template1\n  environment:\n    name: staging\n    action: verify\n"
    "  needs:\n    - job: deploy2\n" + REAL_RULES
)


def test_the_real_gitlab_jobs_are_refused_together_and_pass_once_all_three_are_fixed(
    released: Path,
) -> None:
    found = hits(released, PIPELINE, REAL_GITLAB)
    assert staging_jobs(found) == ["deploy1", "deploy2", "journeys"]
    together = chain("deploy1", "deploy2", "journeys")
    assert all(hit.endswith(DONE + GITLAB_MOVE_FIX + together) for hit in found)
    assert UNREAD not in "".join(found)
    first = guarded(REAL_GITLAB, "deploy1")
    assert staging_jobs(hits(released, PIPELINE, first)) == ["deploy2", "journeys"]
    text = REAL_GITLAB
    for job in ("deploy1", "deploy2", "journeys"):
        text = guarded(text, job)
    assert hits(released, PIPELINE, text) == []


def guarded(text: str, job: str) -> str:
    """The pipeline with the named first rule added to the job's own `rules`, by hand."""
    at = text.index("  rules:\n", text.index(f"\n{job}:\n")) + len("  rules:\n")
    return text[:at] + NEVER_ON_MAIN + text[at:]


@pytest.mark.parametrize(
    ("name", "text", "jobs"),
    [
        (PIPELINE, REAL_GITLAB, ["deploy1", "deploy2", "journeys"]),
        (WORKFLOW, REAL_GITHUB["form-3"], ["deploy"]),
    ],
    ids=["gitlab", "github"],
)
def test_each_ci_file_loads_once_in_the_staging_rule(
    released: Path,
    monkeypatch: pytest.MonkeyPatch,
    name: str,
    text: str,
    jobs: list[str],
) -> None:
    from yaml.composer import Composer

    parses: list[str] = []
    real = Composer.get_single_node

    def counted(composer: Composer) -> object:
        parses.append(name)
        return real(composer)

    monkeypatch.setattr(Composer, "get_single_node", counted)
    assert staging_jobs(hits(released, name, text)) == jobs
    assert parses == [name]
