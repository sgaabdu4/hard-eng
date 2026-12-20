"""A new plan under features/ on a tree that holds no other plan passes the Ready plan check, and a Draft one is still refused."""

from pathlib import Path

import pytest
from conftest import commit, git, ready_plan
from plans import plan_files, validate_plans


def test_a_new_plan_on_a_tree_with_no_other_plan_passes_the_ready_plan_check_and_a_draft_is_refused(
    repository: Path, completed_plan: str
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    plan = repository / "features" / "next-change" / "PLAN.md"
    plan.parent.mkdir(parents=True)
    plan.write_text(ready_plan(completed_plan))
    (repository / "app.py").write_text("print('next change')\n")
    commit(repository, "plan and change")
    assert plan_files(repository) == [plan]
    assert validate_plans(repository, base, "Ready") == "Ready"
    plan.write_text(completed_plan.replace("Status: Complete", "Status: Draft"))
    commit(repository, "plan back to draft")
    with pytest.raises(ValueError, match="requires Ready"):
        validate_plans(repository, base, "Ready")
