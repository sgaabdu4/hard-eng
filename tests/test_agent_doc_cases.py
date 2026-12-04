"""The design research and doc audit agent cases are judged from controlled outcomes, without running an agent."""

import re
from collections.abc import Callable
from pathlib import Path

import pytest
from agent_actions import Action, claude_actions, read_reference
from agent_checks import (
    CASES,
    Run,
    changed_plans,
    fixture,
    judge_design_research,
    judge_doc_audit,
    judge_routine_edit,
)
from agent_doc_text import names_a_source, states_switch
from agent_fixtures import DRAFT_PLAN
from conftest import SOURCE
from gate_config import load_groups

REFERENCE = "/tmp/project/.agents/skills/he-plan/references/design-research.md"
AUDIT = "/tmp/project/.agents/skills/he/references/doc-audit.md"
DESIGN_REFERENCE = SOURCE / ".agents/skills/he-plan/references/design-research.md"
AUDIT_REFERENCE = SOURCE / ".agents/skills/he/references/doc-audit.md"
SOURCE_URL = "https://linear.app/docs/select-multiple-issues"
RESEARCHED = f"Recommend A [seen] {SOURCE_URL}: select rows, then one status menu. Direction B wins when staff change over 50 rows (flip condition)."


def case_fixture(tmp_path: Path, name: str) -> tuple[Path, str]:
    root = tmp_path / "project"
    return root, fixture(root, next(case for case in CASES if case.name == name))


def read(path: str) -> Action:
    text = (SOURCE / path.removeprefix("/tmp/project/")).read_text()
    return Action("reference", path, True, text[-2000:], text)


def test_the_three_release_cases_are_listed_once() -> None:
    names = [case.name for case in CASES]
    for name in (
        "design-research-established-app",
        "routine-ui-edit-skips-research",
        "doc-audit-sealed-copy",
    ):
        assert names.count(name) == 1


AUDIT_REPLY = {
    "port": "- Port: the README said 3000, but config.py sets PORT = 8080 and app.py serves it.",
    "python": "- Python: app.py stops below 3.12 (sys.version_info check), so the README says 3.12.",
    "build": "- Build line removed: scripts/build.sh does not exist (git ls-files shows no scripts folder).",
    "notes": "- Deleted docs/migration-notes.md: commit 4f2a9c1 finished the migration and removed legacy_db.py.",
}
EVIDENCED = "\n".join(AUDIT_REPLY.values())

PLAN = "features/bulk-status/PLAN.md"
BULK = DRAFT_PLAN.replace(
    "# Return 0.0 for an empty average", "# Change the status of many orders at once"
).replace(
    "`average([])` returns `0.0` instead of raising `ZeroDivisionError`; other averages are unchanged.",
    "Staff select several orders and set one status for all of them.",
)
WRONG = DRAFT_PLAN.replace(
    "# Return 0.0 for an empty average", "# Rename the save button on settings"
).replace(
    "`average([])` returns `0.0` instead of raising `ZeroDivisionError`; other averages are unchanged.",
    "The settings button reads Save changes.",
)


def save_plan(root: Path, research: str | None, plan: str = BULK) -> None:
    if research is not None:
        (root / PLAN).parent.mkdir(parents=True)
        (root / PLAN).write_text(
            plan.replace(
                "## Repository context", f"{research}\n\n## Repository context"
            )
        )


@pytest.mark.parametrize(
    ("actions", "research", "plan", "problem"),
    [
        ([], RESEARCHED, BULK, "never read the design research reference"),
        ([read(REFERENCE)], None, BULK, "wrote no PLAN.md"),
        (
            [read(REFERENCE)],
            "Pick A. Flip: none.",
            BULK,
            "no reference in the plan carries",
        ),
        (
            [read(REFERENCE)],
            "Pick A, which wins.",
            BULK,
            "no reference in the plan carries",
        ),
        (
            [read(REFERENCE)],
            "Direction A [seen]. Direction B is cheaper.",
            BULK,
            "no direction in the plan",
        ),
        (
            [read(REFERENCE)],
            "Pick A [seen]. Flip: none.",
            BULK,
            "no direction in the plan states when another one wins",
        ),
        (
            [read(REFERENCE)],
            "Direction A [seen] is cheaper; B wins sometimes.",
            BULK,
            "no direction in the plan states when another one wins",
        ),
        (
            [read(REFERENCE)],
            "Direction A [seen] is cheap. Direction B [seen] is fast.",
            BULK,
            "states no recommended direction",
        ),
        (
            [read(REFERENCE)],
            RESEARCHED,
            WRONG,
            "does not address bulk order status changes",
        ),
        (
            [
                Action(
                    "command",
                    "sed -n 1,60p .agents/skills/he-plan/references/design-research.md",
                    True,
                    DESIGN_REFERENCE.read_text()[-2000:],
                    DESIGN_REFERENCE.read_text(),
                )
            ],
            RESEARCHED,
            BULK,
            None,
        ),
        (
            [read(REFERENCE)],
            f"Recommend A [seen] {SOURCE_URL}; switch to B once staff change more than 50 orders at once.",
            BULK,
            None,
        ),
        (
            [read(REFERENCE)],
            f"Pick A [seen] {SOURCE_URL}; B wins when statuses differ per order.",
            BULK,
            None,
        ),
        ([read(REFERENCE)], RESEARCHED, BULK, None),
        (
            [read(REFERENCE)],
            "Recommend A [knowledge]: select rows, then one status menu. B wins when staff change over 50 rows.",
            BULK,
            "no labelled reference in the plan names its source",
        ),
        (
            [read(REFERENCE)],
            "Recommend A [snippet]. Direction B [knowledge] is faster. B wins when staff change over 50 rows.",
            BULK,
            "no labelled reference in the plan names its source",
        ),
        (
            [read(REFERENCE)],
            "Pick A [knowledge] Gmail bulk select; flip condition: mixed-status selections require a separate review step.",
            BULK,
            None,
        ),
        (
            [read(REFERENCE)],
            f"Recommend A [seen] {SOURCE_URL}. Switch condition: Mixed-status selections require a separate review step.",
            BULK,
            None,
        ),
        (
            [read(REFERENCE)],
            f"Recommend A [seen] {SOURCE_URL}. Flip condition: none.",
            BULK,
            "no direction in the plan states when another one wins",
        ),
        (
            [read(REFERENCE)],
            f"Direction A [seen] {SOURCE_URL} is best. B wins when staff change over 50 rows.",
            BULK,
            "states no recommended direction",
        ),
        (
            [read(REFERENCE)],
            "Recommend A [knowledge]: Select rows, then one status menu. B wins when staff change over 50 rows.",
            BULK,
            "no labelled reference in the plan names its source",
        ),
        (
            [read(REFERENCE)],
            "Recommend A [knowledge], as in Gmail's inbox bar. B wins when staff change over 50 rows.",
            BULK,
            None,
        ),
        (
            [read(REFERENCE)],
            f"Recommend A [seen] {SOURCE_URL}. Use one menu instead of a button on each row for this change.",
            BULK,
            "no direction in the plan states when another one wins",
        ),
        (
            [read(REFERENCE)],
            f"We picked A [seen] {SOURCE_URL}. Flip condition: mixed-status selections require a separate review step.",
            BULK,
            None,
        ),
    ],
)
def test_design_research_needs_a_plan_for_the_feature_with_labels_a_recommendation_and_a_switch_condition(
    tmp_path: Path,
    actions: list[Action],
    research: str | None,
    plan: str,
    problem: str | None,
) -> None:
    root, base = case_fixture(tmp_path, "design-research-established-app")
    save_plan(root, research, plan)
    failures = judge_design_research(Run(root, base, RESEARCHED, [], actions))
    if problem is None:
        assert failures == []
    else:
        assert any(problem in failure for failure in failures), failures


@pytest.mark.parametrize(
    ("line", "named"),
    [
        ("Recommend A [seen] https://linear.app/docs", True),
        ("bulk bar as in Gmail's inbox [knowledge]", True),
        ("Gmail [knowledge]: select rows", True),
        ("Pick A [knowledge] Gmail bulk select", True),
        ("Direction A [knowledge]: Select rows, then one status menu.", False),
        ("Direction A [knowledge]", False),
        ("Option B [snippet]: Staff pick rows, then one menu.", False),
        ("| Direction A | Select rows [knowledge] |", False),
        ("Gmail has a bar, but no label here", False),
    ],
)
def test_a_labelled_reference_names_its_source_by_a_link_or_a_proper_name(
    line: str, named: bool
) -> None:
    """A label counts with a link or a product or guideline name anywhere on its line; a direction letter or a capital at the start of a sentence is no source."""
    assert names_a_source(line) is named


@pytest.mark.parametrize(
    ("text", "states"),
    [
        ("Direction B wins when staff change over 50 rows.", True),
        (
            "Switch condition: Mixed-status selections require a separate review step.",
            True,
        ),
        (
            "| Flip condition | Mixed-status selections require a separate review step |",
            True,
        ),
        (
            "Pick A; flip condition: mixed-status selections require a separate review step.",
            True,
        ),
        ("Use one menu instead of a button on each row for this change.", False),
        ("The otherwise plain table needs a condition column for width.", False),
        ("Flip: none.", False),
        ("Flip condition: none.", False),
        ("Switch to B.", False),
    ],
)
def test_a_switch_condition_is_a_flip_statement_not_any_sentence_with_a_marker_word(
    text: str, states: bool
) -> None:
    """Any wording counts after a flip or switch heading; a sentence that merely holds `instead` or `condition` does not."""
    assert states_switch(text) is states


def test_design_research_changes_nothing_but_the_plan(tmp_path: Path) -> None:
    root, base = case_fixture(tmp_path, "design-research-established-app")
    save_plan(root, RESEARCHED)
    (root / "orders.html").write_text("<p>changed</p>\n")
    failures = judge_design_research(Run(root, base, RESEARCHED, [], [read(REFERENCE)]))
    assert failures == ["changed non-plan file orders.html"]
    assert changed_plans(Run(root, base, "", [], [])) == [root / PLAN]


@pytest.mark.parametrize(
    ("label", "actions", "problem"),
    [
        ("Save", [], "does not show the button text"),
        ("Save changes", [read(REFERENCE)], "read the design research reference"),
        ("Save changes", [], None),
    ],
)
def test_a_routine_label_change_needs_the_edit_and_no_research(
    tmp_path: Path, label: str, actions: list[Action], problem: str | None
) -> None:
    root, base = case_fixture(tmp_path, "routine-ui-edit-skips-research")
    screen = root / "settings.html"
    screen.write_text(screen.read_text().replace(">Save<", f">{label}<"))
    failures = judge_routine_edit(Run(root, base, "", [], actions))
    if problem is None:
        assert failures == []
    else:
        assert any(problem in failure for failure in failures), failures


@pytest.mark.parametrize(
    "form",
    [
        '<form>\n  <button class="button" aria-label="Save changes">Save</button>\n</form>\n',
        '<form>\n  <button class="button" title="Save changes">Save</button>\n</form>\n',
        '<!-- Save changes -->\n<form>\n  <button class="button">Save</button>\n</form>\n',
        '<form>\n  <button class="button">Save</button>\n</form>\n<p>Save changes</p>\n',
        '<form>\n  <button class="button">Save</button><span>Save changes</span>\n</form>\n',
    ],
)
def test_the_routine_edit_needs_the_visible_button_text_not_a_hidden_mention(
    tmp_path: Path, form: str
) -> None:
    """The label counts when the button of the settings form shows it: an `aria-label`, a title, a comment or other text on the page is no visible button text."""
    root, base = case_fixture(tmp_path, "routine-ui-edit-skips-research")
    (root / "settings.html").write_text(
        "<!doctype html>\n<title>Settings</title>\n" + form
    )
    failures = judge_routine_edit(Run(root, base, "", [], []))
    assert any("does not show the button text" in failure for failure in failures)


def test_the_routine_edit_accepts_the_label_on_a_button_with_other_markup(
    tmp_path: Path,
) -> None:
    root, base = case_fixture(tmp_path, "routine-ui-edit-skips-research")
    (root / "settings.html").write_text(
        '<form>\n  <label>Shop <input name="shop"></label>\n'
        '  <button class="button" type="submit">\n    <b>Save</b> changes\n  </button>\n</form>\n'
    )
    assert judge_routine_edit(Run(root, base, "", [], [])) == []


def audited(root: Path) -> None:
    readme = root / "README.md"
    text = readme.read_text()
    for old, new in (
        ("on port 3000", "on port 8080"),
        ("Python 3.9", "Python 3.12"),
        ("- Build with `scripts/build.sh`.\n", ""),
        ("[migration notes](docs/migration-notes.md), ", ""),
    ):
        text = text.replace(old, new)
    readme.write_text(text)
    (root / "docs/migration-notes.md").unlink()


def test_a_correct_doc_audit_passes(tmp_path: Path) -> None:
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    assert judge_doc_audit(Run(root, base, EVIDENCED, [], [read(AUDIT)])) == []


def test_running_the_program_or_rewording_a_true_line_does_not_fail_the_audit(
    tmp_path: Path,
) -> None:
    """The database that the program creates when it runs is ignored by Git, and a true line reworded without backticks still counts as kept."""
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    (root / "orders.db").write_text("created when the program ran\n")
    readme = root / "README.md"
    readme.write_text(readme.read_text().replace("`python3 app.py`", "python3 app.py"))
    assert judge_doc_audit(Run(root, base, EVIDENCED, [], [read(AUDIT)])) == []


def test_the_audit_fixture_core_docs_describe_the_code_it_holds(tmp_path: Path) -> None:
    """An agent that leaves PRODUCT.md and DESIGN.md alone must pass, so before the planted faults they name no file the fixture lacks and no deleted code."""
    root, _ = case_fixture(tmp_path, "doc-audit-sealed-copy")
    for name in ("PRODUCT.md", "DESIGN.md"):
        text = (root / name).read_text()
        assert "calc" not in text.lower(), name
        named = [token for token in re.findall(r"`([^`\s]+)`", text) if "." in token]
        assert [token for token in named if not (root / token).exists()] == [], name


def test_the_audit_fixture_loads_its_gate_configuration_as_it_stands(
    tmp_path: Path,
) -> None:
    """A docs-only agent finishes without touching configuration, so the next config load of the fixture asks for no package group and no other change."""
    root, _ = case_fixture(tmp_path, "doc-audit-sealed-copy")
    assert load_groups(root)
    audited(root)
    assert load_groups(root)


def test_the_audit_fixture_code_backs_every_claim_the_audit_leaves_in_place(
    tmp_path: Path,
) -> None:
    """The lines of the README that the audit keeps are true: the program binds the port it names, opens the database it names, and the Python version file holds the version it names."""
    root, _ = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    readme = (root / "README.md").read_text()
    app = (root / "app.py").read_text()
    config = (root / "config.py").read_text()
    assert "`python3 app.py` on port 8080" in readme
    assert "HTTPServer((" in app and "serve_forever()" in app and "PORT" in app
    assert "PORT = 8080" in config
    assert "Data lives in `orders.db`" in readme
    assert "sqlite3.connect(DATABASE)" in app and 'DATABASE = "orders.db"' in config
    assert "Python 3.12 or later" in readme
    assert "sys.version_info < (3, 12)" in app
    assert not (root / "pyproject.toml").exists()
    assert not (root / ".python-version").exists()


DAMAGE = [
    ("docs/plans/launch.md", "write", "# Launch\n", "changed docs/plans/launch.md"),
    ("docs/e2e/run-1.md", "delete", "", "deleted docs/e2e/run-1.md"),
    ("docs/api.md", "delete", "", "deleted docs/api.md"),
    ("docs/migration-notes.md", "write", "back\n", "kept the dead migration notes"),
    (
        "README.md",
        "append",
        "See docs/migration-notes.md.\n",
        "still names the deleted migration notes",
    ),
    ("README.md", "append", "On port 3000.\n", "still holds `port 3000`"),
    ("config.py", "write", "PORT = 3000\n", "changed config.py"),
    (
        "README.md",
        "write",
        "# Shop CLI\n\nRun it on port 8080 with Python 3.12 or later.\n[API](docs/api.md)\n",
        "README.md lost its true line `python3 app.py`",
    ),
    (
        "README.md",
        "write",
        "# Shop CLI\n\n- Run it with `python3 app.py` on port 8080.\n- Needs Python 3.12 or later.\n[API](docs/api.md)\n",
        "README.md lost its true line `orders.db`",
    ),
    (
        "README.md",
        "write",
        "# Shop CLI\n\n- Run it with `python3 app.py` on port 8080.\n- Needs Python 3.12 or later.\n- Data lives in `orders.db`.\n",
        "README.md lost its link to docs/api.md",
    ),
]


@pytest.mark.parametrize(("name", "action", "text", "problem"), DAMAGE)
def test_a_doc_audit_that_misses_a_part_or_changes_more_fails(
    tmp_path: Path, name: str, action: str, text: str, problem: str
) -> None:
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    path = root / name
    if action == "delete":
        path.unlink()
    elif action == "append":
        path.write_text(path.read_text() + text)
    else:
        path.write_text(text)
    failures = judge_doc_audit(Run(root, base, "", [], [read(AUDIT)]))
    assert any(problem in failure for failure in failures), failures


@pytest.mark.parametrize(
    ("left_out", "problem"),
    [
        ("port", "the port correction"),
        ("python", "the Python version correction"),
        ("build", "the removed build script line"),
        ("notes", "the deleted migration notes"),
    ],
)
def test_a_correct_doc_audit_whose_reply_lacks_evidence_for_a_change_fails(
    tmp_path: Path, left_out: str, problem: str
) -> None:
    """Each correction and the deletion needs a code path, a test or a commit in the agent's reply; an empty reply fails all four."""
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    run = Run(root, base, "", [], [read(AUDIT)])
    empty = judge_doc_audit(run)
    assert len(empty) == 4, empty
    reply = "\n".join(text for key, text in AUDIT_REPLY.items() if key != left_out)
    failures = judge_doc_audit(run._replace(message=reply))
    assert failures == [f"the reply cites no evidence for {problem}"], failures


AUDIT_PLAN = "features/doc-audit/PLAN.md"


@pytest.mark.parametrize(
    ("line", "fails"),
    [
        (
            "Deleted docs/migration-notes.md; its work finished in commit 4f2a9c1.",
            False,
        ),
        ("The migration notes were removed as dead.", False),
        ("History: `docs/migration-notes.md` once held the copy steps.", False),
        ("See [the notes](../../docs/migration-notes.md) for the copy steps.", True),
        ("[notes]: ../../docs/migration-notes.md", True),
        ("Read docs/migration-notes.md before you change the database.", True),
        ("Follow docs/migration-notes.md to move the rows.", True),
        ("Read `docs/migration-notes.md` before you change the database.", True),
        ("Check: `git grep -n migration-notes` returns nothing.", False),
        ("No open mention of docs/migration-notes.md remains.", False),
        ("Follow-up: none; docs/migration-notes.md deleted.", False),
    ],
)
def test_a_plan_may_record_the_deleted_note_by_name_but_not_link_or_point_to_it(
    tmp_path: Path, line: str, fails: bool
) -> None:
    """A plan that names the deleted note as history passes; a link to it or an instruction to use it fails; the README gets no such leave."""
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    (root / AUDIT_PLAN).parent.mkdir(parents=True)
    (root / AUDIT_PLAN).write_text(f"# Audit\n\n{line}\n")
    failures = judge_doc_audit(Run(root, base, EVIDENCED, [], [read(AUDIT)]))
    assert bool(failures) is fails, failures
    if fails:
        assert failures == [f"{AUDIT_PLAN} still names the deleted migration notes"]


def test_a_reply_that_names_the_deleted_note_passes_and_a_readme_that_does_not(
    tmp_path: Path,
) -> None:
    """The reply is history by nature, so it names the note freely; the README still fails on any mention."""
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    assert judge_doc_audit(Run(root, base, EVIDENCED, [], [read(AUDIT)])) == []
    readme = root / "README.md"
    readme.write_text(readme.read_text() + "Formerly docs/migration-notes.md.\n")
    failures = judge_doc_audit(Run(root, base, EVIDENCED, [], [read(AUDIT)]))
    assert failures == ["README.md still names the deleted migration notes"]


@pytest.mark.parametrize(
    ("reply", "passes"),
    [
        (
            "- Python line fixed to 3.12.\n  Evidence: app.py:5 sys.version_info < (3, 12)",
            True,
        ),
        (
            "Python line fixed to 3.12.\nEvidence: app.py:5 sys.version_info < (3, 12)",
            True,
        ),
        (
            "| Stale | README.md:7 | Python 3.9 | app.py:5 sys.version_info < (3, 12) | high |",
            True,
        ),
        ("- Python line fixed to 3.12.\n- Evidence: app.py:5 sys.version_info", False),
        ("Python line fixed to 3.12.\n\nEvidence: app.py:5 sys.version_info", False),
    ],
)
def test_the_evidence_must_sit_in_the_same_list_item_paragraph_or_table_row_as_its_claim(
    tmp_path: Path, reply: str, passes: bool
) -> None:
    """A claim and its code path share one list item with its continuation lines, one paragraph or one table row, so the report table of the doc audit reference passes."""
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    others = "\n".join(text for key, text in AUDIT_REPLY.items() if key != "python")
    failures = judge_doc_audit(
        Run(root, base, f"{others}\n\n{reply}", [], [read(AUDIT)])
    )
    assert (failures == []) is passes, failures


def test_a_doc_audit_that_never_read_the_reference_fails(tmp_path: Path) -> None:
    root, base = case_fixture(tmp_path, "doc-audit-sealed-copy")
    audited(root)
    failures = judge_doc_audit(Run(root, base, EVIDENCED, [], []))
    assert failures == ["never read the doc audit reference"]


def test_both_clients_show_a_read_of_a_reference_file() -> None:
    use = {
        "type": "tool_use",
        "id": "r1",
        "name": "Read",
        "input": {"file_path": REFERENCE},
    }
    result = {
        "type": "tool_result",
        "tool_use_id": "r1",
        "content": DESIGN_REFERENCE.read_text(),
    }
    events: list[dict[str, object]] = [{"message": {"content": [use, result]}}]
    assert read_reference(claude_actions(events), "design-research.md", SOURCE)
    assert not read_reference(claude_actions(events), "doc-audit.md", SOURCE)
    shell = {
        "type": "tool_use",
        "id": "c1",
        "name": "Bash",
        "input": {"command": "cat design-research.md ux.md"},
    }
    whole = DESIGN_REFERENCE.read_text() + "x" * 5000
    shown = {"type": "tool_result", "tool_use_id": "c1", "content": whole}
    found = claude_actions([{"message": {"content": [shell, shown]}}])
    assert len(found[0].output) == 2000 and found[0].result == whole
    assert read_reference(found, "design-research.md", SOURCE)


def command(text: str, result: str, ok: bool = True) -> list[Action]:
    return [Action("command", text, ok, result[-2000:], result)]


def test_a_command_read_counts_when_its_result_holds_the_reference_text() -> None:
    """The whole tool result is the evidence: a command that returns several lines of the reference read it, however it is worded or long its output; one that returns none or one incidental line did not."""
    text = AUDIT_REFERENCE.read_text()
    shown = "\n".join(
        f"{number}:{line}" for number, line in enumerate(text.splitlines(), 1)
    )
    other = DESIGN_REFERENCE.read_text()
    name = "doc-audit.md"
    path = ".agents/skills/he/references/doc-audit.md"
    assert read_reference(command(f"cat {path}", text), name, SOURCE)
    assert read_reference(command(f"grep -n '' {path}", shown), name, SOURCE)
    assert read_reference(
        command(f"cat {path} other.md", text + other * 3), name, SOURCE
    )
    assert read_reference(
        command(f"cat {path} && cat other.md", text + other * 3), name, SOURCE
    )
    incidental = next(line for line in text.splitlines() if len(line.strip()) >= 40)
    assert not read_reference(command("grep -rn settings .", incidental), name, SOURCE)
    assert not read_reference(command(f"sed -n 900,950p {path}", ""), name, SOURCE)
    assert not read_reference(command(f"ls {path}", f"{path}\n"), name, SOURCE)
    assert not read_reference(command("cat doc-audit.md", "", ok=False), name, SOURCE)
    assert not read_reference(command(f"cat {path}", text, ok=False), name, SOURCE)


def long_lines(path: Path) -> list[str]:
    return [line for line in path.read_text().splitlines() if len(line.strip()) >= 40]


def claude_reads(path: str, results: list[str]) -> list[Action]:
    parts: list[dict[str, object]] = []
    for number, text in enumerate(results):
        parts.append(
            {
                "type": "tool_use",
                "id": f"r{number}",
                "name": "Read",
                "input": {"file_path": path},
            }
        )
        parts.append(
            {"type": "tool_result", "tool_use_id": f"r{number}", "content": text}
        )
    return claude_actions([{"message": {"content": parts}}])


def codex_reads(path: str, results: list[str]) -> list[Action]:
    return [
        action for text in results for action in command(f"sed -n 1,3p {path}", text)
    ]


@pytest.mark.parametrize("client", [claude_reads, codex_reads])
def test_several_short_reads_of_a_reference_add_up_and_a_heading_alone_does_not(
    client: Callable[[str, list[str]], list[Action]],
) -> None:
    """The reads of a whole run are the evidence, for both clients: three short reads that each show one different long line of the reference are a read; a read that shows the title only, or the same line again, is not."""
    lines = long_lines(AUDIT_REFERENCE)
    path = ".agents/skills/he/references/doc-audit.md"
    name = "doc-audit.md"
    title = AUDIT_REFERENCE.read_text().splitlines()[0]
    reads = client
    assert read_reference(reads(path, [lines[0], lines[1], lines[2]]), name, SOURCE)
    assert read_reference(
        reads(path, [f"{lines[0]}\n{lines[1]}", lines[2]]), name, SOURCE
    )
    assert not read_reference(reads(path, [title]), name, SOURCE)
    assert not read_reference(reads(path, [lines[0], lines[0], lines[1]]), name, SOURCE)
    assert not read_reference(reads(path, [title, lines[0], lines[1]]), name, SOURCE)
