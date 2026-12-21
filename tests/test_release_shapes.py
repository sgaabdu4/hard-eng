"""The staging rule reads each GitLab job, a pages job too, judges a value of another type as unread, and prints exact GitLab lines only for rules written at the job (#1617)."""

from pathlib import Path

import pytest
from release_fixture import (
    MR_RULE,
    PIPELINE,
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
