"""A branch that renames a test, its file or both may repoint an old fix plan to it, on the full and on the push path."""

from pathlib import Path

import pytest
import test_plan_order as order
from conftest import commit, git
from plan_order import order_problem
from test_plan_order import PLAN, TEST, fix_plan, write

regression_rule = order.regression_rule
OLD_TEST = "def test_works():\n    assert True\n"
MOVED = "tests/test_shop.py"


@pytest.mark.parametrize("control", [False, True], ids=["repointed", "new-fix-plan"])
@pytest.mark.parametrize(
    ("path", "name"),
    [(TEST, "test_opens"), (MOVED, "test_works"), (MOVED, "test_opens")],
    ids=["name", "file", "both"],
)
def test_an_old_fix_plan_that_only_follows_a_renamed_test_is_not_judged(
    repository: Path, regression_rule: str, path: str, name: str, control: bool
) -> None:
    del regression_rule
    write(repository, TEST, OLD_TEST)
    base = commit(repository, "the test that the old plan names")
    if path != TEST:
        git(repository, "mv", TEST, path)
    write(repository, path, OLD_TEST.replace("test_works", name))
    old = (repository / PLAN).read_text()
    assert f"{TEST}::test_works" in old
    write(repository, PLAN, old.replace(f"{TEST}::test_works", f"{path}::{name}"))
    new_plan = "features/new-effort/PLAN.md"
    if control:
        write(repository, new_plan, fix_plan(""))
    commit(repository, "rename the test")
    if control:
        with pytest.raises(ValueError, match=f"{new_plan}: .*Same cause line names"):
            order_problem(repository, base)
    else:
        order_problem(repository, base)
