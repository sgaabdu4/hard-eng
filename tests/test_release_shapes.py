"""The staging rule reads each GitLab job, a pages job too, judges a value of another type as unread, and gives each refusal the rule in words, never lines to insert (#1617)."""

from pathlib import Path

import pytest
from release_fixture import (
    DONE,
    MR_PIPELINE,
    MR_RULE,
    NEEDS_UNREAD,
    NEVER_ON_MAIN,
    PIPELINE,
    PR,
    SHARED,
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


WORDS = ("Make `github.base_ref != 'main'` ", "Give it `rules:` whose first item ")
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
    assert found[0].split(DONE)[1].startswith(WORDS)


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
    "item-alias": gitlab(
        "  rules:\n    - *mr\n",
        MR_PIPELINE
        + '.items:\n  - &mr\n    if: $CI_PIPELINE_SOURCE == "merge_request_event"\n',
    ),
    "extends": gitlab("  extends: .common\n", MR_PIPELINE + COMMON),
    "included-template": gitlab(
        "  extends: .remote\n", MR_PIPELINE + "include:\n  - local: templates.yml\n"
    ),
    "plain-list": gitlab(f"  rules:\n{MR_RULE}"),
}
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
GUARD = "    if: github.base_ref != 'main'\n"
BOT = "    if: github.actor != 'bot'\n"
BOT_GUARDED = "    if: github.actor != 'bot' && github.base_ref != 'main'\n"
DEPLOY_RULES = "  script: ./deploy.sh\n  rules:\n"
SHARED_RULES = (
    MR_PIPELINE
    + f"deploy:\n  environment: staging\n{DEPLOY_RULES}{MR_RULE}"
    + "review:\n  environment: preview\n  script: ./review.sh\n"
    + "  rules: !reference [deploy, rules]\n"
    + "copy:\n  extends: deploy\n"
    + "lint:\n  script: ./lint.sh\n  rules: !reference [deploy, rules]\n"
    + f"other:\n  environment: preview\n  script: ./other.sh\n  rules:\n{MR_RULE}"
)
INLINE_NEVER = (
    "[{if: '$CI_MERGE_REQUEST_TARGET_BRANCH_NAME == \"main\"', when: never}, "
    "{when: on_success}]"
)
PASS_FORMS = {
    "github-alias-with-no-condition": (
        WORKFLOW,
        github(PR).replace("  deploy:\n", "  deploy: &deploy\n")
        + "  again: *deploy\n"
        + OTHER_GITHUB,
        [("  deploy: &deploy\n", "  deploy: &deploy\n" + GUARD)],
        {"deploy", "again"},
    ),
    "gitlab-rules-shared-by-reference-and-extends": (
        PIPELINE,
        SHARED_RULES,
        [
            (DEPLOY_RULES, DEPLOY_RULES + NEVER_ON_MAIN),
            (
                "./lint.sh\n  rules: !reference [deploy, rules]\n",
                f"./lint.sh\n  rules:\n{MR_RULE}",
            ),
        ],
        {"deploy", "review", "copy"},
    ),
    "github-unread-needs": (
        WORKFLOW,
        github(PR, "github.actor != 'bot'", extra=OTHER_GITHUB).replace(
            "    environment: staging\n    steps:\n      - run: ./deploy.sh\n",
            "    needs: {build: true}\n"
            "    environment: staging\n    steps:\n      - run: ./deploy.sh\n",
        ),
        [(BOT, BOT_GUARDED)],
        {"deploy"},
    ),
    "gitlab-unread-needs": (
        PIPELINE,
        gitlab(f"  needs: build\n  rules:\n{MR_RULE}")
        + "build:\n  script: ./build.sh\n"
        + OTHER_GITLAB,
        [("  needs: build\n  rules:\n", "  needs: build\n  rules:\n" + NEVER_ON_MAIN)],
        {"deploy"},
    ),
    "gitlab-inline-rules": (
        PIPELINE,
        gitlab("  rules: [{when: on_success}]\n") + OTHER_GITLAB,
        [("  rules: [{when: on_success}]\n", f"  rules: {INLINE_NEVER}\n")],
        {"deploy"},
    ),
    "github-no-condition": (
        WORKFLOW,
        github(extra=OTHER_GITHUB),
        [("  deploy:\n", "  deploy:\n" + GUARD)],
        {"deploy"},
    ),
    "github-plain-condition": (
        WORKFLOW,
        github(PR, "github.actor != 'bot'", extra=OTHER_GITHUB),
        [(BOT, BOT_GUARDED)],
        {"deploy"},
    ),
    "gitlab-own-rules": (
        PIPELINE,
        gitlab(f"  rules:\n{MR_RULE}") + OTHER_GITLAB,
        [(DEPLOY_RULES, DEPLOY_RULES + NEVER_ON_MAIN)],
        {"deploy"},
    ),
    "gitlab-no-rules": (
        PIPELINE,
        gitlab("") + OTHER_GITLAB,
        [
            (
                "  script: ./deploy.sh\n",
                DEPLOY_RULES + NEVER_ON_MAIN + "    - when: on_success\n",
            )
        ],
        {"deploy"},
    ),
}


def refused(found: list[str]) -> set[str]:
    return {hit.split("`")[1] for hit in found}


@pytest.mark.parametrize(
    ("name", "text"),
    [(PIPELINE, text) for text in ORIGINS.values()]
    + [(name, text) for name, text, _, _ in PASS_FORMS.values()],
    ids=[*ORIGINS, *PASS_FORMS],
)
def test_every_staging_refusal_gives_the_rule_in_words(
    released: Path, name: str, text: str
) -> None:
    found = staging_hits_of(released, name, text)
    assert found
    for hit in found:
        fix = hit.split(DONE)[1]
        assert fix.startswith(WORDS)
        assert SHARED in fix
        assert "lines first" not in fix
        assert "Set the job's condition" not in fix
        assert "Give it these" not in fix


@pytest.mark.parametrize("case", PASS_FORMS)
def test_the_named_pass_form_makes_the_job_pass_and_keeps_every_other_verdict(
    released: Path, case: str
) -> None:
    name, text, edits, jobs = PASS_FORMS[case]
    before = refused(staging_hits_of(released, name, text))
    assert jobs <= before
    assert before - jobs
    for old, new in edits:
        assert text.count(old) == 1
        text = text.replace(old, new)
    assert refused(staging_hits_of(released, name, text)) == before - jobs


BUILD = "  build:\n    runs-on: ubuntu-latest\n    steps:\n      - run: ./build.sh\n"


def needing(value: str, name: str) -> str:
    if name == WORKFLOW:
        return (
            github(PR, "github.actor != 'bot'").replace(
                "    environment:", f"    needs: {value}\n    environment:"
            )
            + BUILD
        )
    return (
        gitlab(f"  needs: {value}\n  rules:\n{MR_RULE}")
        + "build:\n  script: ./build.sh\n"
    )


@pytest.mark.parametrize(
    ("name", "value", "unread"),
    [
        (WORKFLOW, "{build: true}", True),
        (PIPELINE, "build", True),
        (WORKFLOW, "build", False),
        (WORKFLOW, "[build]", False),
        (PIPELINE, "[build]", False),
        (PIPELINE, "[{job: build, optional: true}]", False),
    ],
    ids=[
        "github-mapping",
        "gitlab-string",
        "github-string",
        "github-list",
        "gitlab-list",
        "gitlab-optional-job",
    ],
)
def test_an_unread_needs_value_is_named_and_a_valid_one_is_read(
    released: Path, name: str, value: str, unread: bool
) -> None:
    [hit] = staging_hits_of(released, name, needing(value, name))
    head = hit.split(DONE)[0]
    assert head.split("`")[1] == "deploy"
    assert head.endswith(NEEDS_UNREAD) == unread
    assert UNREAD not in head
