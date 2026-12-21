"""Tests for the plan rule that rows of a journey plan name an E2E test when the app has a local stack."""

from __future__ import annotations

from pathlib import Path

import pytest
from conftest import plan_document, ready_plan

UNIT_ROW = "- [ ] The notes page lists the newest note first → `tests/notes.test.tsx::the notes page lists the newest note first`"
E2E_ROW = "- [ ] The notes page lists the newest note first → `e2e/notes.spec.ts::the notes page lists the newest note first`"
JOURNEY = "Journeys: A visitor opens the notes page: 1 tap, 0 typed fields, 1 page, 0 messages; the journey is new."


def _plan(
    root: Path,
    row: str,
    journeys: str = JOURNEY,
    *,
    stack: bool = True,
    folder: str = "features/notes",
) -> Path:
    if stack:
        (root / "scripts").mkdir(exist_ok=True)
        (root / "scripts/local-stack.sh").write_text("#!/bin/sh\n")
    path = root / folder / "PLAN.md"
    path.parent.mkdir(parents=True, exist_ok=True)
    content = ready_plan(plan_document()).replace(
        "- [ ] Observe the configured command exit → N/A — fixture plan has no product test.",
        row,
    )
    path.write_text(
        content.replace("Status: Ready\n", f"Status: Ready\n{journeys}\n", 1)
    )
    return path


def _validate(path: Path, *, changed: bool = True) -> str:
    import plans

    return plans.validate_plan(path, changed=changed)


def test_a_journey_row_proved_only_by_a_unit_test_fails_naming_the_row(
    tmp_path: Path,
) -> None:
    path = _plan(tmp_path, UNIT_ROW)
    number = path.read_text().splitlines().index(UNIT_ROW) + 1
    with pytest.raises(ValueError) as error:
        _validate(path)
    assert f"Acceptance + steps line {number} names no E2E test" in str(error.value)
    assert "The notes page lists the newest note first" in str(error.value)


@pytest.mark.parametrize(
    ("row", "journeys", "stack"),
    [
        (E2E_ROW, JOURNEY, True),
        (
            "- [ ] The notes page loads → `app/integration_test/notes_test.dart::notes page loads` + `test/notes_test.dart::sums`",
            JOURNEY,
            True,
        ),
        (
            "- [ ] The notes page loads → `app/test_driver/notes_test.dart::notes page loads`",
            JOURNEY,
            True,
        ),
        (
            "- [ ] Logic: the total rounds half up → `tests/total.test.ts::rounds half up`",
            JOURNEY,
            True,
        ),
        ("- [ ] The notes page loads → N/A — copy change only.", JOURNEY, True),
        (UNIT_ROW, "Journeys: N/A — no user-facing journey changes.", True),
        (UNIT_ROW, JOURNEY, False),
    ],
    ids=[
        "e2e",
        "nested-integration",
        "flutter-drive",
        "logic",
        "no-test",
        "no-journey",
        "no-stack",
    ],
)
def test_rows_that_keep_passing(
    tmp_path: Path, row: str, journeys: str, stack: bool
) -> None:
    assert _validate(_plan(tmp_path, row, journeys, stack=stack)) == "Ready"


def test_an_unchanged_complete_plan_keeps_its_rows(tmp_path: Path) -> None:
    path = _plan(tmp_path, UNIT_ROW.replace("[ ]", "[x]"))
    path.write_text(path.read_text().replace("Status: Ready", "Status: Complete"))
    assert _validate(path, changed=False) == "Complete"


def test_a_nested_plan_finds_the_start_script_at_the_root(tmp_path: Path) -> None:
    from local_stack_layout import plan_stack_root

    path = _plan(tmp_path, UNIT_ROW, folder="features/app/notes")
    assert plan_stack_root(path) == tmp_path
    assert plan_stack_root(tmp_path / "PLAN.md") == tmp_path
    (tmp_path / "other/.git").mkdir(parents=True)
    assert plan_stack_root(tmp_path / "other/features/x/PLAN.md") is None
    with pytest.raises(ValueError, match="names no E2E test"):
        _validate(path)


def test_a_complete_plan_counts_only_when_edited_after_the_last_update(
    tmp_path: Path,
) -> None:
    from plan_e2e import journey_row_errors

    path = _plan(tmp_path, UNIT_ROW)
    content = path.read_text()
    assert journey_row_errors(path, content, lambda: False) == []
    assert len(journey_row_errors(path, content, lambda: True)) == 1


def test_any_journey_line_that_is_not_n_a_counts(tmp_path: Path) -> None:
    path = _plan(tmp_path, UNIT_ROW, "Journeys: N/A — admin only.\n" + JOURNEY)
    with pytest.raises(ValueError, match="names no E2E test"):
        _validate(path)


def test_a_logic_row_that_names_a_widget_or_page_test_fails(tmp_path: Path) -> None:
    logic = "- [ ] Logic: the newest note sorts first → `test/notes_test.dart::sorts`"
    path = _plan(tmp_path, logic)
    (tmp_path / "test").mkdir()
    (tmp_path / "test/notes_test.dart").write_text(
        "void main() { test('sorts', () {}); }\n"
    )
    assert _validate(path) == "Ready"
    (tmp_path / "test/notes_test.dart").write_text(
        "void main() { testWidgets('sorts', (WidgetTester tester) async {}); }\n"
    )
    with pytest.raises(ValueError, match="is a `Logic:` row but names a widget"):
        _validate(path)
    page = "- [ ] Logic: the list renders → `tests/notes.test.tsx::renders`"
    path = _plan(tmp_path, page)
    (tmp_path / "tests").mkdir()
    (tmp_path / "tests/notes.test.tsx").write_text(
        "import { render } from '@testing-library/react';\n"
    )
    with pytest.raises(
        ValueError, match=r"page or browser test \(tests/notes.test.tsx\)"
    ):
        _validate(path)


def _changed_plan(root: Path, journeys: str, *, stack: bool = True) -> Path:
    path = _plan(root, E2E_ROW, journeys, stack=stack)
    (root / "hard-eng.gates.json").write_text('{"shipping": {"ui_paths": ["web/**"]}}')
    return path


@pytest.mark.parametrize(
    ("journeys", "changed", "stack", "fails"),
    [
        ("", "web/notes.tsx", True, True),
        ("", "src/routes/notes.ts", True, True),
        ("", "supabase/migrations/1_notes.sql", True, True),
        ("Journeys: N/A", "web/notes.tsx", True, True),
        ("Journeys: N/A — admin script only.", "web/notes.tsx", True, False),
        (JOURNEY, "web/notes.tsx", True, False),
        ("", "docs/notes.md", True, False),
        ("", "web/notes.tsx", False, False),
    ],
    ids=[
        "ui-path",
        "route",
        "backend",
        "bare-n-a",
        "reasoned-n-a",
        "journey",
        "docs",
        "no-stack",
    ],
)
def test_a_change_that_touches_screens_routes_or_backend_needs_a_journeys_line(
    tmp_path: Path, journeys: str, changed: str, stack: bool, fails: bool
) -> None:
    from plan_e2e import journey_line_problem

    path = _changed_plan(tmp_path, journeys, stack=stack)
    touched = {"features/notes/PLAN.md", changed}
    if fails:
        with pytest.raises(ValueError, match="plan needs a `Journeys:` line"):
            journey_line_problem(tmp_path, path, touched)
    else:
        journey_line_problem(tmp_path, path, touched)
    journey_line_problem(tmp_path, path, {changed})


@pytest.mark.parametrize(
    ("status", "edited", "fails"),
    [("Complete", False, False), ("Ready", False, True), ("Complete", True, True)],
    ids=["complete-before-update", "ready", "complete-after-update"],
)
def test_a_complete_plan_last_edited_before_the_update_needs_no_journeys_line(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    status: str,
    edited: bool,
    fails: bool,
) -> None:
    import plans
    from plan_e2e import journey_line_problem

    path = _plan(tmp_path, UNIT_ROW, "")
    (tmp_path / "hard-eng.gates.json").write_text(
        '{"shipping": {"ui_paths": ["web/**"]}}'
    )
    path.write_text(
        path.read_text()
        .replace("Status: Ready", f"Status: {status}")
        .replace("- [ ]", "- [x]" if status == "Complete" else "- [ ]")
    )

    def touched_since_update(_: Path) -> bool:
        return edited

    monkeypatch.setattr(plans, "touched_since_update", touched_since_update)
    touched = {"features/notes/PLAN.md", "web/notes.tsx"}
    if fails:
        with pytest.raises(ValueError, match="plan needs a `Journeys:` line"):
            journey_line_problem(tmp_path, path, touched)
    else:
        journey_line_problem(tmp_path, path, touched)
    path.write_text(
        path.read_text().replace(f"Status: {status}\n", f"Status: {status}\n{JOURNEY}")
    )
    journey_line_problem(tmp_path, path, touched)
    if fails:
        with pytest.raises(ValueError, match="names no E2E test"):
            _validate(path)
    else:
        assert _validate(path) == "Complete"


def test_the_plan_stage_runs_the_journeys_line_rule(tmp_path: Path) -> None:
    import plans

    path = _changed_plan(tmp_path, "")
    with pytest.raises(ValueError, match="plan needs a `Journeys:` line"):
        plans.plan_stage(
            tmp_path, path, {"features/notes/PLAN.md", "web/a.tsx"}, "HEAD"
        )


def test_a_plan_under_a_package_folder_uses_the_root_script_for_both_rules(
    tmp_path: Path,
) -> None:
    from local_stack_layout import plan_stack_root
    from plan_e2e import journey_line_problem

    path = _plan(tmp_path, UNIT_ROW, folder="packages/web/features/notes")
    assert plan_stack_root(path) == tmp_path
    with pytest.raises(ValueError, match="names no E2E test"):
        _validate(path)
    (tmp_path / "hard-eng.gates.json").write_text(
        '{"shipping": {"ui_paths": ["web/**"]}}'
    )
    path.write_text(path.read_text().replace(JOURNEY + "\n", "", 1))
    touched = {"packages/web/features/notes/PLAN.md", "web/notes.tsx"}
    with pytest.raises(ValueError, match="plan needs a `Journeys:` line"):
        journey_line_problem(tmp_path, path, touched)


@pytest.mark.parametrize(
    "argv",
    [
        ["hard-eng.py", "check", "--quick"],
        ["hard-eng.py", "check", "--commit-secrets"],
        ["hard-eng.py", "stop", "claude"],
        ["hard-eng.py", "pre-push"],
        ["pre-push", "origin"],
    ],
    ids=["stop-check", "pre-push-text", "stop-hook", "pre-push", "git-pre-push"],
)
def test_a_hook_run_skips_the_stack_plan_rules(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, argv: list[str]
) -> None:
    import sys

    import plans

    path = _plan(tmp_path, UNIT_ROW)
    monkeypatch.setattr(sys, "argv", argv)
    assert _validate(path) == "Ready"
    bare = _changed_plan(tmp_path, "")
    plans.plan_stage(tmp_path, bare, {"features/notes/PLAN.md", "web/a.tsx"}, "HEAD")
    monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check"])
    with pytest.raises(ValueError, match="plan needs a `Journeys:` line"):
        plans.plan_stage(
            tmp_path, bare, {"features/notes/PLAN.md", "web/a.tsx"}, "HEAD"
        )


def test_a_stop_hook_run_skips_the_stack_plan_rules(repository: Path) -> None:
    import json
    import subprocess
    import sys

    from conftest import git
    from test_plans import install_native_hooks

    install_native_hooks(repository, "")
    gates = json.loads((repository / "hard-eng.gates.json").read_text())
    gates["shared"].append(
        {
            "name": "shell",
            "role": "shell",
            "command": [sys.executable, "-c", "", "shellcheck"],
        }
    )
    (repository / "hard-eng.gates.json").write_text(json.dumps(gates))
    path = _plan(repository, UNIT_ROW, folder=".")
    git(repository, "add", ".")
    git(repository, "commit", "-qm", "hooks")
    path.write_text(
        path.read_text().replace(
            "## Verification\nResult: Passed", "## Verification\nResult: Pending"
        )
    )
    (repository / "app.py").write_text("print('first slice')\n")
    result = subprocess.run(
        [
            sys.executable,
            "-B",
            str(repository / ".hooks/hard-eng.py"),
            "stop",
            "claude",
        ],
        cwd=repository,
        input=json.dumps(
            {
                "session_id": "build",
                "last_assistant_message": "Waiting for the background builder.",
            }
        ),
        text=True,
        capture_output=True,
        check=True,
    )
    assert json.loads(result.stdout) == {
        "systemMessage": "Hard Eng: build in progress; checks pass at Ready. Finish needs Complete + `check --plan-stage Complete`."
    }


SKIPS = "Journeys: N/A — admin script only."
MISSING = "plan needs a `Journeys:` line (or `Journeys: N/A — <reason>`): this app has a local stack and the change touches web/notes.tsx"


def _plans_in_one_change(
    root: Path, monkeypatch: pytest.MonkeyPatch, plans: dict[str, tuple[str, str]]
) -> None:
    import sys

    monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check"])
    for name, (row, journeys) in plans.items():
        _plan(root, row, journeys, folder=f"features/{name}")
    (root / "hard-eng.gates.json").write_text('{"shipping": {"ui_paths": ["web/**"]}}')
    (root / "web").mkdir()
    (root / "web/notes.tsx").write_text("export {};\n")


@pytest.mark.parametrize(
    ("journeys", "named"),
    [(["", "", ""], "abc"), ([""], "a"), (["", SKIPS, ""], "ac"), ([SKIPS], "")],
    ids=["three", "one", "two-of-three", "skip-with-reason"],
)
def test_one_run_names_every_plan_that_misses_its_journeys_line(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    journeys: list[str],
    named: str,
) -> None:
    from plans import validate_plans

    plans = {name: (E2E_ROW, line) for name, line in zip("abc", journeys)}
    _plans_in_one_change(repository, monkeypatch, plans)
    if not named:
        assert validate_plans(repository, base="HEAD", stage="Ready") == "Ready"
        return
    with pytest.raises(ValueError) as error:
        validate_plans(repository, base="HEAD", stage="Ready")
    assert str(error.value).splitlines() == [
        f"features/{name}/PLAN.md: {MISSING}" for name in named
    ]


def test_a_missing_journeys_line_and_another_plan_fault_are_named_in_one_run(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plans

    faults = {"a": (E2E_ROW, ""), "b": (UNIT_ROW, JOURNEY)}
    _plans_in_one_change(repository, monkeypatch, faults)
    changed = {"features/a/PLAN.md", "features/b/PLAN.md", "web/notes.tsx"}
    with pytest.raises(ValueError) as alone:
        plans.plan_stage(repository, repository / "features/b/PLAN.md", changed, "HEAD")
    with pytest.raises(ValueError) as error:
        plans.validate_plans(repository, base="HEAD", stage="Ready")
    assert str(error.value).splitlines() == [
        f"features/a/PLAN.md: {MISSING}",
        str(alone.value),
    ]
    (repository / "features/a").rename(repository / "features/c")
    _plan(repository, UNIT_ROW, JOURNEY, folder="features/d")
    with pytest.raises(ValueError) as later:
        plans.validate_plans(repository, base="HEAD", stage="Ready")
    assert str(later.value).splitlines() == [
        str(alone.value),
        f"features/c/PLAN.md: {MISSING}",
        str(alone.value).replace("features/b/PLAN.md", "features/d/PLAN.md"),
    ]


def test_a_hook_run_stops_at_its_first_plan_fault(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import sys

    from plan_parent import each_stage

    monkeypatch.setattr(sys, "argv", ["hard-eng.py", "stop"])
    staged: list[Path] = []

    def faulty(path: Path) -> str:
        staged.append(path)
        raise ValueError(f"{path}: fault")

    with pytest.raises(ValueError, match="^a: fault$"):
        each_stage([Path("a"), Path("b")], faulty, "")
    assert staged == [Path("a")]
