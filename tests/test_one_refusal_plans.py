"""One refusal across plans: each unchanged pair carries its plan, independent plan problems join, and a failing group sits beside real drift and a real base comparison."""

from collections import Counter
from pathlib import Path
from unittest.mock import Mock

import local_ui_proof
import pytest
import ui_proof
from conftest import commit
from test_local_ui_proof import (
    DESIGN,
    clear_ci,
    looked_at_clean_capture,
    three_route_plans,
    write_clean_browser,
)
from test_one_refusal_families import spies
from test_one_refusal_sets import TAP, WIDTHS, edit_record
from test_ui_quality import UNCHANGED_UX

SPARE_BASE_CALLS = {
    "capture_current": 17,
    "current_records": 2,
    "new_findings": 0,
    "off_surface": 6,
    "old_finder": 1,
    "on_route": 6,
    "process_starts": 13,
    "regress_problem": 1,
    "screens_problem": 1,
}
VIEW = {"items": [["btn", 0, 0, 0, 10, 10, "", None]], "window": [390, 800]}


def with_ux(root: Path, folder: str, ux: str) -> None:
    plan = root / "features" / folder / "PLAN.md"
    text = plan.read_text()
    plan.write_text(text.replace(ui_proof.reference_section(text), ux))


def missing_pair(before: str, after: str) -> str:
    return UNCHANGED_UX.replace("before-", before).replace("after-", after)


def test_a_passing_check_with_a_spare_incomplete_capture_makes_no_more_calls(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root, _, _ = looked_at_clean_capture(tmp_path, design=DESIGN)
    write_clean_browser(
        root, name="spare", route="/account", findings=TAP, widths=WIDTHS[1:]
    )
    set_problems = Mock(wraps=ui_proof.set_problems)
    problem_text = Mock(wraps=ui_proof.problem_text)
    for owner in (ui_proof, local_ui_proof):
        monkeypatch.setattr(owner, "set_problems", set_problems)
        monkeypatch.setattr(owner, "problem_text", problem_text)
    counts = spies(monkeypatch)
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None
    assert counts == Counter(SPARE_BASE_CALLS)
    set_problems.assert_not_called()
    problem_text.assert_not_called()

    edit_record(root, "after", 390, findings=TAP)
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "spare has no measured record at 390 px" in problem
    set_problems.assert_called()
    problem_text.assert_called()


def test_two_unchanged_plans_with_missing_pairs_are_both_named_by_their_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = three_route_plans(tmp_path)
    with_ux(root, "ui-a", missing_pair("gone-", "none-"))
    with_ux(root, "ui-b", missing_pair("lost-", "nope-"))
    commit(root, "two unchanged plans")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None
    assert "features/ui-a/PLAN.md" in problem and "features/ui-b/PLAN.md" in problem
    assert "Route group /c/[id]" in problem


def test_independent_plan_problems_join_in_one_refusal(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = three_route_plans(tmp_path)
    plan = root / "features/ui-a/PLAN.md"
    plan.write_text(plan.read_text().replace("Existing — /", "Existing — `/"))
    with_ux(root, "ui-b", missing_pair("lost-", "nope-"))
    other = root / "features/ui-d/PLAN.md"
    other.parent.mkdir()
    other.write_text((root / "features/ui-c/PLAN.md").read_text())
    with_ux(root, "ui-d", missing_pair("gone-", "none-"))
    commit(root, "a syntax problem, two unchanged plans and a web plan")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and problem.startswith("3 problems with the plans:")
    assert "features/ui-a/PLAN.md: the plan's Surface line has an unclosed" in problem
    assert "features/ui-b/PLAN.md" in problem
    assert "features/ui-d/PLAN.md" in problem
    assert "Route group /c/[id]" in problem


def test_a_failing_group_beside_real_drift_and_a_real_base_comparison(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = three_route_plans(tmp_path)
    write_clean_browser(root, name="account", route="/account")
    write_clean_browser(root, name="settings", route="/settings", findings=TAP)
    for name, padding in (("account", 16), ("settings", 24)):
        part = {
            "key": ["card"],
            "padding": [padding],
            "selector": ".card",
            "at": "main",
        }
        for width in WIDTHS:
            edit_record(root, name, width, measured={"parts": [part], "view": VIEW})
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and problem.startswith("4 items need work")
    assert "\n1. Route group /settings" in problem
    assert "account-390.png and settings-390.png draw the same part" in problem
    assert "the changed screen /account has no capture of /account at 390 px" in problem


def test_a_capture_that_two_overlapping_groups_share_satisfies_both(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = three_route_plans(tmp_path)
    (root / "features/ui-c/PLAN.md").unlink()
    plan = root / "features/ui-b/PLAN.md"
    plan.write_text(
        plan.read_text().replace("— /settings,", "— /account and /settings,")
    )
    commit(root, "overlapping routes")
    write_clean_browser(root, name="account", route="/account")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "Route group" not in problem
