"""The staging rule reads each GitLab job, a pages job too, judges a value of another type as unread, and prints exact GitLab lines only for rules written at the job (#1617)."""

from pathlib import Path

import pytest
from release_fixture import (
    DONE,
    GITLAB_MOVE_FIX,
    GITLAB_RULES_FIX,
    MR_PIPELINE,
    MR_RULE,
    NEVER_ON_MAIN,
    PIPELINE,
    PR,
    UNREAD,
    WORKFLOW,
    fixed,
    github,
    gitlab,
    printed,
    released_root,
    staging_jobs,
)
from release_fixture import (
    hits as staging_hits_of,
)

released = pytest.fixture(released_root)

GLOBAL_BY_SOURCE = {
    "default": "global keyword",
    "include": "global keyword",
    "stages": "global keyword",
    "variables": "global keyword",
    "workflow": "global keyword",
    "spec": "header keyword",
    "image": "global keyword, deprecated",
    "services": "global keyword, deprecated",
    "cache": "global keyword, deprecated",
    "before_script": "global keyword, deprecated",
    "after_script": "global keyword, deprecated",
}
PAGES = (
    'workflow:\n  rules:\n    - if: $CI_PIPELINE_SOURCE == "merge_request_event"\n'
    "pages:\n  environment: preview/$CI_COMMIT_REF_SLUG\n  rules:\n"
    f"{MR_RULE}  script: ./publish.sh\n"
    "journeys:\n  needs: [pages]\n  rules:\n"
    f"{MR_RULE}  script: ./journeys.sh\n"
)


def test_a_gitlab_pages_job_is_a_job(released: Path) -> None:
    assert staging_jobs(staging_hits_of(released, PIPELINE, PAGES)) == [
        "pages",
        "journeys",
    ]


def test_each_key_that_the_gitlab_reader_leaves_out_is_no_job_by_the_keyword_reference() -> (
    None
):
    from gitlab_ci import GITLAB_GLOBAL_KEYS

    assert set(GITLAB_GLOBAL_KEYS) == set(GLOBAL_BY_SOURCE)


TYPES = {
    "true": "true",
    "false": "false",
    "integer": "5",
    "list": "[a]",
    "mapping": "{a: b}",
    "null": "",
}
PLACES = {
    "github-if": (github(PR, "@"), set()),
    "github-on": (
        "on: @\njobs:\n  deploy:\n    runs-on: ubuntu-latest\n    environment: staging\n",
        {"list", "mapping"},
    ),
    "github-branches": (github("  pull_request:\n    branches: @\n"), {"list"}),
    "github-branches-ignore": (
        github("  pull_request:\n    branches-ignore: @\n"),
        {"list"},
    ),
    "github-needs": (
        github(PR, "github.base_ref != 'main'")
        + "  journeys:\n    needs: @\n    runs-on: ubuntu-latest\n",
        {"list"},
    ),
    "github-environment": (github(PR, environment="@"), {"mapping"}),
    "gitlab-rules": (gitlab("  rules: @\n"), {"list"}),
    "gitlab-rule-item": (gitlab("  rules:\n    - @\n"), {"mapping"}),
    "gitlab-rule-if": (
        gitlab("  rules:\n    - if: @\n      when: never\n" + MR_RULE),
        set(),
    ),
    "gitlab-rule-when": (
        gitlab(
            '  rules:\n    - if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "main"\n'
            "      when: @\n" + MR_RULE
        ),
        set(),
    ),
    "gitlab-only": (gitlab("  only: @\n"), {"list"}),
    "gitlab-except": (gitlab("  except: @\n"), {"list"}),
    "gitlab-when": (gitlab(f"  when: @\n  rules:\n{MR_RULE}"), set()),
    "gitlab-needs": (
        gitlab(
            f"  rules:\n{NEVER_ON_MAIN}{MR_RULE}journeys:\n  needs: @\n"
            f"  rules:\n{MR_RULE}  script: ./journeys.sh\n"
        ),
        {"list"},
    ),
    "gitlab-environment": (
        gitlab(f"  rules:\n{MR_RULE}", environment="@"),
        {"mapping"},
    ),
    "gitlab-extends": (gitlab("  extends: @\n"), {"list"}),
}
CASES = [
    (place, kind)
    for place, (_, read) in PLACES.items()
    for kind in TYPES
    if kind not in read and (place, kind) != ("github-if", "false")
]


@pytest.mark.parametrize(
    ("place", "kind"), CASES, ids=[f"{place}-{kind}" for place, kind in CASES]
)
def test_a_value_of_another_type_is_unread_and_never_an_error(
    released: Path, place: str, kind: str
) -> None:
    text = PLACES[place][0].replace("@", TYPES[kind])
    found = staging_hits_of(
        released, PIPELINE if place.startswith("gitlab") else WORKFLOW, text
    )
    heads = [hit.split(DONE)[0] for hit in found]
    assert len(heads) == 1
    assert UNREAD in heads[0] or "as the reader cannot read its `" in heads[0]
    assert "Set the job's condition" not in found[0]
    assert "Put these lines first" not in found[0]


@pytest.mark.parametrize(
    ("condition", "lines", "unread"),
    [
        ("false", 0, False),
        ("'false'", 1, False),
        ("${{ false }}", 1, False),
        ("true", 1, True),
    ],
    ids=["boolean-false", "text-false", "expression-false", "boolean-true"],
)
def test_only_the_github_boolean_false_condition_is_a_job_that_never_runs(
    released: Path, condition: str, lines: int, unread: bool
) -> None:
    found = staging_hits_of(released, WORKFLOW, github(PR, condition))
    assert len(found) == lines
    assert all((UNREAD in hit) == unread for hit in found)


COMMON = ".common:\n  rules:\n" + MR_RULE
ORIGINS = {
    "reference-value": gitlab(
        "  rules: !reference [.common, rules]\n", MR_PIPELINE + COMMON
    ),
    "reference-item": gitlab(
        "  rules:\n    - !reference [.common, rules]\n", MR_PIPELINE + COMMON
    ),
    "alias": gitlab(
        "  rules: *shared\n", MR_PIPELINE + ".lists:\n  mr: &shared\n" + MR_RULE
    ),
    "extends": gitlab("  extends: .common\n", MR_PIPELINE + COMMON),
    "included-template": gitlab(
        "  extends: .remote\n", MR_PIPELINE + "include:\n  - local: templates.yml\n"
    ),
    "item-alias": gitlab(
        "  rules:\n    - *mr\n",
        MR_PIPELINE
        + '.items:\n  - &mr\n    if: $CI_PIPELINE_SOURCE == "merge_request_event"\n',
    ),
    "job-alias": MR_PIPELINE
    + ".base: &base\n  environment: staging\n  script: ./deploy.sh\n"
    + f"  rules:\n{MR_RULE}deploy: *base\n",
    "plain-list": gitlab(f"  rules:\n{MR_RULE}"),
}


@pytest.mark.parametrize("origin", ORIGINS)
def test_exact_gitlab_lines_print_only_for_rules_written_at_the_job(
    released: Path, origin: str
) -> None:
    found = staging_hits_of(released, PIPELINE, ORIGINS[origin])
    assert len(found) == 1
    fix = found[0].split(DONE)[1]
    want = GITLAB_RULES_FIX if origin == "plain-list" else GITLAB_MOVE_FIX
    assert fix.startswith(want)


def test_a_github_job_written_as_an_alias_gets_the_rule_in_words(
    released: Path,
) -> None:
    text = (
        github(PR, "github.actor != 'bot'").replace(
            "  deploy:\n", "  deploy: &deploy\n"
        )
        + "  again: *deploy\n"
    )
    found = staging_hits_of(released, WORKFLOW, text)
    assert len(found) == 2
    assert all(hit.split(DONE)[1].startswith("Make ") for hit in found)


OTHER_GITHUB = (
    "  review:\n    runs-on: ubuntu-latest\n    environment: preview\n"
    "    steps:\n      - run: ./review.sh\n"
    "  guarded:\n    if: github.base_ref != 'main'\n    runs-on: ubuntu-latest\n"
    "    environment: staging\n    steps:\n      - run: ./guarded.sh\n"
)
OTHER_GITLAB = (
    f"review:\n  environment: preview\n  script: ./review.sh\n  rules:\n{MR_RULE}"
    "guarded:\n  environment: staging\n  script: ./guarded.sh\n"
    f"  rules:\n{NEVER_ON_MAIN}{MR_RULE}"
)
EXACT = {
    "github-no-condition": (WORKFLOW, github(extra=OTHER_GITHUB)),
    "github-plain-condition": (
        WORKFLOW,
        github(PR, "github.actor != 'bot'", extra=OTHER_GITHUB),
    ),
    "github-whole-expression": (
        WORKFLOW,
        github(PR, "${{ github.actor != 'bot' }}", extra=OTHER_GITHUB),
    ),
    "gitlab-own-rules": (PIPELINE, gitlab(f"  rules:\n{MR_RULE}") + OTHER_GITLAB),
    "gitlab-no-rules": (PIPELINE, gitlab("") + OTHER_GITLAB),
}


def by_job(found: list[str]) -> dict[str, str]:
    return {hit.split("`")[1]: hit for hit in found}


@pytest.mark.parametrize("case", EXACT)
def test_the_printed_lines_of_one_job_change_only_that_job(
    released: Path, case: str
) -> None:
    name, text = EXACT[case]
    before = by_job(staging_hits_of(released, name, text))
    assert sorted(before) == ["deploy", "review"]
    assert printed(before["deploy"])
    assert not before["deploy"].split(DONE)[1].startswith(("Make ", "Give it `rules:`"))
    after = by_job(staging_hits_of(released, name, fixed(text, before["deploy"])))
    assert after == {"review": before["review"]}
