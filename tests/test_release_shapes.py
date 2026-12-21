"""The staging rule reads each GitLab job, a pages job too, judges a value of another type as unread, and prints exact GitLab lines only for rules written at the job (#1617)."""

from pathlib import Path

import pytest
from release_fixture import (
    DONE,
    MR_RULE,
    NEVER_ON_MAIN,
    PIPELINE,
    PR,
    UNREAD,
    WORKFLOW,
    github,
    gitlab,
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
