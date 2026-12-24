"""Each plan acceptance line names a test that exists and was not skipped."""

import json
import re
import time
from pathlib import Path
from types import ModuleType

import change_size
import gate_config
import pytest
from conftest import add_origin, commit, configure, gate, git, init, plan_document
from gate_config import repository_files
from plan_tests import acceptance_rows, missing_tests
from plans import (
    is_plan_path,
    plan_files,
    validate_plan,
    validate_plans,
)
from test_plans import edit, new_file, released_branch

# Fixture IDs are built so this file names no real registry ID.
REQ = "REQ"
EXIT_ID = f"{REQ}-APP-EXIT"
VALUE_ID = f"{REQ}-APP-VALUE"
UNPROVED = "- [x] Observe the configured command exit → N/A — fixture plan has no product test."


@pytest.mark.parametrize("status", ["Ready", "Complete"])
@pytest.mark.parametrize(
    ("line", "accepted"),
    [
        ("- [x] Observe the configured command exit.", False),
        ("- [x] Exit observed → N/A — rule text only, read in review.", True),
        ("- [x] Exit observed → `tests/test_app.py::test_exit[0|1]`.", True),
        ("- [x] Exit observed → `test/exit.test.ts::reports the exit`.", True),
        (f"- [x] Exit observed → {EXIT_ID}.", True),
    ],
)
def test_each_acceptance_line_names_its_test_or_why_none_applies(
    tmp_path: Path, completed_plan: str, status: str, line: str, accepted: bool
) -> None:
    path = tmp_path / "PLAN.md"
    plan = completed_plan.replace("Status: Complete", f"Status: {status}")
    path.write_text(plan.replace(UNPROVED, line))
    if accepted:
        assert validate_plan(path) == status
    else:
        with pytest.raises(
            ValueError, match="Acceptance .*`path::test name`.*requirement ID"
        ):
            validate_plan(path)


@pytest.mark.parametrize(
    ("reference", "exists"),
    [
        ("tests/test_app.py::test_exit", True),
        ("tests/test_app.py::test_exit[0|1]", True),
        ("test/exit.test.ts::reports the exit", True),
        ("tests/test_app.py::TestApp::test_method", True),
        ("Tests/AppTests/ExitTests.swift::reportsTheExit", True),
        ("Tests/AppTests/ExitTests.swift::testExitCode", True),
        ("Tests/AppTests/ExitTests.swift::reportsTheExitCode", False),
        ("tests/test_app.py::test_gone", False),
        ("tests/test_other.py::test_exit", False),
        ("app.py::test_exit", False),
        ("../outside/tests/test_app.py::test_exit", False),
    ],
)
def test_complete_plan_cannot_name_a_missing_test(
    runner: ModuleType, reference: str, exists: bool
) -> None:
    root = runner.ROOT
    (root / "tests").mkdir()
    (root / "tests/test_app.py").write_text(
        "def test_exit() -> None: ...\n"
        "class TestApp:\n    def test_method(self) -> None: ...\n"
    )
    (root / "app.py").write_text("def test_exit() -> None: ...\n")
    (root / "test").mkdir()
    (root / "test/exit.test.ts").write_text("it('reports the exit', () => {});\n")
    (root / "Tests/AppTests").mkdir(parents=True)
    (root / "Tests/AppTests/ExitTests.swift").write_text(
        "@Test func reportsTheExit() {}\nfinal class ExitCases: XCTestCase {\n"
        "    func testExitCode() throws {}\n}\n"
    )
    plan = root / "PLAN.md"
    plan.write_text(
        plan.read_text().replace(UNPROVED, f"- [x] Exit observed → `{reference}`.")
    )
    if exists:
        assert validate_plans(root, base="0" * 40, stage="Complete") == "Complete"
    else:
        with pytest.raises(ValueError, match="tests that do not exist: "):
            validate_plans(root, base="0" * 40, stage="Complete")


@pytest.mark.parametrize(
    ("registry", "covered", "accepted"),
    [
        ("Proof: check", True, True),
        ("Proof: check", False, False),
        ("Proof: guidance", False, False),
        ("Status: Retired", True, False),
        (None, True, False),
    ],
    ids=["tested", "untested", "guidance", "retired", "unknown"],
)
def test_complete_plan_resolves_a_requirement_id_to_its_tests(
    runner: ModuleType, registry: str | None, covered: bool, accepted: bool
) -> None:
    root = runner.ROOT
    if registry:
        (root / "docs").mkdir()
        (root / "docs/requirements.md").write_text(
            f"## {EXIT_ID} — Exit code\n\nThe command exits with zero.\n\n{registry}\n"
        )
    (root / "tests").mkdir()
    docstring = f'    """{EXIT_ID}: exit is zero."""\n' if covered else ""
    (root / "tests/test_app.py").write_text(f"def test_exit() -> None:\n{docstring}")
    plan = root / "PLAN.md"
    plan.write_text(plan.read_text().replace(UNPROVED, f"- [x] Exit → {EXIT_ID}."))
    if accepted:
        assert validate_plans(root, base="0" * 40, stage="Complete") == "Complete"
    else:
        with pytest.raises(ValueError, match=f"untested requirements: {EXIT_ID}"):
            validate_plans(root, base="0" * 40, stage="Complete")


@pytest.mark.parametrize(
    ("line", "accepted"),
    [
        ("- [x] Exit → `tests/test_app.py::test_exit` (HE-YAGNI).", True),
        ("- [x] HE-YAGNI: exit → `tests/test_app.py::test_exit`.", True),
        (f"- [x] Exit → `tests/test_app.py::test_exit` ({EXIT_ID}).", False),
        ("- [x] Exit → HE-YAGNI.", False),
    ],
    ids=["rule-beside-test", "rule-first", "project-id-beside-test", "rule-alone"],
)
def test_a_rule_id_beside_the_named_test_is_a_citation_not_a_claim_of_coverage(
    runner: ModuleType, line: str, accepted: bool
) -> None:
    root = runner.ROOT
    (root / "tests").mkdir()
    (root / "tests/test_app.py").write_text("def test_exit() -> None: ...\n")
    plan = root / "PLAN.md"
    plan.write_text(plan.read_text().replace(UNPROVED, line))
    if accepted:
        assert validate_plans(root, base="0" * 40, stage="Complete") == "Complete"
    else:
        with pytest.raises(ValueError, match="untested requirements"):
            validate_plans(root, base="0" * 40, stage="Complete")


@pytest.mark.parametrize("by_id", [False, True], ids=["path", "id"])
@pytest.mark.parametrize("skipped", [False, True])
def test_check_fails_when_an_acceptance_test_was_skipped(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    skipped: bool,
    by_id: bool,
) -> None:
    """Only gate loading is faked; the plan, gate run, report and check are real."""
    root = runner.ROOT
    (root / "main.py").write_text(f"value = {VALUE_ID!r}\n")
    (root / "tests").mkdir()
    (root / "tests/test_main.py").write_text(
        f'def test_value() -> None:\n    """{VALUE_ID}: value kept."""\n'
    )
    (root / "docs").mkdir()
    (root / "docs/requirements.md").write_text(
        f"## {VALUE_ID} — Value\n\nThe value is kept.\n\nProof: check\n"
    )
    proof = VALUE_ID if by_id else "`tests/test_main.py::test_value`"
    plan = root / "PLAN.md"
    plan.write_text(plan.read_text().replace(UNPROVED, f"- [x] Value kept → {proof}."))
    marker = "<skipped/>" if skipped else ""
    junit = f'<testsuite><testcase name="test_other"/><testcase name="test_value">{marker}</testcase></testsuite>'
    coverage = {
        "files": {"main.py": {"summary": {"covered_lines": 1, "num_statements": 1}}}
    }
    code = (
        "from pathlib import Path;Path('coverage').mkdir(exist_ok=True);"
        f"Path('coverage/junit.xml').write_text({junit!r});"
        f"Path('coverage/coverage.json').write_text({json.dumps(coverage)!r})"
    )
    tests = gate(
        "tests",
        code,
        role="tests",
        report={
            "type": "python-tests",
            "tests": "coverage/junit.xml",
            "coverage": "coverage/coverage.json",
        },
    )
    group = {"path": ".", "language": "python", "sources": ["main.py"]}
    configure(root, [tests])

    def load_groups(*_: object, **__: object) -> list[dict[str, object]]:
        return [{**group, "checks": [tests]}]

    monkeypatch.setattr(gate_config, "load_groups", load_groups)
    assert runner.check(base="0" * 40, plan_stage="Complete") == int(skipped)
    output = capsys.readouterr().out
    assert ("skipped: test_value" in output) is skipped


def test_feature_check_sees_plans_the_release_will_check(tmp_path: Path) -> None:
    """A plan edited on the integration branch fails the feature PR, not only the release."""
    root = tmp_path / "project"
    init(root)
    legacy = plan_document().replace(
        UNPROVED, "- [x] Observe the configured command exit."
    )
    (root / "features/old").mkdir(parents=True)
    (root / "features/old/PLAN.md").write_text(legacy)
    commit(root, "release")
    git(root, "branch", "-M", "main")
    git(root, "checkout", "-qb", "develop")
    (root / "features/old/PLAN.md").write_text(legacy + "\nReopened on develop.\n")
    commit(root, "edit plan on develop")
    git(root, "checkout", "-qb", "feature")
    (root / "app.py").write_text("value = 1\n")
    commit(root, "feature code")
    with pytest.raises(ValueError, match="features/old/PLAN.md: Acceptance"):
        validate_plans(root, base="develop", stage="Complete")


def test_plan_stage_cannot_reuse_an_old_plan_for_changed_work(tmp_path: Path) -> None:
    root = tmp_path / "project"
    init(root)
    (root / "PLAN.md").write_text(plan_document())
    commit(root, "finished work")
    assert validate_plans(root, stage="Complete") == "Complete"
    (root / "app.py").write_text("value = 1\n")
    with pytest.raises(ValueError, match="need an applicable PLAN.md"):
        validate_plans(root, stage="Complete")


def test_plan_listing_matches_the_full_listing_filter(tmp_path: Path) -> None:
    root = tmp_path / "project"
    init(root)
    (root / ".gitignore").write_text("features/ignored/\n")
    (root / "Plan.MD").write_text(plan_document())
    for name in ("features/a/PLAN.md", "features/deep/er/plan.md", "features/PLAN.md"):
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(plan_document())
    (root / "docs").mkdir()
    (root / "docs/PLAN.md").write_text("not a plan path\n")
    (root / "other/features").mkdir(parents=True)
    (root / "other/features/PLAN.md").write_text("not a plan path\n")
    (root / "features/ignored").mkdir()
    (root / "features/ignored/PLAN.md").write_text(plan_document())
    (root / "features/linked").mkdir()
    (root / "features/linked/PLAN.md").symlink_to(root / "Plan.MD")
    commit(root, "plans")
    (root / "features/new").mkdir()
    (root / "features/new/PLAN.md").write_text(plan_document())
    expected = [
        path for path in repository_files(root) if is_plan_path(path.relative_to(root))
    ]
    assert len(expected) == 5
    assert plan_files(root) == expected


def test_an_unpushed_plan_on_the_default_branch_covers_a_later_fix(
    tmp_path: Path,
) -> None:
    root = tmp_path / "project"
    init(root)
    (root / "README.md").write_text("first\n")
    commit(root, "first")
    add_origin(root)
    git(root, "fetch", "-q", "origin")
    (root / "PLAN.md").write_text(plan_document())
    commit(root, "plan and work")
    (root / "app.py").write_text("value = 1\n")
    assert validate_plans(root, stage="Complete") == "Complete"


def test_the_skip_rule_and_the_plan_rule_judge_the_same_plans(tmp_path: Path) -> None:
    root = tmp_path / "project"
    init(root)
    (root / ".hooks").mkdir()
    (root / ".hooks/hard-eng.py").write_text("")
    (root / "a.py").write_text("value = 0\n")
    (root / "PLAN.md").write_text(
        plan_document().replace(
            UNPROVED, "- [x] Moved → `tests/test_moved.py::test_moved`."
        )
    )
    commit(root, "base")
    add_origin(root)
    git(root, "fetch", "-q", "origin")
    git(root, "switch", "-qc", "work")
    (root / "features/moved").mkdir(parents=True)
    git(root, "mv", "PLAN.md", "features/moved/PLAN.md")
    commit(root, "move the plan")
    assert change_size.plan_references(root, None) == set()
    git(root, "switch", "-q", "main")
    (root / "features/open").mkdir(parents=True)
    (root / "features/open/PLAN.md").write_text(
        plan_document()
        .replace("Status: Complete", "Status: Ready")
        .replace(UNPROVED, "- [x] Open → `tests/test_open.py::test_open`.")
    )
    commit(root, "open plan on the base")
    git(root, "push", "-q", "origin", "main")
    git(root, "switch", "-q", "work")
    git(root, "merge", "-q", "main")
    (root / "a.py").write_text("value = 1\nother = 2\n" * 20)
    commit(root, "big change")
    assert {name for _, name in change_size.plan_references(root, None)} == {
        "test_open"
    }
    with pytest.raises(ValueError, match="features/open/PLAN.md: plan is Ready"):
        validate_plans(root)


def open_plan_on_the_base(repository: Path, completed_plan: str, status: str) -> None:
    (repository / "PLAN.md").write_text(
        completed_plan.replace("Status: Complete", f"Status: {status}")
    )
    released_branch(repository)


@pytest.mark.parametrize("status", ["Draft", "Ready"])
def test_a_small_change_needs_no_plan_when_the_base_holds_an_open_plan(
    repository: Path,
    completed_plan: str,
    capsys: pytest.CaptureFixture[str],
    status: str,
) -> None:
    open_plan_on_the_base(repository, completed_plan, status)
    edit(repository, "a.py", 3)
    commit(repository, "small code change")
    assert validate_plans(repository) == "Complete"
    assert "Size: small" in capsys.readouterr().out
    assert validate_plans(repository, stage="Ready") == "Ready"
    assert validate_plans(repository, "main") == "Complete"


@pytest.mark.parametrize("status", ["Draft", "Ready"])
def test_a_big_change_is_judged_by_the_open_plan_of_the_base(
    repository: Path, completed_plan: str, status: str
) -> None:
    open_plan_on_the_base(repository, completed_plan, status)
    new_file(repository)
    commit(repository, "big code change")
    with pytest.raises(ValueError, match=f"plan is {status}; this check requires"):
        validate_plans(repository)


@pytest.mark.parametrize("big", [False, True], ids=["small", "big"])
def test_a_branch_that_edits_the_open_plan_is_judged_by_it(
    repository: Path,
    completed_plan: str,
    monkeypatch: pytest.MonkeyPatch,
    big: bool,
) -> None:
    open_plan_on_the_base(repository, completed_plan, "Ready")
    new_file(repository) if big else edit(repository, "a.py", 3)
    (repository / "PLAN.md").write_text(
        completed_plan.replace("Status: Complete", "Status: Ready") + "\nmore\n"
    )
    commit(repository, "code and plan")
    asked: list[Path] = []

    def size_asked(root: Path) -> tuple[bool, str]:
        asked.append(root)
        return True, ""

    monkeypatch.setattr(change_size, "size_verdict", size_asked)
    with pytest.raises(ValueError, match="plan is Ready; this check requires"):
        validate_plans(repository)
    assert asked == []


@pytest.mark.parametrize(
    ("old", "new", "refusal"),
    [
        ("Retro: None — fixture command, no check failed.", "Retro: None", "Retro"),
        ("Retro: None — fixture command, no check failed.", "Retro: none.", "Retro"),
        (
            "Same cause: N/A — fixture command, not a fix.",
            "Same cause: NONE",
            "Same cause",
        ),
        ("Retro: None — fixture command, no check failed.", "Retro: None —", "Retro"),
        ("Retro: None — fixture command, no check failed.", "Retro: None -", "Retro"),
        ("Retro: None — fixture command, no check failed.", "Retro: None --", "Retro"),
        ("Retro: None — fixture command, no check failed.", "Retro: None —.", "Retro"),
        ("Retro: None — fixture command, no check failed.", "Retro: None:", "Retro"),
        (
            "Retro: None — fixture command, no check failed.",
            "Retro: None —   ",
            "Retro",
        ),
        (
            "Same cause: N/A — fixture command, not a fix.",
            "Same cause: None —",
            "Same cause",
        ),
        (
            "Same cause: N/A — fixture command, not a fix.",
            "Same cause: None -",
            "Same cause",
        ),
        (
            "Retro: None — fixture command, no check failed.",
            "Retro: None — no failed check or correction",
            None,
        ),
        (
            "Retro: None — fixture command, no check failed.",
            "Retro: None — no test or N/A reason was missing.",
            None,
        ),
        (
            "Retro: None — fixture command, no check failed.",
            "Retro: Fixed in `tests/test_gone.py::test_gone`.",
            "tests that do not exist: tests/test_gone.py::test_gone",
        ),
        (
            "Same cause: N/A — fixture command, not a fix.",
            "Same cause: One owner; `tests/test_gone.py::test_gone` proves it.",
            "tests that do not exist: tests/test_gone.py::test_gone",
        ),
        (
            "Retro: None — fixture command, no check failed.",
            "Retro: Fixed: see `tests/test_gone.py::test_gone`.",
            "tests that do not exist: tests/test_gone.py::test_gone",
        ),
        (
            "Retro: None — fixture command, no check failed.",
            "Retro: Fixed in `tests/test_real.py::test_real`.",
            None,
        ),
        (
            "Same cause: N/A — fixture command, not a fix.",
            "Same cause: HE-YAGNI, step 3 of the plan.",
            None,
        ),
        (
            "Same cause: N/A — fixture command, not a fix.",
            "Same cause: `gate_schedule.py::run_checks` grew past its limit.",
            None,
        ),
    ],
)
def test_a_retro_or_same_cause_line_needs_a_reason_and_real_tests(
    repository: Path, completed_plan: str, old: str, new: str, refusal: str | None
) -> None:
    (repository / "tests").mkdir()
    (repository / "tests/test_real.py").write_text("def test_real() -> None: ...\n")
    (repository / "PLAN.md").write_text(completed_plan.replace(old, new))
    if refusal is None:
        assert validate_plans(repository, "0" * 40, "Complete") == "Complete"
        return
    with pytest.raises(ValueError, match=refusal) as error:
        validate_plans(repository, "0" * 40, "Complete")
    if "exist" not in refusal:
        assert "None — <reason>" in str(error.value)


def test_the_missing_reason_refusal_names_its_line(
    repository: Path, completed_plan: str
) -> None:
    line = "Evidence: The test asserts the exit; N/A for the rest of this long line"
    (repository / "PLAN.md").write_text(
        completed_plan.replace(
            "Evidence: The test asserts the observed command exit; this is fixture data.",
            line,
        )
    )
    with pytest.raises(ValueError, match="needs an inline reason") as error:
        validate_plans(repository, "0" * 40, "Complete")
    assert line[:60] in str(error.value)
    assert line[:61] not in str(error.value)


def test_each_missing_na_reason_is_named_with_its_line_number(
    repository: Path, completed_plan: str
) -> None:
    evidence = (
        "Evidence: The test asserts the observed command exit; this is fixture data."
    )
    plan = completed_plan.replace(evidence, "Evidence: N/A for the whole run").replace(
        "Retro: None — fixture command, no check failed.",
        "Retro: N/A, no check failed.\nNote: N/A here too",
    )
    (repository / "PLAN.md").write_text(plan)
    bare = [
        number
        for number, line in enumerate(plan.splitlines(), 1)
        if "N/A" in line and "N/A —" not in line
    ]
    assert len(bare) == 3
    with pytest.raises(ValueError, match="needs an inline reason") as error:
        validate_plans(repository, "0" * 40, "Complete")
    message = str(error.value)
    for number in bare:
        text = plan.splitlines()[number - 1].strip()[:60]
        assert f"line {number}: {text}" in message
    assert message.count("N/A — reason") == 1


RETRO_LINE = "Retro: None — fixture command, no check failed."


def test_a_test_named_on_a_later_line_of_the_retro_value_must_exist(
    repository: Path, completed_plan: str
) -> None:
    (repository / "PLAN.md").write_text(
        completed_plan.replace(
            RETRO_LINE,
            "Retro: these items, each with its test.\n"
            "- Fixed → `tests/test_gone.py::test_gone`.",
        )
    )
    with pytest.raises(ValueError, match="tests/test_gone.py::test_gone"):
        validate_plans(repository, "0" * 40, "Complete")


def test_a_test_named_in_a_later_field_is_not_counted_for_the_retro_line(
    repository: Path, completed_plan: str
) -> None:
    (repository / "PLAN.md").write_text(
        completed_plan.replace(
            RETRO_LINE,
            RETRO_LINE + "\nDelivery: see `tests/test_gone.py::test_gone`.",
        )
    )
    assert validate_plans(repository, "0" * 40, "Complete") == "Complete"


@pytest.mark.parametrize(
    ("line", "ends"),
    [
        ("- a list item: with a colon", False),
        ("see: a label in small letters", False),
        ("Decided (14): a label with a bracket", False),
        ("9 items: a label that starts with a digit", False),
        ("Fixed in the next change", False),
        ("", False),
        ("### A heading", True),
        ("A: a field of one letter", True),
        ("Zone_a+b/c d: a field with each joining sign", True),
    ],
)
def test_a_retro_value_ends_at_the_next_field_or_heading(
    repository: Path, completed_plan: str, line: str, ends: bool
) -> None:
    later = f"{RETRO_LINE}\n{line}\nSee `tests/test_gone.py::test_gone`."
    (repository / "PLAN.md").write_text(completed_plan.replace(RETRO_LINE, later))
    if ends:
        assert validate_plans(repository, "0" * 40, "Complete") == "Complete"
        return
    with pytest.raises(ValueError, match="Retro names tests that do not exist"):
        validate_plans(repository, "0" * 40, "Complete")


def test_a_test_named_above_the_first_field_is_not_counted(
    repository: Path, completed_plan: str
) -> None:
    above = "The test creates commands in a temporary Git repository."
    named = f"{above} See `tests/test_gone.py::test_gone`."
    (repository / "PLAN.md").write_text(completed_plan.replace(above, named))
    assert validate_plans(repository, "0" * 40, "Complete") == "Complete"


def test_a_missing_retro_test_is_reported_for_the_retro_line(
    repository: Path, completed_plan: str
) -> None:
    (repository / "PLAN.md").write_text(
        completed_plan.replace(
            RETRO_LINE, "Retro: Fixed in `tests/test_gone.py::test_gone`."
        )
    )
    with pytest.raises(
        ValueError,
        match="Retro names tests that do not exist: tests/test_gone.py::test_gone",
    ):
        validate_plans(repository, "0" * 40, "Complete")


@pytest.mark.parametrize(
    "named",
    [
        "`src/gate_schedule.rs::run_checks`",
        "`src/parse.rs::Parser::header`",
        "`src/parse.rs::Config`",
        "`src/parse.rs::MAX`",
        "`parse.rs::header`",
    ],
)
def test_a_same_cause_line_may_name_rust_source_code(
    repository: Path, completed_plan: str, named: str
) -> None:
    """Same cause names the code that shares a cause, so a Rust source name is never read as a test."""
    (repository / "src").mkdir()
    (repository / "src/gate_schedule.rs").write_text("pub fn run_checks() {}\n")
    (repository / "src/parse.rs").write_text(
        "pub struct Config;\npub const MAX: u8 = 1;\nimpl Parser {\n    pub fn header(&self) {}\n}\n"
    )
    (repository / "PLAN.md").write_text(
        completed_plan.replace(
            "Same cause: N/A — fixture command, not a fix.",
            f"Same cause: {named} grew past its limit.",
        )
    )
    assert validate_plans(repository, "0" * 40, "Complete") == "Complete"


def test_a_missing_rust_unit_test_in_a_retro_line_is_reported(
    repository: Path, completed_plan: str
) -> None:
    (repository / "PLAN.md").write_text(
        completed_plan.replace(RETRO_LINE, "Retro: Fixed in `src/lib.rs::test_gone`.")
    )
    with pytest.raises(
        ValueError, match="Retro names tests that do not exist: src/lib.rs::test_gone"
    ):
        validate_plans(repository, "0" * 40, "Complete")


@pytest.mark.parametrize(
    ("report_case", "skipped"), [("<skipped/>", True), ("", False)], ids=["skip", "run"]
)
def test_the_skip_rule_fails_a_plan_test_that_the_report_shows_skipped(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    report_case: str,
    skipped: bool,
) -> None:
    root = tmp_path / "project"
    init(root)
    (root / "a.py").write_text("value = 0\n")
    commit(root, "base")
    (root / "PLAN.md").write_text(
        plan_document().replace(
            UNPROVED, "- [x] Skip → `tests/test_skip.py::test_skip`."
        )
    )
    (root / "tests.xml").write_text(
        f'<testsuite><testcase name="test_skip">{report_case}</testcase></testsuite>'
    )
    check: gate_config.Gate = {
        "name": "tests",
        "role": "tests",
        "command": ["true"],
        "report": {"tests": "tests.xml", "type": "python-tests"},
    }
    groups: list[gate_config.Group] = [{"path": ".", "checks": [check]}]
    assert bool(change_size.plan_skips(root, None, groups, 0)) is skipped
    printed = capsys.readouterr().out
    assert ("plan acceptance tests were skipped: test_skip" in printed) is skipped


COMMENTED_TESTS = [
    (
        "tests/test_ops.py",
        "# def test_divide() -> None: removed until division lands",
        "def test_divide() -> None: ...",
    ),
    (
        "tests/ops.test.ts",
        "// test('test_divide', () => {});",
        "test('test_divide', () => {});",
    ),
    (
        "tests/ops.test.js",
        '  // it("test_divide", () => {});',
        'it("test_divide", () => {});',
    ),
    (
        "test/ops_test.dart",
        "// test('test_divide', () {});",
        "test('test_divide', () {});",
    ),
    ("tests/OpsTests.swift", "// func test_divide() {}", "func test_divide() {}"),
    ("tests/OpsTests.swift", '// @Test("test_divide")', '@Test("test_divide")'),
    ("tests/ops_spec.rb", '# it "test_divide" do', 'it "test_divide" do'),
    (
        "tests/ops.rs",
        "// #[test]\n// fn test_divide() {}",
        "#[test]\nfn test_divide()\n-> Result<(), String> {\n    Ok(())\n}",
    ),
    (
        "src/ops.rs",
        "#[cfg(test)]\nmod tests {\n    // #[test]\n    // fn test_divide() {}\n}",
        "#[cfg(test)]\nmod tests {\n    #[test]\n    fn test_divide() {}\n}",
    ),
    (
        "tests/ops.rs",
        "/*\n#[test]\nfn test_divide() {}\n*/",
        "#[test]\nfn test_divide() {}",
    ),
    (
        "src/ops.rs",
        "fn a() { x(); // old; #[test] fn test_divide() {}\n}",
        "fn a() {}\n#[test]\nfn test_divide() {}",
    ),
]


RUST_TESTS = [
    '#[tokio::test(flavor = "multi_thread")]\nasync fn test_divide() {}',
    '#[sqlx::test(migrations = "db/migrations")]\nasync fn test_divide() {}',
    "#[test] // slow\nfn test_divide() {}",
    "#[test]\n#[ignore] // needs network\nfn test_divide() {}",
    '#[test]\n#[should_panic(expected = "a]b")]\nfn test_divide() {}',
    "#[rstest]\nfn test_divide() {}",
    "#[test_case(1, 2)]\nfn test_divide(a: u8, b: u8) {}",
    "#[test]\npub(crate) fn test_divide() {}",
    '#[test_case(vec![1, 2] ; "two")]\nfn test_divide(v: Vec<u8>) {}',
    "#[test_case(&[1, 2])]\nfn test_divide(v: &[u8]) {}",
    "#[rstest]\n#[case(vec![1])]\nfn test_divide(#[case] v: Vec<u8>) {}",
    "#[rstest]\n#[case(&[1][..])]\nfn test_divide(#[case] v: &[u8]) {}",
    "#[test_case('\"')]\nfn test_divide(c: char) {}",
    "#[test_case(']')]\nfn test_divide(c: char) {}",
    "#[test_case(&'static str)]\nfn test_divide(s: &str) {}",
    "#[wasm_bindgen_test]\nfn test_divide() {}",
    "#[test_matrix([1, 2], [3])]\nfn test_divide(a: u8, b: u8) {}",
    "#[quickcheck]\nfn test_divide(a: u8) -> bool { true }",
    "#[gtest]\nfn test_divide() {}",
    "#[ test ]\nfn test_divide() {}",
    "#[ignore]\n#[test]\nfn test_divide() {}",
    "#![cfg(test)]\n#[test]\nfn test_divide() {}",
    "use super::*;\n#[test]\nfn test_divide() {}",
    "mod tests {\n    #[test]\n    fn test_divide() {}\n}",
    "#[test]\nunsafe fn test_divide() {}",
    "fn helper() {}\n/* Integration cases */\n#[test]\nfn test_divide() {}",
    "use super::*;\n/* Old cases */\n#[test]\nfn test_divide() {}",
    "#[test] /* slow */\nfn test_divide() {}",
    "#[test]\n/** Divides. */\nfn test_divide() {}",
    "#[test]\n/// Divides.\nfn test_divide() {}",
]


@pytest.mark.parametrize(
    "source",
    [
        "#[test] " + "// " * 40 + "\nfn other() {}",
        "#[test] // https://a.example/b // https://c.example/d\n" * 20
        + "fn other() {}",
    ],
    ids=["slashes", "links"],
)
def test_a_comment_after_a_test_attribute_is_read_at_once(
    tmp_path: Path, source: str
) -> None:
    """A line comment runs to its line end, so its slashes are read one way."""
    (tmp_path / "tests").mkdir()
    (tmp_path / "tests/ops.rs").write_text(source + "\n")
    started = time.process_time()
    assert missing_tests(tmp_path, [("tests/ops.rs", "test_gone")]) == [
        "tests/ops.rs::test_gone"
    ]
    assert time.process_time() - started < 1


def test_a_test_named_in_a_comment_after_an_attribute_does_not_count(
    tmp_path: Path,
) -> None:
    (tmp_path / "tests").mkdir()
    (tmp_path / "tests/ops.rs").write_text(
        "#[test] // was fn test_divide() before\nfn other() {}\n"
    )
    assert missing_tests(tmp_path, [("tests/ops.rs", "test_divide")]) == [
        "tests/ops.rs::test_divide"
    ]


@pytest.mark.parametrize("found", [True, False], ids=["real", "gone"])
@pytest.mark.parametrize(
    "note", ["", " // => Point { x: 1 };"], ids=["plain", "braced"]
)
def test_a_long_table_of_test_cases_is_read_at_once(
    tmp_path: Path, found: bool, note: str
) -> None:
    """A search starts only where an item can start in code, so a table of 3000 cases is read once."""
    table = "".join(
        f'#[test_case({n}, "x{n}" ; "case {n}")]{note}\n' for n in range(3000)
    )
    (tmp_path / "tests").mkdir()
    (tmp_path / "tests/ops.rs").write_text(
        table + "fn t(a: u8, b: &str) {}\n\n#[test]\nfn test_divide() {}\n"
    )
    name = "test_divide" if found else "test_gone"
    started = time.process_time()
    assert missing_tests(tmp_path, [("tests/ops.rs", name)]) == (
        [] if found else [f"tests/ops.rs::{name}"]
    )
    assert time.process_time() - started < 1


def test_stacked_char_cases_are_read_at_once(tmp_path: Path) -> None:
    """Each attribute argument reads one way, so a long stack of char cases cannot slow the check."""
    cases = "".join(f"#[test_case('{chr(97 + n % 26)}')]\n" for n in range(40))
    (tmp_path / "tests").mkdir()
    (tmp_path / "tests/ops.rs").write_text(cases + "fn test_divide(c: char) {}\n")
    started = time.process_time()
    assert missing_tests(tmp_path, [("tests/ops.rs", "test_gone")]) == [
        "tests/ops.rs::test_gone"
    ]
    assert time.process_time() - started < 1


GROUPED = 'describe("calls", () => {\n  it("saves a note", () => {});\n});\n'


@pytest.mark.parametrize(
    ("source", "name", "found"),
    [
        (GROUPED, "calls > saves a note", True),
        (GROUPED, "calls › saves a note", True),
        (GROUPED, "saves a note", True),
        (GROUPED, "visits > saves a note", False),
        (GROUPED, "saves a note > calls", False),
        ('it("calls > saves a note", () => {});\n', "calls > saves a note", True),
    ],
    ids=["arrow", "chevron", "plain", "other-group", "wrong-order", "one-string"],
)
def test_a_runner_group_path_names_a_js_test(
    tmp_path: Path, source: str, name: str, found: bool
) -> None:
    (tmp_path / "web").mkdir()
    (tmp_path / "web/calls.test.ts").write_text(source)
    missing = missing_tests(tmp_path, [("web/calls.test.ts", name)])
    assert missing == ([] if found else [f"web/calls.test.ts::{name}"])


@pytest.mark.parametrize("source", RUST_TESTS, ids=range(len(RUST_TESTS)))
def test_each_rust_test_form_counts(tmp_path: Path, source: str) -> None:
    (tmp_path / "tests").mkdir()
    (tmp_path / "tests/ops.rs").write_text(source + "\n")
    assert missing_tests(tmp_path, [("tests/ops.rs", "test_divide")]) == []


def test_a_rust_function_without_a_test_attribute_is_not_a_test(
    tmp_path: Path,
) -> None:
    (tmp_path / "src").mkdir()
    (tmp_path / "src/ops.rs").write_text("pub fn test_divide() {}\n")
    reference = [("src/ops.rs", "test_divide")]
    assert missing_tests(tmp_path, reference) == ["src/ops.rs::test_divide"]


@pytest.mark.parametrize(
    ("path", "comment", "real"),
    COMMENTED_TESTS,
    ids=[f"{path}-{n}" for n, (path, _, _) in enumerate(COMMENTED_TESTS)],
)
def test_a_test_named_only_on_a_comment_line_does_not_count(
    tmp_path: Path, path: str, comment: str, real: str
) -> None:
    (tmp_path / path).parent.mkdir(exist_ok=True)
    reference = [(path, "test_divide")]
    (tmp_path / path).write_text(comment + "\n")
    assert missing_tests(tmp_path, reference) == [f"{path}::test_divide"]
    (tmp_path / path).write_text(real + "\n")
    assert missing_tests(tmp_path, reference) == []
    (tmp_path / path).write_text(comment + "\n" + real + "\n")
    assert missing_tests(tmp_path, reference) == []


@pytest.mark.parametrize(
    ("path", "source", "name"),
    [
        (
            "test/http_test.dart",
            "test('sends', () {\n  expect(log, 'A: ${h['accept'] ?? '*/*'}');\n});\n"
            + "test('parses the body', () {});\n",
            "parses the body",
        ),
        (
            "Tests/HttpTests.swift",
            '@Test func sends() {\n    #expect(log == "A: \\(h("A") ?? "*/*")")\n}\n'
            + "@Test func parsesBody() {}\n",
            "parsesBody",
        ),
    ],
    ids=["dart", "swift"],
)
def test_a_comment_mark_inside_a_nested_string_hides_no_later_test(
    tmp_path: Path, path: str, source: str, name: str
) -> None:
    """A `/*` inside a string nested in an interpolation opens no comment, so a later test still counts."""
    (tmp_path / path).parent.mkdir()
    (tmp_path / path).write_text(source)
    assert missing_tests(tmp_path, [(path, name)]) == []


@pytest.mark.parametrize("extra", ["", "\n- [x] An old line with no named proof."])
@pytest.mark.parametrize(
    ("removed", "refused"), [("test_named", True), ("test_unnamed", False)]
)
def test_removing_a_test_that_a_plan_names_is_refused_even_in_a_small_change_with_no_plan_edit(
    repository: Path, completed_plan: str, removed: str, refused: bool, extra: str
) -> None:
    (repository / "tests").mkdir()
    source = repository / "tests/test_one.py"
    both = "def test_named():\n    pass\n\n\ndef test_unnamed():\n    pass\n"
    source.write_text(both)
    old = repository / "features/old/PLAN.md"
    old.parent.mkdir(parents=True)
    named = "- [x] Observe it → `tests/test_one.py::test_named`." + extra
    old.write_text(completed_plan.replace(UNPROVED, named))
    base = commit(repository, "plans and tests")
    source.write_text(both.replace(f"def {removed}():\n    pass\n", ""))
    if not refused:
        mine = repository / "features/mine/PLAN.md"
        mine.parent.mkdir()
        mine.write_text(completed_plan)
        assert validate_plans(repository, base, "Complete") == "Complete"
        return
    with pytest.raises(
        ValueError,
        match="features/old/PLAN.md: acceptance names tests that do not exist: tests/test_one.py::test_named",
    ):
        validate_plans(repository, base, "Complete")


NAMED_ROW = "- [x] Observe it → `tests/test_one.py::test_named`."


def old_plan_of_form(plan: str, form: str) -> str:
    text = plan.replace(UNPROVED, NAMED_ROW)
    if form == "no ux_reference section":
        return re.sub(r"(?ms)^## ux_reference\n.*?(?=^## )", "", text)
    if form == "a bare N/A":
        return text.replace("Verify fixture", "Notes: N/A\nVerify fixture", 1)
    if form == "a ./ path":
        return text.replace("`tests/test_one", "`./tests/test_one")
    return text


@pytest.mark.parametrize("how", ["edit", "delete the file"])
@pytest.mark.parametrize(
    "form", ["plain", "no ux_reference section", "a bare N/A", "a ./ path"]
)
def test_removing_a_named_test_is_refused_whatever_the_form_of_the_old_plan(
    repository: Path, completed_plan: str, form: str, how: str
) -> None:
    (repository / "tests").mkdir()
    source = repository / "tests/test_one.py"
    source.write_text(
        "def test_named():\n    pass\n\n\ndef test_unnamed():\n    pass\n"
    )
    old = repository / "features/old/PLAN.md"
    old.parent.mkdir(parents=True)
    text = old_plan_of_form(completed_plan, form)
    old.write_text(text)
    base = commit(repository, "plans and tests")
    mine = repository / "features/mine/PLAN.md"
    mine.parent.mkdir()
    mine.write_text(completed_plan)
    if how == "edit":
        source.write_text("def test_unnamed():\n    pass\n")
    else:
        source.unlink()
    line = next(n for n, row in enumerate(text.splitlines(), 1) if "test_named" in row)

    with pytest.raises(
        ValueError,
        match=rf"features/old/PLAN.md: acceptance names tests that do not exist: \S*tests/test_one.py::test_named \(line {line}\)",
    ):
        validate_plans(repository, base, "Complete")


def test_the_lenient_reader_gives_the_rows_of_the_strict_reader(
    completed_plan: str,
) -> None:
    text = completed_plan.replace(
        UNPROVED,
        f"{NAMED_ROW}\n- [x] A row with no proof.\n- [x] Two → `a/test_x.py::test_a` and `b/test_y.py::test_b[1|2]`.",
    )
    rows = acceptance_rows(text)

    assert [refs for _, refs in rows] == [
        [("tests/test_one.py", "test_named")],
        [],
        [("a/test_x.py", "test_a"), ("b/test_y.py", "test_b")],
    ]
    lines = text.splitlines()
    assert [number for number, _ in rows] == [
        lines.index(row) + 1
        for row in lines
        if row.startswith("- [x] ")
        and ("test_named" in row or "no proof" in row or "test_a" in row)
    ]
    assert (
        acceptance_rows(re.sub(r"(?m)^## Acceptance \+ steps$", "## Steps", text)) == []
    )
