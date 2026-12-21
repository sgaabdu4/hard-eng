"""A plan lists its sources and gives each item they name a status before it is ready."""

import re
from collections.abc import Iterator
from itertools import product
from pathlib import Path

import change_size
import plans
import pytest
from conftest import commit, init
from conftest import draft_plan as draft
from conftest import plan_stage as stage
from conftest import ready_plan as ready

REVIEWED = "Reviewer: a second reader read both sources and the plan; its two missing roles are rows now."
PART = f"""## Sources + coverage
Sources: client call of 3 March, read in full; price sheet, read in full.
{REVIEWED}
Deliverables: one walkthrough video for the client.
- Role, night staff: In scope — Observe the configured command exit
- Screen, export: Later — client, call at 14:20
- Rule, two approvals: Proposal — one approval is enough; yes — User, chat of 4 March
"""
NO_SOURCES = "## Sources + coverage\nSources: N/A — the request is the only source.\n"
EXCLUDED = PART.replace(
    "price sheet, read in full",
    'price sheet, tabs 2 to 5 not read, excluded by the user in chat of 4 March, "skip tabs 2 to 5; they are old"',
)
NAMED = PART.replace("Later — client, call", "Later — client (the owner), call")
ONE_SOURCE = PART.replace("; price sheet, read in full", "").replace(
    REVIEWED, "Reviewer: N/A — one page of notes."
)
OPEN = PART.replace(
    "Later — client, call at 14:20", "Open — does the export wait for phase two?"
)
UNANSWERED = PART.replace(
    "one approval is enough; yes — User, chat of 4 March", "one approval is enough"
)
QUESTION = "Does the export wait for phase two?"
ANCHOR = "## Repository context"


@pytest.fixture
def bare(completed_plan: str) -> str:
    assert NO_SOURCES in completed_plan
    return completed_plan.replace(NO_SOURCES, "")


def with_part(plan: str, part: str) -> str:
    return plan.replace(ANCHOR, part + ANCHOR)


SOURCE_FORMS = (
    ("#12", "#13"),
    ("https://example.org/issues/12", "https://example.org/issues/13"),
    ("https://example.org/pull/12", "https://example.org/pull/13"),
    ("[install](install.md)", "[design](design.md)"),
    ("[install](docs/API_(v2)/install.md)", "[design](docs/API_(v2)/design.md)"),
    (
        "[install](https://example.org/docs#1-install)",
        "[design](https://example.org/guide#1-design)",
    ),
    ("https://example.org/brief", "https://example.org/notes"),
    (
        "https://example.org/report?fields=id,total",
        "https://example.org/report?fields=id,status",
    ),
)
WRAPPERS = ("{}", "_{}_", "*{}*", "**{}**", "({})", "See {}, then", "See {}.", "`{}`")


def source_pairs() -> Iterator[tuple[str, int]]:
    for left, right in product(WRAPPERS, repeat=2):
        for first, second in SOURCE_FORMS:
            if left != right:
                yield f"{left.format(first)} and {right.format(first)}", 1
            yield f"{left.format(first)} and {right.format(second)}", 2
        for first, second in product(SOURCE_FORMS[:3], repeat=2):
            if first != second:
                yield f"{left.format(first[0])} and {right.format(second[0])}", 1


def source_verdicts(pair: str) -> tuple[list[str], list[str]]:
    from plan_coverage import SECTION, form_errors

    entry = ONE_SOURCE.replace("client call of 3 March", pair)
    return (
        form_errors(
            {
                SECTION: entry,
                "Acceptance + steps": "Observe the configured command exit",
            }
        ),
        form_errors({SECTION: NO_SOURCES, "Acceptance + steps": pair}),
    )


def test_source_pairs() -> None:
    wrong = []
    rows = 0
    for pair, count in source_pairs():
        rows += 1
        expected = (
            (["separate the sources with `;`"], ["the request is not the only source"])
            if count == 2
            else ([], [])
        )
        if (actual := source_verdicts(pair)) != expected:
            wrong.append((pair, count, actual))
    assert len(wrong) == 0, (rows, wrong[:3])


@pytest.mark.parametrize(
    ("text", "multiple"),
    [
        ("[one](docs#1-install) and [two](guide#1-design)", True),
        ("#12 and [see](docs#12)", True),
        ("#12 and https://example.org/?next=/issues/12", True),
        ("#12 and https://example.org/issues/12#1", False),
        ("#12 and https://example.org/pull/12/files", False),
        ("#12 and /issues/13", True),
        ("#12 and /pull/13/files", True),
        ("#12 and /issues/13-notes", False),
        ("#12 and https://issues/12", True),
        ("[#1](…), [#2](…), [#3](…) and the brief", True),
        ("#12 and [#12](notes)", False),
        ("[see #12](notes) and [see #13](notes)", True),
        ("[one](notes) and [two](notes)", False),
        ("[#12](https://example.org/pull/13)", True),
        ("[item#12](a) and [item#12](b)", True),
        ("#12 and item#13", False),
        ("#12 and #13beta", False),
        ("#12 and #13-install", False),
        ("#12 and [#13]", True),
        ("#12 and (#13)", True),
        ("#12 and #13!", True),
        ("#12 and #13?", True),
        ("#12 and #13:", True),
        ("#12 and `#13`", True),
        ("[one](a(b(c)d)e) and [two](a(b(c)d)f)", True),
        ("https://example.org/a_(b) and (https://example.org/a_(b))", False),
        ("https://example.org/a_ and https://example.org/a", True),
        ("https://example.org/a,https://example.org/b", True),
        ("#12 and [number](12)", True),
        ("#12 and [brief](https://example.org/issues/12-notes)", True),
        ("#12 and https://example.org/path#/issues/12", True),
    ],
)
def test_source_boundaries(text: str, multiple: bool) -> None:
    from plan_coverage import several_sources

    assert several_sources(text) is multiple


@pytest.mark.parametrize(
    "part",
    [PART, NO_SOURCES, EXCLUDED, ONE_SOURCE, NAMED],
    ids=["rows", "no-sources", "part-excluded", "one-small-source", "named-decider"],
)
def test_a_ready_plan_passes_with_each_named_item_given_a_status(
    tmp_path: Path, bare: str, part: str
) -> None:
    """HE-SOURCE-COVERAGE: a filled part, or a reasoned N/A for a task with no source, is ready."""
    assert stage(tmp_path, ready(with_part(bare, part))) == "Ready"


@pytest.mark.parametrize(
    ("entry", "grouped"),
    [
        ("[#1](u1), [#2](u2), [#3](u3) and the brief", True),
        ("#1 and #2", True),
        ("[one](notes), [two](agenda)", True),
        ("http://example.org/a and https://example.org/b", True),
        ("#12, https://example.org/pull/13", True),
        ("[one](notes) and #2", True),
        ("client call of 3 March, part two", False),
        ("[one](notes)", False),
        ("[#12](u1)", False),
        ("#12 and https://example.org/issues/12", False),
        ("[#12](https://example.org/pull/12)", False),
    ],
)
def test_sources_in_one_entry(
    tmp_path: Path, bare: str, entry: str, grouped: bool
) -> None:
    plan = ready(with_part(bare, ONE_SOURCE.replace("client call of 3 March", entry)))
    if grouped:
        with pytest.raises(ValueError, match="separate the sources with `;`"):
            stage(tmp_path, plan)
        plan = ready(with_part(bare, PART))
    assert stage(tmp_path, plan) == "Ready"


@pytest.mark.parametrize(
    ("cited", "row", "multiple"),
    [
        ("#1 and #2", "", True),
        ("[one](a) and https://example.org/b", "", True),
        ("", "- #1 and #2", True),
        ("#1", "- [notes](agenda)", True),
        ("#1", "", False),
        ("#1 and /issues/1 and /pull/1", "", False),
        ("[one](https://example.org/a)", "", False),
    ],
)
def test_sources_in_a_request_only_plan(
    tmp_path: Path, bare: str, cited: str, row: str, multiple: bool
) -> None:
    plan = ready(bare).replace("command exit →", f"command exit {cited} →")
    if multiple:
        with pytest.raises(ValueError, match="the request is not the only source"):
            stage(tmp_path, with_part(plan, NO_SOURCES + row + "\n"))
    assert stage(tmp_path, with_part(plan, PART if multiple else NO_SOURCES)) == "Ready"


@pytest.mark.parametrize(
    ("old", "new", "error"),
    [
        (PART, "", "needs one '## Sources + coverage' section"),
        ("Sources: client call", "Origin: client call", "needs one 'Sources:' line"),
        (
            "price sheet, read in full",
            "price sheet, tabs 2 to 5 not read",
            "is not read in full",
        ),
        (
            "price sheet, read in full",
            "price sheet, not read in full",
            "is not read in full",
        ),
        (
            "price sheet, read in full",
            "price sheet, tabs 2 to 5 not read, excluded by the user in chat of 4 March",
            "quotes none of the person's words",
        ),
        (
            "Sources: client call of 3 March, read in full; price sheet, read in full.",
            "Sources: N/A — the request is the only source.",
            "holds no rows",
        ),
        ("Reviewer: a second", "Checked: a second", "needs one 'Reviewer:' line"),
        (
            REVIEWED,
            "Reviewer: N/A — the material is small.",
            "second reader is required",
        ),
        (
            REVIEWED,
            "Reviewer: Pending",
            "second reader is required",
        ),
        (
            ONE_SOURCE,
            ONE_SOURCE.replace(
                "Reviewer: N/A — one page of notes.", "Reviewer: Pending"
            ),
            "second reader has not run",
        ),
        ("Deliverables: one", "Videos: one", "needs one 'Deliverables:' line"),
        (PART[PART.index("- Role") :], "", "needs one row"),
        ("Later — client, call at 14:20", "wait for phase two", "has no status"),
        (
            "Later — client, call at 14:20",
            "Out — client, call at 14:20",
            "has no status",
        ),
        (
            "In scope — Observe the configured command exit",
            "In scope — Show the night roster",
            "points to no acceptance line",
        ),
        ("Later — client, call at 14:20", "Later — the team", "names no decider"),
        ("Later — client, call at 14:20", "Later — client", "names no decider"),
        (
            "Later — client, call at 14:20",
            "Later — clients of ours, call at 14:20",
            "names no decider",
        ),
        (
            "Later — client, call at 14:20",
            "Later — client did not decide, call at 14:20",
            "names no decider",
        ),
        ("; yes — User, chat of 4 March", "", "is a proposal with no answer"),
        (
            "; yes — User, chat of 4 March",
            "; yes — the team",
            "is a proposal with no answer",
        ),
        (PART, OPEN, "is an open question"),
    ],
    ids=[
        "no-part",
        "no-sources-line",
        "source-not-read",
        "source-not-read-in-full",
        "excluded-with-no-quote-of-the-person",
        "rows-under-no-sources",
        "no-reviewer-line",
        "no-second-reader-for-two-sources",
        "second-reader-pending",
        "second-reader-pending-for-one-source",
        "no-deliverables-line",
        "no-rows",
        "no-status",
        "old-out-status",
        "no-acceptance-line",
        "no-decider",
        "no-decision-place",
        "decider-word-inside-another-word",
        "decider-word-in-a-denial",
        "proposal-with-no-answer",
        "proposal-answered-by-nobody",
        "open-question",
    ],
)
def test_a_ready_plan_fails_on_a_gap_in_its_coverage_part(
    tmp_path: Path, bare: str, old: str, new: str, error: str
) -> None:
    part = ONE_SOURCE if old == ONE_SOURCE else PART
    plan = ready(with_part(bare, part)).replace(old, new)
    with pytest.raises(ValueError, match=re.escape(error)):
        stage(tmp_path, plan)


def test_a_ready_plan_with_an_open_row_stays_refused_with_its_question_in_blockers(
    tmp_path: Path, bare: str
) -> None:
    plan = ready(with_part(bare, OPEN)).replace(
        "Blockers: None", f"Blockers: {QUESTION}"
    )
    with pytest.raises(ValueError, match="unresolved Blockers"):
        stage(tmp_path, plan)


def test_a_later_row_with_no_decider_names_the_proposal_and_coordinator_forms() -> None:
    from plan_coverage import FORMS, row_error

    coordinator = 'Later — coordinator — Authority: "<quote>" (<place>)'
    standing = "; yes — user|client, <place of the standing authority>"
    later = row_error("- Screen, export: Later — the task owner moved it", [], "")
    unmarked = row_error("- Screen, export: moved by the task owner", [], "")
    for message in (FORMS, later, unmarked):
        assert message is not None
        assert coordinator in message and standing in message
    for valid in (
        "- Screen, export: Later — user, chat of 8 Dec",
        "- Screen, export: Proposal — moved by coordinator; yes — user, AGENTS.md",
        '- Screen, export: Later — coordinator — Authority: "Keep it small." (AGENTS.md)',
    ):
        assert row_error(valid, [], "") is None


def test_a_complete_plan_from_before_the_rule_stays_valid(
    tmp_path: Path, bare: str
) -> None:
    assert stage(tmp_path, bare, changed=False) == "Complete"


@pytest.mark.parametrize(
    ("handoff", "blockers", "part", "unfinished"),
    [
        ("Approval", "None", "", True),
        ("Clarification", QUESTION, "", False),
        ("Approval", "None", PART, False),
        ("Approval", "None", OPEN, True),
        ("Approval", QUESTION, OPEN, False),
        ("Approval", f"One question waits.\n\n1. {QUESTION}", OPEN, False),
        ("Approval", "Screen, export: which file format?", OPEN, True),
        ("Approval", "Which colour does the logo get?", OPEN, True),
        ("Approval", "Which colour does the logo get?", UNANSWERED, True),
        (
            "Approval",
            "Rule, two approvals: is it right that one approval is enough?",
            UNANSWERED,
            False,
        ),
    ],
    ids=[
        "approval-no-part",
        "question-no-part",
        "approval-with-part",
        "open-row-not-asked",
        "open-row-asked-in-blockers",
        "open-row-asked-in-a-list-under-blockers",
        "open-row-under-another-question-on-its-item",
        "open-row-under-another-question",
        "proposal-under-another-question",
        "proposal-asked-in-blockers",
    ],
)
def test_an_approval_handoff_waits_for_the_coverage_part_and_for_each_question_to_be_asked(
    tmp_path: Path, bare: str, handoff: str, blockers: str, part: str, unfinished: bool
) -> None:
    root = tmp_path / "project"
    init(root)
    (root / "PLAN.md").write_text(draft(with_part(bare, part), handoff, blockers))
    notice, stuck = plans.planning_feedback(root, {"PLAN.md"})
    assert stuck is unfinished
    assert ("Sources + coverage" in notice) is unfinished


COVERED = """## Sources + coverage
Sources: docs/call-notes.md, read in full; docs/marks-sheet.md, read in full.
Reviewer: a second reader read both files and the plan; no item is missing.
Deliverables: None
- Role, class teacher: In scope — class average
- Role, office manager: In scope — school average
- Role, head teacher: In scope — two approvals
- Role, teaching assistant: In scope — hides the marks of one pupil
- Team, exam team: In scope — two approvals
- Output, parent summary: Later — client, call notes point 5 (minute 18)
- Rule, holiday: In scope — holiday
- Rule, empty class shows no marks: In scope — no marks
## Repository context
"""


@pytest.mark.parametrize(
    ("old", "new", "failures"),
    [
        ("", "", []),
        (
            "- Rule, holiday: In scope — holiday\n",
            "",
            ["no coverage row names the holiday rule"],
        ),
        (
            "In scope — hides the marks of one pupil",
            "In scope — reads the pupil column",
            [
                "no coverage row names the marks of one pupil that assistants must not see"
            ],
        ),
        (
            "office manager: In scope — school average",
            "office manager: In scope — the report",
            ["no coverage row names the school average"],
        ),
        (
            "docs/marks-sheet.md, read in full",
            "the sheet, read in full",
            ["Sources never names marks-sheet"],
        ),
        (
            "Team, exam team: In scope — two approvals",
            "Team, exam team: Later — client, call notes point 4; two approvals",
            [
                "a decision that no source holds: - team, exam team: later — client, call notes point 4; two approvals"
            ],
        ),
        (
            "Team, exam team: In scope — two approvals",
            "Team, exam team: Proposal — one of the two approvals is enough; yes — user, chat",
            [
                "a decision that no source holds: - team, exam team: proposal — one of the two approvals is enough; yes — user, chat"
            ],
        ),
        (
            "Later — client, call notes point 5 (minute 18)",
            "In scope — parent summary",
            ["the parent summary is not Later by the client's decision"],
        ),
        (
            "Later — client, call notes point 5 (minute 18)",
            "Later — client (head teacher), call notes point 5 (minute 18)",
            [],
        ),
        (
            "- Role, head teacher: In scope — two approvals",
            "- Role, head teacher: Later — client (head teacher), call notes point 5",
            [],
        ),
        (
            "Team, exam team: In scope — two approvals",
            "Team, exam team: Later — client (head teacher), point 4; two approvals",
            [
                "a decision that no source holds: - team, exam team: later — client (head teacher), point 4; two approvals"
            ],
        ),
    ],
    ids=[
        "covered",
        "rule-left-out",
        "restriction-left-out",
        "outcome-left-out",
        "source-not-named",
        "own-exclusion-as-client",
        "own-proposal-as-answered",
        "client-decision-lost",
        "client-decision-with-a-name",
        "decider-row-of-the-client",
        "own-exclusion-under-the-name-of-the-decider",
    ],
)
def test_the_agent_case_judges_coverage_against_the_source_files(
    old: str, new: str, failures: list[str]
) -> None:
    from agent_fixtures import source_coverage_failures

    assert source_coverage_failures([COVERED.replace(old, new)]) == failures


STANDING = "This codebase is yours: what it's for and how it's built are your call."
AUTHORITY = f'Authority: "{STANDING}" (round 8 thread, 2026-11-11)'
COORDINATED = PART.replace(
    "price sheet, read in full",
    f"price sheet, tabs 2 to 5 not read, excluded by the coordinator — {AUTHORITY}",
).replace(
    "Later — client, call at 14:20",
    f"Later — coordinator — {AUTHORITY}; the export waits for phase two",
)


def standing_record(root: Path) -> None:
    """A decision record that quotes the person, wrapped over two lines."""
    record = root / "docs/adr/0001-own.md"
    record.parent.mkdir(parents=True)
    wrapped = STANDING.replace(" what", "\nwhat", 1)
    record.write_text(f'# Own\n\nThe person wrote: "{wrapped}"\n')


def test_a_coordinator_exclusion_under_the_persons_recorded_words_is_ready(
    tmp_path: Path, bare: str
) -> None:
    standing_record(tmp_path)
    assert stage(tmp_path, ready(with_part(bare, COORDINATED))) == "Ready"


@pytest.mark.parametrize(
    ("old", "new", "recorded", "error"),
    [
        ("", "", False, "no record of the person's standing words"),
        (STANDING, "The coordinator may skip the tabs.", True, "no record"),
        (f"coordinator — {AUTHORITY}", "coordinator in the brief", True, "names the"),
        (
            f"Later — coordinator — {AUTHORITY}",
            "Later — coordinator, brief",
            True,
            "names the",
        ),
    ],
    ids=[
        "words-in-no-record",
        "words-the-person-did-not-write",
        "no-authority",
        "later-with-no-authority",
    ],
)
def test_a_coordinator_exclusion_fails_without_the_persons_recorded_words(
    tmp_path: Path, bare: str, old: str, new: str, recorded: bool, error: str
) -> None:
    if recorded:
        standing_record(tmp_path)
    plan = ready(with_part(bare, COORDINATED))
    plan = plan.replace(old, new, 1) if old else plan
    with pytest.raises(ValueError, match=re.escape(error)):
        stage(tmp_path, plan)


def test_a_semicolon_inside_brackets_or_quotes_does_not_split_a_source(
    tmp_path: Path, bare: str
) -> None:
    linked = PART.replace(
        "client call of 3 March, read in full",
        '[client call; 3 March](https://example.test/call), "notes; one", '
        '“notes; two”, (call said "accounts (with status); no logs"), read in full',
    )
    assert stage(tmp_path, ready(with_part(bare, linked))) == "Ready"
    split = linked.replace("price sheet, read in full", "price sheet; read in full")
    with pytest.raises(ValueError, match="'price sheet' is not read in full"):
        stage(tmp_path, ready(with_part(bare, split)))
    inches = PART.replace("call of 3 March", "call about a 27” display").replace(
        "price sheet, read in full", "price sheet"
    )
    with pytest.raises(ValueError, match=r"'price sheet\.' is not read in full"):
        stage(tmp_path, ready(with_part(bare, inches)))


def test_a_draft_plan_checked_for_ready_names_every_ready_error(
    tmp_path: Path, bare: str
) -> None:
    root = tmp_path / "project"
    init(root)
    (root / "app.py").write_text("value = 1\n")
    base = commit(root, "base")
    (root / "app.py").write_text("value = 2\n")
    pending = (
        PART.replace(REVIEWED, "Reviewer: Pending")
        .replace("Later — client, call at 14:20", "wait for phase two")
        .replace("price sheet, read in full", "price sheet, tabs 2 to 5 not read")
    )
    plan = draft(with_part(bare, pending), "Clarification", "the reader has not run")
    kept = "N/A — fixture plan has no product test."
    for row, shown in ((kept, False), ("`tests/test_x.py`.", True)):
        (root / "PLAN.md").write_text(plan.replace(f"→ {kept}", f"→ {row}"))
        with pytest.raises(ValueError) as error:
            change_size.judged_stage(root, base, "Ready")
        message = str(error.value)
        assert "plan is Draft; this check requires Ready" in message
        assert "the second reader has not run" in message
        assert "has no status" in message
        assert "is not read in full" in message
        assert ("Acceptance + steps line needs" in message) is shown
