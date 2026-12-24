"""One refusal in the last places of the local capture check: every screen of the base comparison, every look record that counts, every capture error, every problem of an unchanged pair, every plan and every Flutter screen."""

import json
import os
import subprocess
from pathlib import Path

import browser
import flutter_screens
import local_ui_proof
import look
import pytest
import ui_proof
import ui_unchanged
from conftest import commit, git
from test_capture_freshness import ui_repo
from test_local_ui_proof import (
    clear_ci,
    three_route_plans,
    web_change_repo,
    write_clean_browser,
)
from test_look_prepare import fake_browser, fake_capture, fake_reviewer
from test_native_unchanged import AFTER, BEFORE, PAIR, native_repo, rendered, write
from test_one_refusal_sets import TAP, edit_record
from test_ui_drift import drifted_records
from test_ui_quality import (
    GUIDELINE_TEST,
    NO_UX,
    UNCHANGED_UX,
    WIDTHS,
    write_look,
    write_pair,
)
from test_ui_regress import CUT, WHOLE, captures, every

NO_BASE = "has no capture of {route} at 390 px taken at"
NOT_COVERED = "clean look records do not cover every changed route's capture"
PREPARE = ["prepare", "--url", "http://127.0.0.1:9/", "--host", "claude"]
PREPARE += ["--route", "/c/[id]=/c/abc"]


def local(root: Path) -> str:
    return local_ui_proof.local_ui_proof_problem(root, "origin/main") or ""


def test_the_base_comparison_names_every_screen(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = three_route_plans(tmp_path)
    base = git(root, "rev-parse", "origin/main")
    captures(root, "account", every(WHOLE), route="/account")
    captures(root, "settings", every(WHOLE), route="/settings")
    captures(root, "card", every(CUT), route="/c/abc")
    captures(root, "card-base", every(WHOLE), route="/c/abc", commit=base)
    problem = local(root)
    assert problem.startswith("2 problems with the base comparison:\n")
    assert NO_BASE.format(route="/account") in problem
    assert NO_BASE.format(route="/settings") in problem
    assert f"the head makes a changed screen worse than the base {base[:12]}:" in (
        problem.splitlines()
    )
    assert "Save at 1280 px" in problem


def test_a_missing_base_capture_does_not_hide_an_old_one_of_the_same_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path)
    base = git(root, "rev-parse", "origin/main")
    captures(root, "one", every(WHOLE), route="/account?tab=1")
    captures(root, "two", every(WHOLE), route="/account?tab=2")
    captures(root, "two-base", every(None), route="/account?tab=2", commit=base)
    problem = local(root)
    assert NO_BASE.format(route="/account?tab=1") in problem
    assert "two-base-390.png of /account?tab=2 has no view facts" in problem


def reads(root: Path, name: str, outcome: str, at: int, *more: str) -> None:
    """A look record of the 390 px image of these captures, written at the time `at`."""
    head = git(root, "rev-parse", "HEAD")
    names = [f"{item}-390" for item in (name, *more)]
    images = [
        {
            "name": f"{item}.png",
            "sha256": ui_proof.sha256(item.encode()),
            "read": True,
            "read_at": "t",
        }
        for item in names
    ]
    write_look(root, head, names[0].encode(), outcome=outcome, images=images)
    path = look.record_path(root, head, [item["sha256"] for item in images])
    os.utime(path, (at, at))


def captured_routes(tmp_path: Path) -> Path:
    root = three_route_plans(tmp_path)
    for name, route in (("a", "/account"), ("b", "/settings"), ("c", "/c/abc")):
        write_clean_browser(root, name=name, route=route)
    return root


def test_each_look_record_that_counts_is_named(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = captured_routes(tmp_path)
    reads(root, "a", "findings", 100)
    reads(root, "b", "blocked", 200)
    problem = local(root)
    assert problem.startswith("3 problems with the look records:\n")
    assert "- a-390.png: Look review: the record for " in problem
    assert " is findings; fix the screen" in problem
    assert "- b-390.png: Look review: the record for " in problem
    assert " is blocked; fix the screen" in problem
    assert NOT_COVERED in problem


def test_a_clean_record_does_not_hide_the_failed_record_of_another_route(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = captured_routes(tmp_path)
    reads(root, "a", "clean", 300, "c")
    reads(root, "b", "findings", 100)
    problem = local(root)
    assert problem.startswith("2 problems with the look records:\n")
    assert NOT_COVERED in problem
    assert "- b-390.png: Look review: the record for " in problem


def test_a_replaced_look_record_does_not_count(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = captured_routes(tmp_path)
    reads(root, "a", "findings", 100)
    reads(root, "stray", "findings", 150)
    reads(root, "a", "blocked", 200, "b", "c")
    problem = local(root)
    assert problem.startswith("Look review: the record for ")
    assert " is blocked; fix the screen" in problem
    assert "is findings" not in problem


def test_a_capture_error_does_not_stop_the_other_groups(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    clear_ci(monkeypatch)
    root = three_route_plans(tmp_path / "work")
    fake_reviewer(tmp_path, monkeypatch, 9)
    opened = fake_browser(tmp_path, monkeypatch)
    failing: dict[str, Exception] = {
        "/account": ValueError("the account page did not load"),
        "/c/abc": subprocess.TimeoutExpired("browser", 5),
    }

    def capture(given: Path, argv: list[str]) -> int:
        for page, error in failing.items():
            if argv[0].endswith(page):
                opened.append(argv[0])
                raise error
        findings = "/settings" in argv[0] and len(failing) > 1
        code = fake_capture(given, argv, opened)
        if findings:
            edit_record(given, "settings", 390, findings=TAP)
        return code

    monkeypatch.setattr(browser, "capture", capture)
    assert look.look_main(root, PREPARE) == 1
    assert [url.rpartition(":9")[2] for url in opened] == [
        "/account",
        "/settings",
        "/c/abc",
    ]
    out = capsys.readouterr().out
    assert "Hard Eng: 2 problems with the captures:\n" in out
    assert "- `account`: the account page did not load\n" in out
    assert "- `c-id`: Command 'browser' timed out after 5 seconds" in out
    assert "settings-390.png has findings (tap-size)" in out

    (root / ".hard-eng/browser/settings-390.json").unlink()
    del failing["/c/abc"]
    assert look.look_main(root, PREPARE) == 1
    assert capsys.readouterr().out == "Hard Eng: the account page did not load\n"


def pair(root: Path, *, routes: list[str] | None = None, reference: str = "") -> str:
    head = git(root, "rev-parse", "HEAD")
    return (
        ui_unchanged.unchanged_problem(
            root, reference or UNCHANGED_UX, head, head, routes=routes or []
        )
        or ""
    )


def test_the_unchanged_pair_names_every_problem_of_a_width(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    head = git(root, "rev-parse", "HEAD")
    write_pair(root, head, head)
    edit_record(root, "before", 768, dirty=True)
    edit_record(root, "after", 768, commit="0" * 40, findings=TAP)
    problem = pair(root)
    assert "must be a Before taken at the base" in problem
    assert "was taken with uncommitted changes at 768 px" in problem
    assert "has findings that the Before capture did not record (tap-size)" in problem
    assert "390 px" not in problem and "1280 px" not in problem

    write_pair(root, head, head)
    for name in ("before", "after"):
        edit_record(root, name, 768, route=f"/{name}")
        for width in (390, 1280):
            edit_record(root, name, width, route="/a")
    problem = pair(root, routes=["/a"])
    assert "Before capture before-768.png is of the page /before" in problem
    assert "After capture after-768.png is of the page /after" in problem


def test_the_unchanged_pair_names_both_bad_links(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = ui_repo(tmp_path)
    links = UNCHANGED_UX.replace(".hard-eng/browser/", "shots/")
    problem = pair(root, reference=links)
    assert "shots/before-390.png" in problem and "shots/after-390.png" in problem

    clear_ci(monkeypatch)
    (tmp_path / "native").mkdir()
    native = native_repo(tmp_path / "native")
    plan = native / "PLAN.md"
    plan.write_text(plan.read_text().replace(BEFORE, "shots/none.png"))
    commit(native, "two pictures that no commit holds")
    problem = local(native)
    assert "Before picture shots/none.png must be a tracked picture" in problem
    assert f"After picture {AFTER} must be a tracked picture" in problem


def test_each_plan_that_does_not_fit_its_files_is_named() -> None:
    from ui_plan_owner import plans_reference_problem

    files = ["src/A.tsx", "src/B.tsx", "src/ui/C.tsx"]
    plans = {
        f"features/{name}/PLAN.md": f"## ux_reference\n{NO_UX}\n\n## Repository context\nOwners: {owned}\n"
        for name, owned in (("a", files[0]), ("b", files[1]), ("c", "src/ui/{C}.tsx"))
    }
    problem = plans_reference_problem(plans, files) or ""
    assert problem.startswith("3 problems with the plans:\n")
    assert "in features/a/PLAN.md, which is judged on these files" in problem
    assert "in features/b/PLAN.md, which is judged on these files" in problem
    assert "`src/ui/{C}.tsx` on a scope line in features/c/PLAN.md" in problem

    unowned = {name: f"## ux_reference\n{NO_UX}\n" for name in ("a", "b")}
    problem = plans_reference_problem(unowned, files) or ""
    assert "\n" not in problem and " in a (no plan of this change names" in problem


def flutter_project(root: Path) -> None:
    gates = {"packages": [{"name": "shop", "path": "app", "language": "dart"}]}
    write(root, "hard-eng.gates.json", json.dumps(gates))
    write(
        root,
        "app/pubspec.yaml",
        "name: shop\ndependencies:\n  flutter:\n    sdk: flutter\n",
    )
    for name in ("card", "row"):
        write(root, f"app/lib/ui/{name}.dart", "Widget card() => Text('New');\n")


def test_each_flutter_screen_without_its_guideline_test_is_named(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    flutter_project(tmp_path)
    partial = GUIDELINE_TEST.replace("textContrastGuideline", "other")
    partial = partial.replace("iOSTapTargetGuideline", "other")
    write(tmp_path, "app/test/card_test.dart", partial)
    screens = ["app/lib/ui/card.dart", "app/lib/ui/row.dart"]
    problem = flutter_screens.guideline_problem(tmp_path, screens) or ""
    assert problem.startswith("3 problems with the Flutter screens:\n")
    assert "card.dart does not check textContrastGuideline;" in problem
    assert "card.dart does not check iOSTapTargetGuideline;" in problem
    assert "the Flutter screen app/lib/ui/row.dart changed, but no widget" in problem

    clear_ci(monkeypatch)
    (tmp_path / "native").mkdir()
    root = native_repo(tmp_path / "native")
    (root / "app/test/card_test.dart").unlink()
    plan = root / "PLAN.md"
    text = plan.read_text().replace(PAIR, NO_UX)
    plan.write_text(text.replace("no product release", "one screen edit"))
    commit(root, "no reference and no guideline test")
    problem = local(root)
    assert "ux_reference says N/A" in problem and "no widget test imports it" in problem


def test_ship_names_the_measured_problems_and_the_drift(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path)
    drifted_records(root)
    edit_record(root, "a", 390, findings=TAP)
    head = git(root, "rev-parse", "HEAD")
    problem = (
        ui_proof.evidence_problem(
            root, head, "", [b"a-390"], ["src/App.tsx"], ["/account"]
        )
        or ""
    )
    assert "a-390.png has findings (tap-size)" in problem
    assert "a-390.png and b-390.png draw the same part" in problem


def test_one_problem_keeps_its_text(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = captured_routes(tmp_path / "look")
    head = git(root, "rev-parse", "HEAD")[:12]
    reads(root, "a", "findings", 100, "b", "c")
    assert local(root).splitlines()[0] == (
        f"Look review: the record for {head} is findings; fix the screen and run `look` again"
    )

    (tmp_path / "pair").mkdir()
    root = ui_repo(tmp_path / "pair")
    at = git(root, "rev-parse", "HEAD")
    write_pair(root, at, at)
    edit_record(root, "before", 768, dirty=True)
    assert pair(root) == (
        "the unchanged pair was taken with uncommitted changes at 768 px; commit and capture again"
    )
    one_link = UNCHANGED_UX.replace(".hard-eng/browser/after", "shots/after")
    assert pair(root, reference=one_link) == (
        "the unchanged pair must name captures in .hard-eng/browser, not shots/after-390.png"
    )

    flutter_project(tmp_path / "flutter")
    assert flutter_screens.guideline_problem(
        tmp_path / "flutter", ["app/lib/ui/row.dart"]
    ) == (
        "the Flutter screen app/lib/ui/row.dart changed, but no widget test imports it "
        "and calls meetsGuideline; add one"
    )

    (tmp_path / "native").mkdir()
    native = native_repo(tmp_path / "native")
    at = git(native, "rev-parse", "HEAD")[:12]
    assert local(native) == (
        f"PLAN.md: the unchanged After picture {AFTER} must be a tracked picture that the head commit ({at}) holds"
    )
    rendered(native)
    assert local(native) == ""


def test_the_widths_that_one_command_takes_are_one_problem(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path)
    captures(root, "after", every(WHOLE))
    problem = local(root)
    assert problem.startswith("the changed screen /account has no capture of")
    assert "\n" not in problem and f"{WIDTHS[1]} px" not in problem
