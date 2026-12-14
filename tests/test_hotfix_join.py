"""#1221: ship ready on the hotfix route judges the hotfix with the base branch's own plan rules, and names the files that the join must port."""

from pathlib import Path

import pytest
import shipping
from conftest import commit, git, plan_document, ready_plan
from test_ship_routes import _route_pull, _ship, develop_policy, develop_with_hooks
from test_shipping import Fixture

PLAN = "features/repair/PLAN.md"
FIXED = "src/fix.py"
TEST = "tests/test_fix.py"
FIRST = "def test_a():\n    assert True\n"
ROW = "- [x] Observe the configured command exit → N/A — fixture plan has no product test."


def write(root: Path, name: str, text: str) -> None:
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text(text)


def hotfix_route(
    tmp_path: Path, files: dict[str, str] | None = None, hooks: bool = True
) -> Fixture:
    """main holds the policy and the app; develop adds Hard Eng's real hooks, so only develop has plan rules; the hotfix branch leaves main."""
    fixture = develop_policy(tmp_path, "hotfix/repair", big=False)
    root = fixture.root
    write(root, FIXED, "x = 0\n")
    write(root, TEST, FIRST)
    commit(root, "app")
    git(root, "branch", "-f", "main")
    git(root, "update-ref", "refs/remotes/origin/main", "main")
    develop_with_hooks(fixture, "main", files, hooks)
    return fixture


def fix_plan(regression: bool) -> str:
    text = (
        plan_document().replace(
            "Same cause: N/A — fixture command, not a fix.",
            "Same cause: x stayed 0; no other place sets it.",
        )
        + "Delivery target: Merge\n"
    )
    row = f"- [x] Regression: x stays 0; `{FIXED}` → `{TEST}::test_x`"
    return text.replace(ROW, f"{ROW}\n{row}" if regression else ROW)


def hotfix(root: Path, regression: bool, fixed: str = "x = 1\n") -> None:
    write(root, PLAN, fix_plan(regression))
    commit(root, "plan")
    write(root, TEST, f"{FIRST}\n\ndef test_x():\n    assert True\n")
    commit(root, "failing test")
    write(root, FIXED, fixed)
    commit(root, "fix")


def land_on_main(fixture: Fixture, name: str, text: str) -> None:
    """An earlier hotfix lands on main and waits for its join into develop."""
    write(fixture.root, name, text)
    git(fixture.root, "branch", "-f", "main", commit(fixture.root, "earlier hotfix"))
    git(fixture.root, "update-ref", "refs/remotes/origin/main", "main")


def test_a_hotfix_that_fails_the_base_branch_plan_rules_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = hotfix_route(tmp_path)
    hotfix(fixture.root, regression=False)
    pull = _route_pull(fixture, "hotfix/repair", "main", 3)
    with pytest.raises(
        shipping.ShippingError, match=f"develop's plan rules: {PLAN}: .*Regression"
    ):
        _ship(monkeypatch, fixture, pull, plan=fixture.plan)


@pytest.mark.parametrize(
    "files",
    [{FIXED: "x = 2\n"}, {TEST: f"{FIRST}\n\ndef test_dev():\n    assert True\n"}],
    ids=["code", "test"],
)
def test_a_hotfix_that_meets_the_base_branch_plan_rules_passes_and_names_a_conflict(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    files: dict[str, str],
) -> None:
    fixture = hotfix_route(tmp_path, files)
    hotfix(fixture.root, regression=True)
    pull = _route_pull(fixture, "hotfix/repair", "main", 3)
    assert _ship(monkeypatch, fixture, pull, plan=fixture.plan).method == "merge"
    assert f"conflicts with develop in {next(iter(files))}" in capsys.readouterr().out


def test_an_earlier_hotfix_that_waits_for_its_join_does_not_refuse_this_one(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = hotfix_route(tmp_path)
    land_on_main(fixture, "features/earlier/PLAN.md", ready_plan(fix_plan(True)))
    hotfix(fixture.root, regression=True)
    pull = _route_pull(fixture, "hotfix/repair", "main", 3)
    assert _ship(monkeypatch, fixture, pull, plan=fixture.plan).method == "merge"


def test_a_hotfix_that_agrees_with_develop_on_an_earlier_conflict_names_none(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    fixture = hotfix_route(tmp_path, {FIXED: "x = 2\n"})
    land_on_main(fixture, FIXED, "x = 3\n")
    hotfix(fixture.root, regression=True, fixed="x = 2\n")
    pull = _route_pull(fixture, "hotfix/repair", "main", 3)
    assert _ship(monkeypatch, fixture, pull, plan=fixture.plan).method == "merge"
    assert "conflicts with" not in capsys.readouterr().out


def test_a_hotfix_module_named_like_the_standard_library_cannot_pass_the_judge(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = hotfix_route(tmp_path)
    write(fixture.root, "json.py", "raise SystemExit(0)\n")
    commit(fixture.root, "a module named like the standard library")
    hotfix(fixture.root, regression=False)
    pull = _route_pull(fixture, "hotfix/repair", "main", 4)
    with pytest.raises(
        shipping.ShippingError, match="develop's plan rules: .*Regression"
    ):
        _ship(monkeypatch, fixture, pull, plan=fixture.plan)


def test_develop_s_own_plan_check_decides_not_the_running_copy(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    rule = "def judged_stage(root, base, stage, quick):\n    raise ValueError('develop only')\n"
    stand_in = {
        ".hooks/branch_cache.py": "passed = remember = None\n",
        ".hooks/plans.py": "",
        ".hooks/change_size.py": rule,
    }
    fixture = hotfix_route(tmp_path, stand_in, hooks=False)
    hotfix(fixture.root, regression=True)
    pull = _route_pull(fixture, "hotfix/repair", "main", 3)
    with pytest.raises(shipping.ShippingError, match="plan rules: develop only"):
        _ship(monkeypatch, fixture, pull, plan=fixture.plan)


def test_a_base_branch_with_no_plan_check_refuses_the_hotfix(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = hotfix_route(tmp_path, hooks=False)
    hotfix(fixture.root, regression=True)
    pull = _route_pull(fixture, "hotfix/repair", "main", 3)
    with pytest.raises(shipping.ShippingError, match="develop holds no Hard Eng"):
        _ship(monkeypatch, fixture, pull, plan=fixture.plan)
