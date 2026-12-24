"""The readers of a plan agree on what a plan says, and name what they refuse."""

from pathlib import Path

import pytest
from conftest import commit, git, plan_document, ready_plan
from test_plan_parent import write

PLAN = "features/effort/PLAN.md"


@pytest.mark.parametrize("stage", ["Ready", "Complete"])
def test_a_plan_with_a_bad_byte_gives_one_finding_that_names_it(
    repository: Path, stage: str
) -> None:
    import change_size

    base = git(repository, "rev-parse", "HEAD")
    text = ready_plan(plan_document()) if stage == "Ready" else plan_document()
    write(repository, PLAN, text)
    path = repository / PLAN
    path.write_bytes(path.read_bytes().replace(b"release.", b"release \xff."))
    commit(repository, "a plan with a bad byte")
    _, late = change_size.deferred_stage(repository, base, stage, False, True)
    at = path.read_bytes().index(0xFF)
    assert late == [f"{PLAN}: is not valid UTF-8 (byte {at}); save the plan as UTF-8"]
    assert change_size.plan_tests(repository, base, late=True) == set()
