"""One refusal for the check families: drift, library and regress texts join the refusal that names the groups without a clean capture, and the smaller places name every problem."""

import importlib
import subprocess
from collections import Counter
from collections.abc import Callable, Mapping, Sequence
from pathlib import Path

import capture_fresh
import local_ui_proof
import pytest
import ui_drift
import ui_needs
import ui_proof
import ui_regress
from conftest import commit, git
from test_capture_freshness import ui_repo
from test_local_ui_proof import (
    clear_ci,
    surface_ux,
    three_route_plans,
    web_change_repo,
    write_clean_browser,
)
from test_one_refusal_sets import TAP, edit_record
from test_ui_drift import library_repo
from test_ui_quality import REAL_UX, UNCHANGED_UX, write_pair

BASE_CALLS = {
    "capture_current": 24,
    "current_records": 3,
    "new_findings": 0,
    "old_finder": 1,
    "off_surface": 8,
    "on_route": 8,
    "process_starts": 11,
    "regress_problem": 1,
    "screens_problem": 1,
}


def spy_regress(
    monkeypatch: pytest.MonkeyPatch, answer: str | None
) -> list[Sequence[tuple[Sequence[str], Sequence[str]]]]:
    seen: list[Sequence[tuple[Sequence[str], Sequence[str]]]] = []

    def regress(
        root: Path,
        evidence: Path,
        groups: Sequence[tuple[Sequence[str], Sequence[str]]],
        *rest: object,
    ) -> str | None:
        seen.append(groups)
        return answer

    monkeypatch.setattr(ui_regress, "regress_problem", regress)
    return seen


def test_a_failing_group_still_names_the_library_and_regress_problems(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = library_repo(tmp_path, monkeypatch, surface_ux("/account and /settings"))
    commit(root, "library change")
    seen = spy_regress(monkeypatch, "REGRESS-MARK the head makes a screen worse")
    write_clean_browser(root, name="account", route="/account")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None
    assert problem.startswith("3 items need work")
    assert "\n1. Route group /settings" in problem
    assert "REGRESS-MARK the head makes a screen worse" in problem
    assert "no capture shows the route /settings" not in problem
    assert "\n3. A `look` record at" in problem
    assert [[stems for stems, _ in groups] for groups in seen] == [[["account"]]]


def test_a_failing_group_still_names_the_library_route_rule(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = library_repo(tmp_path, monkeypatch, REAL_UX)
    commit(root, "library change")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None
    assert problem.startswith("3 items need work")
    assert "\n1. Route group /account" in problem
    assert "src/ui/Button.tsx is in the shared UI library" in problem
    assert "2 or more routes" in problem


def test_regress_reads_only_the_clean_groups(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = three_route_plans(tmp_path)
    seen = spy_regress(monkeypatch, None)
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is not None
    assert seen == []
    write_clean_browser(root, name="account", route="/account")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "\n1. Route group /settings" in problem
    assert [[stems for stems, _ in groups] for groups in seen] == [[["account"]]]


def test_screens_problem_joins_drift_and_library(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def no_records(*args: object, **kwargs: object) -> list[dict[str, object]]:
        return []

    def drift_lines(records: object) -> list[str]:
        return ["drift one", "two"]

    monkeypatch.setattr(ui_drift, "current_records", no_records)
    monkeypatch.setattr(ui_drift, "drift_problem", drift_lines)
    problem = ui_drift.screens_problem(
        tmp_path, "h" * 40, tmp_path, "src/ui/Button.tsx", ["/a", "/b"]
    )
    assert problem is not None
    assert problem.splitlines()[:2] == ["drift one", "two"]
    assert "no capture shows the route /a" in problem
    assert "no capture shows the route /b" in problem


def test_the_library_rule_names_every_route_without_a_capture() -> None:
    problem = ui_drift.library_problem(
        "src/ui/Button.tsx", ["/a", "/b", "/c"], [{"route": "/a"}]
    )
    assert problem is not None and problem.startswith("2 problems")
    assert "no capture shows the route /b;" in problem
    assert "no capture shows the route /c;" in problem


def test_the_unchanged_pair_names_every_failing_width(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    head = git(root, "rev-parse", "HEAD")
    write_pair(root, head, head, after_bytes=b"another-screen")
    # The red proof runs this file on the tree before the pair moved out of ui_proof.
    owner = "ui_proof" if hasattr(ui_proof, "unchanged_problem") else "ui_unchanged"
    problem = importlib.import_module(owner).unchanged_problem(
        root, UNCHANGED_UX, head, head
    )
    assert problem is not None and problem.startswith("3 problems")
    for width in (390, 768, 1280):
        assert f"the unchanged pair differs at {width} px" in problem


def test_the_unchanged_plans_name_every_failing_pair(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    head = git(root, "rev-parse", "HEAD")
    write_pair(root, head, head, after_bytes=b"another-screen")
    gone = UNCHANGED_UX.replace("before-", "gone-").replace("after-", "none-")
    pairs = local_ui_proof._unchanged_plans_problem(
        root, root, [("a", UNCHANGED_UX, []), ("b", gone, [])], head, "main", False, 0
    )
    problem = ui_needs._plans_text(pairs, None)
    assert problem.startswith("2 problems with the plans:")
    assert "the unchanged pair differs at 390 px" in problem
    assert "the unchanged pair has no measured record at 390 px" in problem


def test_the_unchanged_plans_name_the_surface_problem_of_each() -> None:
    text = (
        f"## ux_reference\n\n{UNCHANGED_UX}\nSurface: Existing — `/a, rendered by x\n"
    )
    unchanged, problems = ui_needs._unchanged_plans(
        {"a/PLAN.md": text, "b/PLAN.md": text}
    )
    assert unchanged == []
    assert [problem.split(":")[0] for problem in problems] == ["a/PLAN.md", "b/PLAN.md"]


def test_two_unchanged_pairs_with_the_same_sentences_are_both_named(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    head = git(root, "rev-parse", "HEAD")
    first = UNCHANGED_UX.replace("before-", "gone-").replace("after-", "none-")
    second = UNCHANGED_UX.replace("before-", "lost-").replace("after-", "nope-")
    pairs = local_ui_proof._unchanged_plans_problem(
        root,
        root,
        [("a/PLAN.md", first, []), ("b/PLAN.md", second, [])],
        head,
        "main",
        False,
        0,
    )
    problem = ui_needs._plans_text(pairs, None)
    assert "none-390.png: a/PLAN.md: " in problem
    assert "nope-390.png: b/PLAN.md: " in problem


def test_a_stale_record_with_findings_names_both_through_the_real_finder(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path)
    write_clean_browser(root, name="after", route="/account", findings=TAP)
    edit_record(root, "after", 768, commit="0" * 40)
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None
    assert "after-768.png was not taken at the head" in problem
    assert "after-768.png has findings (tap-size)" in problem


def test_the_plan_problems_of_every_plan_are_named_together(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = three_route_plans(tmp_path)
    for folder in ("ui-a", "ui-b"):
        plan = root / "features" / folder / "PLAN.md"
        plan.write_text(plan.read_text().replace("Existing — /", "Existing — `/"))
    commit(root, "unclosed backticks")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and problem.startswith("2 problems")
    for folder in ("ui-a", "ui-b"):
        assert (
            f"features/{folder}/PLAN.md: the plan's Surface line has an unclosed"
            in problem
        )


def spies(monkeypatch: pytest.MonkeyPatch) -> Counter[str]:
    counts: Counter[str] = Counter()
    for owner, name in (
        (ui_proof, "on_route"),
        (ui_proof, "off_surface"),
        (capture_fresh, "capture_current"),
        (ui_drift, "current_records"),
        (ui_drift, "screens_problem"),
        (ui_regress, "regress_problem"),
        (subprocess.Popen, "__init__"),
    ):
        real = getattr(owner, name)

        def wrapper(
            *args: object,
            real: Callable[..., object] = real,
            label: str = "process_starts" if owner is subprocess.Popen else name,
            **kwargs: object,
        ) -> object:
            counts[label] += 1
            return real(*args, **kwargs)

        monkeypatch.setattr(owner, name, wrapper)
    real_finder = ui_regress.old_finder

    def finder(
        root: Path, evidence: Path, point: Callable[[], str], head: str
    ) -> Callable[[Mapping[str, object]], str | None]:
        counts["old_finder"] += 1
        asked = real_finder(root, evidence, point, head)

        def counted_ask(record: Mapping[str, object]) -> str | None:
            counts["new_findings"] += 1
            return asked(record)

        return counted_ask

    monkeypatch.setattr(ui_regress, "old_finder", finder)
    return counts


def test_the_passing_path_makes_no_more_calls_than_before(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = three_route_plans(tmp_path)
    (root / "features/ui-c/PLAN.md").unlink()
    commit(root, "two routes")
    write_clean_browser(root, name="account", route="/account")
    write_clean_browser(root, name="settings", route="/settings")
    context = local_ui_proof.local_visible_context(root, "origin/main")
    assert context is not None
    counts = spies(monkeypatch)
    found = ui_needs.ui_evidence(root, "origin/main", context)
    assert isinstance(found, ui_needs.UiEvidence)
    assert not any(group.problem for group in found.groups) and found.drift is None
    for label, limit in BASE_CALLS.items():
        assert counts[label] <= limit, label
