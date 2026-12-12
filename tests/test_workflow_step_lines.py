"""Workflow rules name each step at its own line, also when another job or step holds the same text."""

import pytest
from ci_cache import mise_token_hits
from ci_secret_upload import secret_upload_hits
from workflow_blocking import workflow_hits

TOKEN = "        env:\n          GITHUB_TOKEN: ${{ github.token }}\n"
JOB = "  {name}:\n    runs-on: ubuntu-latest\n    steps:\n"


def lines_of(hits: list[str]) -> list[int]:
    return [int(hit.split(":", 2)[1].split()[0]) for hit in hits]


@pytest.mark.parametrize(
    ("body", "line"),
    [
        (
            JOB.format(name="first")
            + "      - run: mise install\n"
            + TOKEN
            + JOB.format(name="second")
            + "      - run: mise install\n",
            12,
        ),
        (JOB.format(name="only") + "      - run: mise install\n", 6),
        (
            JOB.format(name="only")
            + "      - run: mise install\n"
            + TOKEN
            + "      - run: mise install\n",
            9,
        ),
    ],
    ids=["two-jobs", "one-job", "one-job-two-steps"],
)
def test_a_mise_step_without_the_token_is_named_at_its_own_line(
    body: str, line: int
) -> None:
    """#954: the finding names the line of the step that lacks the token, not the first job's copy of it."""
    text = "on: push\njobs:\n" + body
    assert lines_of(mise_token_hits(".github/workflows/ci.yml", text)) == [line]


def test_an_upload_step_is_named_at_its_own_line() -> None:
    """#954 same cause: two jobs keep the same browser output; only the second reads a secret."""
    upload = (
        "      - uses: actions/upload-artifact@v7\n        if: failure()\n"
        "        with:\n          name: report\n          path: test-results/\n"
    )
    text = (
        "on: push\njobs:\n"
        + JOB.format(name="plain")
        + "      - run: npx playwright test\n"
        + upload
        + JOB.format(name="secret")
        + "      - run: npx playwright test\n"
        + "        env:\n          API_TOKEN: ${{ secrets.API_TOKEN }}\n"
        + upload
    )
    assert lines_of(secret_upload_hits(".github/workflows/e2e.yml", text)) == [22]


def test_a_check_step_is_named_at_its_own_line() -> None:
    """#954 same cause: two jobs hold the same generated check step; only the second may fail open."""
    step = (
        '      - run: python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n'
        "        env:\n          BASE_SHA: ${{ github.event.pull_request.base.sha || github.event.before }}\n"
    )
    text = (
        "on:\n  push:\n  pull_request:\njobs:\n"
        + JOB.format(name="checks")
        + step
        + JOB.format(name="again")
        + step
        + "        continue-on-error: true\n"
    )
    hits = [
        hit
        for hit in workflow_hits(".github/workflows/hard-eng.yml", text)
        if "continue-on-error" in hit
    ]
    assert lines_of(hits) == [14]


@pytest.mark.parametrize("above", ["unit-e2e:", ".e2e:", '"e2e:smoke":', "e2e:smoke:"])
def test_a_gitlab_upload_job_is_named_at_its_own_key(above: str) -> None:
    """#954 same cause: a GitLab job key that ends another key, or a hidden template's key, comes first in the file."""
    text = (
        f"stages:\n  - test\n{above}\n  stage: test\n  script:\n    - echo ok\n"
        "e2e:\n  stage: test\n  script:\n    - npx playwright test\n"
        "    - ./scripts/sign-in.sh $ADMIN_PASSWORD\n"
        "  artifacts:\n    when: on_failure\n    paths:\n      - test-results/\n"
    )
    assert lines_of(secret_upload_hits(".gitlab-ci.yml", text)) == [7]


def test_a_folded_mise_step_is_named_at_its_own_line() -> None:
    """#954 review: a folded run that spells the command over two lines is named at its own step, not at a later step that holds the text."""
    text = (
        "on: push\njobs:\n"
        + JOB.format(name="first")
        + "      - run: >-\n          mise\n          install\n"
        + JOB.format(name="second")
        + "      - run: mise install\n"
        + TOKEN
    )
    assert lines_of(mise_token_hits(".github/workflows/ci.yml", text)) == [6]


def test_a_gitlab_job_key_with_an_anchor_is_named_at_its_key() -> None:
    text = (
        "stages:\n  - test\n"
        "e2e: &browser_tests\n  stage: test\n  script:\n    - npx playwright test\n"
        "    - ./scripts/sign-in.sh $ADMIN_PASSWORD\n"
        "  artifacts:\n    when: on_failure\n    paths:\n      - test-results/\n"
    )
    assert lines_of(secret_upload_hits(".gitlab-ci.yml", text)) == [3]


def test_a_folded_mise_step_before_a_reusable_workflow_job_is_named_at_its_own_line() -> (
    None
):
    text = (
        "on: push\njobs:\n"
        + JOB.format(name="first")
        + "      - run: >-\n          mise\n          install\n"
        + "  mise install:\n    uses: ./.github/workflows/reuse.yml\n"
    )
    assert lines_of(mise_token_hits(".github/workflows/ci.yml", text)) == [6]


def test_a_gitlab_job_made_from_an_alias_is_named_at_its_key() -> None:
    text = (
        "stages:\n  - test\n"
        ".browser_tests: &browser_tests\n  stage: test\n  script:\n    - npx playwright test\n"
        "    - ./scripts/sign-in.sh $ADMIN_PASSWORD\n"
        "  artifacts:\n    when: on_failure\n    paths:\n      - test-results/\n"
        "e2e: *browser_tests\n"
    )
    assert lines_of(secret_upload_hits(".gitlab-ci.yml", text)) == [12]
