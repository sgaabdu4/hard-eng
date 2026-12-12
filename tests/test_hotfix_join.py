"""#1221: ship ready on the hotfix route judges the hotfix's plans with the base branch's own plan rules on a trial join, and names the files that the join must port."""

from pathlib import Path

import pytest
import shipping
from conftest import SOURCE, commit, git, plan_document
from test_ship_routes import _route_pull, _ship, develop_policy
from test_shipping import Fixture

PLAN = "features/repair/PLAN.md"
FIXED = "src/fix.py"
TEST = "tests/test_fix.py"
ROW = "- [x] Observe the configured command exit → N/A — fixture plan has no product test."


def write(root: Path, name: str, text: str) -> None:
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text(text)


def hotfix_route(tmp_path: Path, develop_fix: str | None = None) -> Fixture:
    """main holds the policy and the app; develop adds Hard Eng's real hooks, so only develop has plan rules; the hotfix branch leaves main."""
    fixture = develop_policy(tmp_path, "hotfix/repair", big=False)
    root = fixture.root
    write(root, FIXED, "x = 0\n")
    commit(root, "app")
    git(root, "branch", "-f", "main")
    git(root, "switch", "-qc", "develop")
    (root / ".hooks").symlink_to(SOURCE / ".hooks")
    if develop_fix is not None:
        write(root, FIXED, develop_fix)
    commit(root, "develop's plan rules")
    git(root, "switch", "-q", "hotfix/repair")
    git(root, "update-ref", "refs/remotes/origin/develop", "develop")
    git(root, "update-ref", "refs/remotes/origin/main", "main")
    return fixture


def hotfix(root: Path, regression: bool) -> None:
    text = plan_document().replace(
        "Same cause: N/A — fixture command, not a fix.",
        "Same cause: x stayed 0; no other place sets it.",
    )
    row = f"- [x] Regression: x stays 0; `{FIXED}` → `{TEST}::test_x`"
    write(root, PLAN, text.replace(ROW, f"{ROW}\n{row}" if regression else ROW))
    commit(root, "plan")
    write(root, TEST, "def test_x():\n    assert True\n")
    commit(root, "failing test")
    write(root, FIXED, "x = 1\n")
    commit(root, "fix")


def test_a_hotfix_that_fails_the_base_branch_plan_rules_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = hotfix_route(tmp_path)
    hotfix(fixture.root, regression=False)
    pull = _route_pull(fixture, "hotfix/repair", "main", 3)
    with pytest.raises(
        shipping.ShippingError,
        match=f"develop's plan rules on a trial join: {PLAN}: .*Regression",
    ):
        _ship(monkeypatch, fixture, pull, plan=fixture.plan)


def test_a_hotfix_that_meets_the_base_branch_plan_rules_passes_and_names_a_conflict(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    fixture = hotfix_route(tmp_path, develop_fix="x = 2\n")
    hotfix(fixture.root, regression=True)
    pull = _route_pull(fixture, "hotfix/repair", "main", 3)
    assert _ship(monkeypatch, fixture, pull, plan=fixture.plan).method == "merge"
    assert f"conflicts with develop in {FIXED}" in capsys.readouterr().out
