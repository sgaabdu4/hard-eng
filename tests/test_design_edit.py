"""HE-UI-SOURCE: a change to the project DESIGN.md needs the person's yes in a plan of the branch."""

import json
from pathlib import Path

import pytest
import ui_whole
from comments import validate_suppressions
from conftest import commit, git, init, plan_document, plan_stage
from test_ui_quality import REAL_UX

POLICY: dict[str, object] = {
    "base": "main",
    "checks": ["hard-eng"],
    "ui_paths": ["src/**"],
    "ui_library": ["src/ui/*"],
    "ci_seconds": 180,
    "pre_push_seconds": 180,
    "delivery": [],
}
DESIGN = (
    '---\ncolors:\n  ink: "#2B3A55"\n  paper: "#FFFFFF"\n'
    "typography:\n  body:\n    fontFamily: Source Serif\n---\n\n"
    "# Design\n\n## Do's and Don'ts\n\nDo keep the page plain.\n"
)
PLAN = (
    "# Plan\n\n## Sources + coverage\n\nSources: the owner, read in full\n"
    "Reviewer: N/A — one source.\nDeliverables: None\n\n{row}\n"
)
YES = "- DESIGN.md serif face: Proposal — add a serif face; yes — user, chat of 11 December"
EDITS = {
    "a text line": DESIGN.replace("keep the page plain", "keep the page calm"),
    "a colour": DESIGN.replace("#2B3A55", "#2B3A56"),
    "a deleted line": DESIGN.replace("Do keep the page plain.\n", ""),
}


def project(tmp_path: Path, *, ui: bool = True, plan: str = "") -> Path:
    root = tmp_path / "repo"
    root.parent.mkdir(exist_ok=True)
    init(root)
    (root / "README.md").write_text("fixture\n")
    (root / "DESIGN.md").write_text(DESIGN)
    policy = POLICY if ui else POLICY | {"ui_paths": [], "ui_library": []}
    (root / "hard-eng.gates.json").write_text(json.dumps({"shipping": policy}))
    if plan:
        (root / "PLAN.md").write_text(plan)
    commit(root, "baseline")
    return root


def refused(root: Path, *, full: bool = False) -> str:
    with pytest.raises(ValueError, match="HE-UI-SOURCE") as error:
        validate_suppressions(root, "HEAD", full=full)
    return str(error.value)


@pytest.mark.parametrize("edit", list(EDITS), ids=list(EDITS))
def test_a_design_md_edit_with_no_recorded_yes_is_refused(
    tmp_path: Path, edit: str
) -> None:
    """HE-UI-SOURCE: any change to DESIGN.md, text included, fails and names both ways out."""
    root = project(tmp_path)
    (root / "DESIGN.md").write_text(EDITS[edit])
    message = refused(root)
    assert "DESIGN.md" in message
    assert "already holds" in message
    assert "record their yes" in message


@pytest.mark.parametrize("edit", ["a text line", "a colour"])
def test_the_design_md_refusal_names_dropping_the_edit_first(
    tmp_path: Path, edit: str
) -> None:
    """HE-UI-SOURCE: a prose or token edit is still refused, and the first way out is to leave DESIGN.md unchanged, so an agent does not ask the person for an optional line."""
    root = project(tmp_path)
    (root / "DESIGN.md").write_text(EDITS[edit])
    message = refused(root)
    ways = ["Drop the edit", "already holds", "record their yes"]
    assert all(way in message for way in ways)
    assert sorted(ways, key=message.index) == ways


@pytest.mark.parametrize(
    "row",
    [
        YES,
        "- Serif face: Proposal — add a serif face to DESIGN.md; yes — client (the owner), email of 12 December",
    ],
    ids=["item", "text"],
)
def test_a_proposal_row_with_a_yes_that_names_design_md_lets_the_edit_pass(
    tmp_path: Path, row: str
) -> None:
    """HE-UI-SOURCE: the recorded yes is a Proposal row of a plan changed in the branch that names DESIGN.md."""
    root = project(tmp_path)
    (root / "DESIGN.md").write_text(EDITS["a colour"])
    (root / "PLAN.md").write_text(PLAN.format(row=row))
    assert "DESIGN.md" in validate_suppressions(root, "HEAD")


@pytest.mark.parametrize(
    "row",
    [
        "- DESIGN.md serif face: Proposal — add a serif face",
        "- Serif face: Proposal — add a serif face; yes — user, chat of 11 December",
        "- DESIGN.md serif face: In scope — A serif face is added",
        "- DESIGN.md serif face: Proposal — add a serif face; yes — the agent, my own note",
        "- Screenshots: Proposal — add screenshots to the report; yes — user, PR reply under DESIGN.md",
    ],
    ids=["no-yes", "no-name", "in-scope", "no-person", "name-only-in-the-place"],
)
def test_a_row_that_is_not_a_recorded_yes_does_not_let_the_edit_pass(
    tmp_path: Path, row: str
) -> None:
    """HE-UI-SOURCE: a row with no yes, no DESIGN.md name, a status other than Proposal or a decider who is no person is refused."""
    root = project(tmp_path)
    (root / "DESIGN.md").write_text(EDITS["a colour"])
    (root / "PLAN.md").write_text(PLAN.format(row=row))
    assert "record their yes" in refused(root)


def test_a_yes_in_a_plan_that_the_branch_did_not_change_does_not_let_the_edit_pass(
    tmp_path: Path,
) -> None:
    """HE-UI-SOURCE: an old yes from an earlier branch records no answer for this change."""
    root = project(tmp_path, plan=PLAN.format(row=YES))
    (root / "DESIGN.md").write_text(EDITS["a colour"])
    assert "record their yes" in refused(root)


def test_a_project_whose_token_rules_do_not_read_design_md_is_not_refused(
    tmp_path: Path,
) -> None:
    """HE-UI-SOURCE: with no ui_paths the token rules read no DESIGN.md, and a change that leaves DESIGN.md alone is not judged by this rule."""
    root = project(tmp_path, ui=False)
    (root / "DESIGN.md").write_text(EDITS["a colour"])
    assert "DESIGN.md" in validate_suppressions(root, "HEAD")
    other = project(tmp_path / "other")
    (other / "README.md").write_text("changed\n")
    assert validate_suppressions(other, "HEAD") == {"README.md"}


def test_the_design_md_refusal_is_not_hidden_by_a_debt_record(
    tmp_path: Path,
) -> None:
    """HE-DEBT-SHRINK-ONLY: the debt record holds old whole-project lines of a rule, never a change to DESIGN.md."""
    root = project(tmp_path)
    gates: dict[str, object] = {}
    record = {
        "version": 1,
        "schedules": [{"total": 1, "prs": 0}],
        "gates": gates,
        "rules": {"HE-UI-SOURCE": {"src/a.tsx:N: a colour typed in the file": 1}},
    }
    (root / "hard-eng.debt.json").write_text(json.dumps(record))
    commit(root, "record")
    (root / "DESIGN.md").write_text(EDITS["a colour"])
    assert "record their yes" in refused(root, full=True)


def test_a_typed_colour_names_both_ways_out_in_the_quick_check(tmp_path: Path) -> None:
    """HE-UI-SOURCE: the quick check says to use a token, or to ask the person, instead of telling the agent to edit DESIGN.md."""
    root = project(tmp_path)
    (root / "src").mkdir()
    (root / "src/Card.tsx").write_text('const c = "bg-[#123456]";\n')
    message = refused(root)
    assert "record their yes" in message
    assert "Use a colour of the theme" in message


@pytest.mark.parametrize(
    "line",
    [
        'const c = "p-[13px]";\n',
        'const c = "bg-[#123456]";\n',
        'const c = "text-blue-500";\n',
    ],
    ids=["size", "colour", "palette"],
)
def test_a_value_in_no_token_names_both_ways_out(line: str) -> None:
    """HE-UI-SOURCE: a typed size or colour and a default palette colour say the same in the whole-project check."""
    whole = ui_whole.file_findings("src/Card.tsx", line, [], set(), set())
    assert whole
    assert all("record their yes" in item for item in whole)
    assert all("token of the design source" in item for item in whole)


def test_a_follow_up_design_md_edit_is_covered_by_the_yes_of_the_branch(
    tmp_path: Path,
) -> None:
    """HE-UI-SOURCE: a push judges the range since the last push, so the plan that holds the yes is read over the whole branch."""
    root = project(tmp_path)
    git(root, "branch", "-M", "main")
    git(root, "switch", "-c", "task")
    (root / "DESIGN.md").write_text(EDITS["a colour"])
    (root / "PLAN.md").write_text(PLAN.format(row=YES))
    commit(root, "first edit")
    (root / "DESIGN.md").write_text(EDITS["a text line"])
    assert "DESIGN.md" in validate_suppressions(root, "HEAD")


def test_a_quoted_proposal_in_an_in_scope_row_is_not_a_yes(tmp_path: Path) -> None:
    """HE-UI-SOURCE: the status of a row is the first one, so a plan that quotes a Proposal example records no yes."""
    root = project(tmp_path)
    (root / "DESIGN.md").write_text(EDITS["a colour"])
    row = "- Training notes: In scope — A DESIGN.md example reads `x: Proposal — a; yes — user, chat`"
    (root / "PLAN.md").write_text(PLAN.format(row=row))
    assert "record their yes" in refused(root)


SOURCES = {
    "single-request": "Sources: N/A — the request is the only source.\n",
    "sources": (
        "Sources: the owner, read in full\nReviewer: N/A — one small source.\n"
        "Deliverables: None\n\n"
        "- Serif: In scope — Observe the configured command exit\n"
    ),
}


@pytest.mark.parametrize("sources", list(SOURCES))
def test_the_printed_step_followed_word_for_word_passes_the_plan_check(
    tmp_path: Path, sources: str
) -> None:
    """HE-UI-SOURCE: the line that the refusal prints, with the day filled in, goes into the full section, passes the plan check and records the yes."""
    root = project(tmp_path / "app")
    (root / "DESIGN.md").write_text(EDITS["a colour"])
    message = refused(root)
    assert "A ux_reference section that is `N/A` must first become" in message
    line = message.split("`Decision: ")[1].split("`")[0]
    line = "Decision: " + line.replace("<YYYY-MM-DD>", "2026-12-22")
    none = "N/A — fixture commands have no visual interface.\n"
    text = plan_document().replace(none, f"{REAL_UX}\n{line}\n")
    text = text.replace(SOURCES["single-request"], SOURCES[sources])
    assert plan_stage(tmp_path, text) == "Complete"
    (root / "PLAN.md").write_text(text)
    assert "DESIGN.md" in validate_suppressions(root, "HEAD")


@pytest.mark.parametrize(
    "place",
    [
        "<place of the answer>",
        "TBD",
        "TODO",
        "pending",
        "awaiting the reply of the owner",
        "chat of <date>",
        "<https://github.com/o/r/issues/5> of <date>",
        "<https://github.com/o/r/issues/TBD>",
        "<https://TODO>",
    ],
    ids=[
        "placeholder",
        "tbd",
        "todo",
        "pending",
        "awaiting",
        "half-filled",
        "link-and-placeholder",
        "tbd-in-a-link",
        "todo-as-a-link",
    ],
)
def test_a_row_with_no_real_place_is_not_a_yes(tmp_path: Path, place: str) -> None:
    """HE-UI-SOURCE: a yes with a placeholder or a pending word as its place is no answer of a person."""
    root = project(tmp_path)
    (root / "DESIGN.md").write_text(EDITS["a colour"])
    row = f"- DESIGN.md serif face: Proposal — add a serif face; yes — user, {place}"
    (root / "PLAN.md").write_text(PLAN.format(row=row))
    assert "record their yes" in refused(root)


@pytest.mark.parametrize(
    "place",
    [
        "<https://github.com/o/r/issues/5#issuecomment-1>",
        "comment <http://example.com/thread> of 11 December",
        "<https://example.com/todos/tbdx/5>",
    ],
    ids=["https", "http", "longer-words"],
)
def test_a_link_in_angle_brackets_is_a_real_place(tmp_path: Path, place: str) -> None:
    """HE-UI-SOURCE: Markdown writes a link in angle brackets, which is no placeholder."""
    root = project(tmp_path)
    (root / "DESIGN.md").write_text(EDITS["a colour"])
    row = f"- DESIGN.md serif face: Proposal — add a serif face; yes — user, {place}"
    (root / "PLAN.md").write_text(PLAN.format(row=row))
    assert "DESIGN.md" in validate_suppressions(root, "HEAD")


CLOSED = (
    'Decision: change "DESIGN.md" — asked "Change DESIGN.md?", '
    'the owner said "yes" 2026-12-22'
)


def stated(status: str, row: str = "", line: str = "") -> str:
    return (
        PLAN.replace("# Plan\n", f"# Plan\n\nStatus: {status}\n").format(row=row)
        + f"\n## ux_reference\n\n{line}\n"
    )


@pytest.mark.parametrize(
    "yes", [{"row": YES}, {"line": CLOSED}], ids=["row", "closed-form"]
)
def test_a_yes_in_a_draft_plan_that_rides_along_is_not_a_yes(
    tmp_path: Path, yes: dict[str, str]
) -> None:
    """HE-UI-SOURCE: the plan check does not judge a Draft beside the plan of the branch, so its yes records nothing."""
    root = project(tmp_path)
    (root / "DESIGN.md").write_text(EDITS["a colour"])
    (root / "PLAN.md").write_text(stated("Ready"))
    (root / "features/later").mkdir(parents=True)
    (root / "features/later/PLAN.md").write_text(stated("Draft", **yes))
    assert "record their yes" in refused(root)


@pytest.mark.parametrize(
    "line",
    [
        CLOSED.replace("Change DESIGN.md?", "Change the colours?"),
        CLOSED.replace('said "yes"', 'said "no"'),
        CLOSED.replace("Decision: change", "Decision: add"),
        CLOSED.replace('"DESIGN.md" —', '"UI-LIBRARY.md" —'),
        CLOSED.replace("2026-12-22", "<YYYY-MM-DD>"),
        CLOSED,
    ],
    ids=["question", "answer", "verb", "name", "no-day", "closed-form"],
)
def test_only_the_closed_form_is_a_yes_for_design_md(tmp_path: Path, line: str) -> None:
    """HE-UI-SOURCE: the one closed line records the yes, also with no coverage row."""
    root = project(tmp_path)
    (root / "DESIGN.md").write_text(EDITS["a colour"])
    (root / "PLAN.md").write_text(stated("Ready", line=line))
    if line == CLOSED:
        assert "DESIGN.md" in validate_suppressions(root, "HEAD")
    else:
        assert "record their yes" in refused(root)


def test_a_yes_in_the_only_draft_plan_of_the_branch_counts(tmp_path: Path) -> None:
    """HE-UI-SOURCE: with only Drafts the branch cannot ship, so a later stage judges the plan."""
    root = project(tmp_path)
    (root / "DESIGN.md").write_text(EDITS["a colour"])
    (root / "PLAN.md").write_text(stated("Draft", line=CLOSED))
    assert "DESIGN.md" in validate_suppressions(root, "HEAD")
