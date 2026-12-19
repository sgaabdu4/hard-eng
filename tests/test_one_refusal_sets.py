"""One refusal for the capture sets: a route group judges only the sets on its own routes, and a set names every width and test that fails."""

import json
from pathlib import Path

import pytest
import ui_proof
from local_ui_proof import _local_browser_proof, local_ui_proof_problem
from test_local_ui_proof import (
    clear_ci,
    three_route_plans,
    web_change_repo,
    write_clean_browser,
)
from test_ui_capture_match import HEAD, IMAGE, OLD, WIDTHS, write_set
from test_ui_regress import WHOLE, captures, every

TAP: list[dict[str, object]] = [{"rule": "tap-size", "at": "btn"}]


def edit_record(root: Path, name: str, record_width: int, **changes: object) -> None:
    path = root / f".hard-eng/browser/{name}-{record_width}.json"
    path.write_text(json.dumps({**json.loads(path.read_text()), **changes}))


def group_text(problem: str, number: int) -> str:
    start = problem.index(f"\n{number}. Route group")
    end = problem.find(f"\n{number + 1}. ", start + 1)
    return problem[start : end if end != -1 else len(problem)]


def judged(root: Path, routes: list[str]) -> tuple[dict[str, set[str]], str | None]:
    return _local_browser_proof(
        root, root, HEAD, routes, False, 0, "s", lambda record: "fix the screen"
    )


def test_a_route_group_names_only_the_problems_of_its_own_capture_sets(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = three_route_plans(tmp_path)
    write_clean_browser(root, name="account", route="/account")
    edit_record(root, "account", 768, commit="0" * 40)
    write_clean_browser(root, name="settings", route="/settings", findings=TAP)
    edit_record(root, "settings", 768, findings=[])
    problem = local_ui_proof_problem(root, "origin/main")
    assert problem is not None
    first, second = group_text(problem, 1), group_text(problem, 2)
    assert "account-768.png was not taken at the head" in first
    assert "settings-390.png has findings (tap-size)" in second
    assert "settings-1280.png has findings (tap-size)" in second
    assert "is of the page" not in first and "is of the page" not in second
    assert "account-" not in second


def test_a_group_with_no_set_on_its_routes_names_every_set_that_exists(
    tmp_path: Path,
) -> None:
    write_set(tmp_path, "one", HEAD, route="/one")
    write_set(tmp_path, "two", HEAD, route="/two")
    clean, problem = judged(tmp_path, ["/a"])
    assert clean == {} and problem is not None
    assert "one-390.png is of the page /one" in problem
    assert "two-390.png is of the page /two" in problem


def test_a_group_with_no_set_on_its_routes_names_each_other_set_once(
    tmp_path: Path,
) -> None:
    write_set(tmp_path, "one", HEAD, TAP, "/one")
    write_set(tmp_path, "two", HEAD, route="/two")
    clean, problem = judged(tmp_path, ["/a"])
    assert clean == {} and problem is not None
    assert problem.startswith("2 problems")
    assert "one-390.png is of the page /one" in problem
    assert "has findings" not in problem and "768" not in problem


def test_a_group_refuses_a_set_with_no_records_at_the_required_widths(
    tmp_path: Path,
) -> None:
    write_set(tmp_path, "s", HEAD, route="/a")
    folder = tmp_path / ".hard-eng/browser"
    for width in WIDTHS[1:]:
        (folder / f"s-{width}.json").unlink()
    edit_record(tmp_path, "s", 390, image="s-500.png", width=500)
    clean, problem = judged(tmp_path, ["/a"])
    assert clean == {} and problem is not None
    assert "the After capture s has no measured record at 390 px" in problem


def test_a_group_with_no_routes_judges_every_set(tmp_path: Path) -> None:
    write_set(tmp_path, "a-stale", OLD, route="/a")
    edit_record(tmp_path, "a-stale", 390, commit=HEAD)
    write_set(tmp_path, "b-clean", HEAD, route="/b")
    clean, problem = judged(tmp_path, [])
    assert problem is None and list(clean) == ["b-clean"]


def test_a_set_with_no_route_is_not_on_the_routes_of_a_group(tmp_path: Path) -> None:
    write_set(tmp_path, "plain", HEAD)
    write_set(tmp_path, "settings", HEAD, TAP, "/settings")
    clean, problem = judged(tmp_path, ["/settings"])
    assert clean == {} and problem is not None
    assert "settings-390.png has findings (tap-size)" in problem
    assert "plain-" not in problem


def test_a_group_is_clean_when_one_of_its_own_sets_is_clean(tmp_path: Path) -> None:
    write_set(tmp_path, "a-bad", HEAD, TAP, "/a")
    write_set(tmp_path, "b-good", HEAD, route="/a")
    clean, problem = judged(tmp_path, ["/a"])
    assert problem is None and list(clean) == ["b-good"]


def test_a_capture_set_names_every_failing_width_and_test(tmp_path: Path) -> None:
    write_set(tmp_path, "s", HEAD, TAP, "/a")
    (tmp_path / ".hard-eng/browser/s-768.json").unlink()
    edit_record(tmp_path, "s", 1280, route="/other", commit=OLD)
    clean, problem = judged(tmp_path, ["/a"])
    assert clean == {} and problem is not None
    assert problem.startswith("5 problems")
    assert "390 px: " in problem and "768 px: " in problem and "1280 px: " in problem
    assert "the measured capture s-1280.png has findings (tap-size)" in problem
    assert "the measured capture s-390.png has findings (tap-size)" in problem
    assert "the After capture s has no measured record at 768 px" in problem
    assert "the After capture s-1280.png is of the page /other" in problem
    assert "the After capture s-1280.png was not taken at the head" in problem


def test_a_set_not_taken_at_the_head_also_names_its_findings(tmp_path: Path) -> None:
    write_set(tmp_path, "s", OLD, TAP, "/a")
    edit_record(tmp_path, "s", 390, commit=HEAD)
    _, problem = judged(tmp_path, ["/a"])
    assert problem is not None
    for width in (768, 1280):
        assert f"s-{width}.png was not taken at the head" in problem
        assert f"s-{width}.png has findings (tap-size)" in problem
    assert "s-390.png has findings (tap-size)" in problem


def test_one_problem_prints_its_old_sentence(tmp_path: Path) -> None:
    write_set(tmp_path, "s", HEAD, route="/a")
    (tmp_path / ".hard-eng/browser/s-768.json").unlink()
    _, problem = judged(tmp_path, ["/a"])
    assert (
        problem
        == "the After capture s has no measured record at 768 px; capture it at every width"
    )


def test_the_shipped_images_name_the_problem_of_every_set(tmp_path: Path) -> None:
    write_set(tmp_path, "a-first", HEAD, TAP, "/a")
    write_set(tmp_path, "b-later", HEAD, [{"rule": "contrast"}], "/a")
    problem = ui_proof.measured_problem(tmp_path, HEAD, [IMAGE])
    assert problem is not None
    assert problem.startswith("6 problems")
    assert "a-first-390.png has findings (tap-size)" in problem
    assert "b-later-390.png has findings (contrast)" in problem


def test_a_step_that_several_lines_share_is_printed_once(tmp_path: Path) -> None:
    write_set(tmp_path, "s", HEAD, TAP, "/a")
    _, problem = judged(tmp_path, ["/a"])
    assert problem is not None and problem.startswith("3 problems")
    assert problem.count("fix the screen") == 1
    for width in WIDTHS:
        assert f"s-{width}.png has findings (tap-size)" in problem


def test_one_finding_prints_its_old_sentence_with_its_step(tmp_path: Path) -> None:
    write_set(tmp_path, "s", HEAD, TAP, "/a")
    for width in (390, 768):
        edit_record(tmp_path, "s", width, findings=[])
    _, problem = judged(tmp_path, ["/a"])
    assert (
        problem
        == "the measured capture s-1280.png has findings (tap-size); fix the screen"
    )


def test_the_fallback_line_of_a_set_of_another_page_is_its_off_surface_sentence(
    tmp_path: Path,
) -> None:
    write_set(tmp_path, "b", HEAD, route="/b")
    (tmp_path / ".hard-eng/browser/b-390.json").unlink()
    clean, problem = judged(tmp_path, ["/a"])
    assert clean == {} and problem is not None
    assert "b-768.png is of the page /b, but the plan's Surface names /a" in problem
    assert "no measured record at 390 px" not in problem


def test_an_unmatched_image_does_not_hide_the_problems_of_the_matched_sets(
    tmp_path: Path,
) -> None:
    write_set(tmp_path, "a", HEAD, TAP, "/a")
    problem = ui_proof.measured_problem(tmp_path, HEAD, [IMAGE, b"stray"])
    assert problem is not None and problem.startswith("4 problems")
    assert "matches no measured capture in .hard-eng/browser" in problem
    assert "a-390.png has findings (tap-size)" in problem


def test_distinct_steps_stay_distinct(tmp_path: Path) -> None:
    write_set(tmp_path, "s", HEAD, TAP, "/a")
    _, problem = _local_browser_proof(
        tmp_path,
        tmp_path,
        HEAD,
        ["/a"],
        False,
        0,
        "s",
        lambda record: f"step {record['width']}",
    )
    assert problem is not None
    for width in WIDTHS:
        assert problem.count(f"step {width}") == 1
    assert "step for the lines above" not in problem


def test_each_shared_step_names_only_its_own_findings(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path)
    findings: list[dict[str, object]] = [
        {"rule": "nested-card", "at": "Details", "element_path": "main > section"}
    ]
    captures(root, "opened", every(WHOLE), findings=findings, steps=["click"])
    captures(root, "typed", every(WHOLE), findings=findings, steps=["fill"])
    problem = local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "6 problems" in problem
    for name, step in (
        ("opened", "browser capture --states"),
        ("typed", "can replay clicks and waits"),
    ):
        assert problem.count(step) == 1
        line = next(line for line in problem.splitlines() if step in line)
        assert line.startswith(
            f"- step for findings at `{name}` 390 px, `{name}` 768 px, `{name}` 1280 px: "
        )


def test_findings_at_three_widths_with_no_base_capture_print_the_base_command_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path)
    write_clean_browser(root, name="after", route="/account", findings=TAP)
    problem = local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "3 problems" in problem
    assert problem.count("git switch --detach") == 1
    assert problem.count("--name after-base") == 1


def test_a_mixed_route_set_is_named_by_the_page_of_its_first_record(
    tmp_path: Path,
) -> None:
    write_set(tmp_path, "s", HEAD, TAP, "/a")
    edit_record(tmp_path, "s", 390, route="/b")
    clean, problem = judged(tmp_path, ["/a"])
    assert clean == {} and problem is not None
    assert "s-390.png is of the page /b" in problem
    assert "has findings" not in problem


def test_a_set_that_is_stale_beside_a_clean_set_of_the_same_route_passes(
    tmp_path: Path,
) -> None:
    write_set(tmp_path, "a-stale", OLD, TAP, "/a")
    edit_record(tmp_path, "a-stale", 390, commit=HEAD)
    write_set(tmp_path, "b-good", HEAD, route="/a")
    clean, problem = judged(tmp_path, ["/a"])
    assert problem is None and list(clean) == ["b-good"]


def test_one_width_with_two_problems_prints_a_count_and_two_lines(
    tmp_path: Path,
) -> None:
    write_set(tmp_path, "s", HEAD, route="/a")
    edit_record(tmp_path, "s", 768, route="/other", commit=OLD)
    _, problem = judged(tmp_path, ["/a"])
    assert problem is not None and problem.startswith("2 problems")
    lines = [line for line in problem.splitlines() if "768 px: " in line]
    assert len(lines) == 2
    assert "is of the page /other" in lines[0] and "not taken at the head" in lines[1]
