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


ENTRY = "an entry names one source one time; give each source its own entry"
ISSUES = "the request is not the only source"
DOCUMENT = "a linked document is a source; name it on the `Sources:` line"
LINK_REPAIR = "write each link on one line as `[label](target)`, with no title"
ESCAPED_TITLE = r'[Spec](docs/spec.md "Use \"Save as\"")'
WRAPPED_LABEL = "See [Design\n  brief](docs/brief.md)."
UNREADABLE = (
    ESCAPED_TITLE,
    WRAPPED_LABEL,
    "See [Issue\n  tracker](https://example.org/issues/12).",
    "`](`",
    f"[brief](brief.md) and {ESCAPED_TITLE}",
    f"{ESCAPED_TITLE} and [brief](brief.md)",
)
ISSUE_FORMS = (
    "#{}",
    "/issues/{}",
    "/pull/{}",
    "https://example.org/issues/{}",
    "https://example.org/pull/{}",
    "[bug](https://example.org/issues/{})",
)
DOCUMENT_FORMS = (
    "[spec](docs/spec.md)",
    "https://example.org/brief",
    "[notes](docs/issues/12.md)",
    "docs/issues/12.md",
    "https://example.org/pull/12.5",
)
WRAPPERS = ("{}", "_{}_", "*{}*", "**{}**", "`{}`", "({})", "{},", "{}.", "**{}.**")
PROSE_WRAPS = (
    "(see {})",
    "(see {}).",
    "({})",
    "<{}>",
    "[{}]",
    "*{}*",
    "_{}_",
    '"{}"',
    "'{}'",
    *("{}" + mark for mark in ".,;:!?"),
)


def dressings(form: str) -> Iterator[tuple[str, bool]]:
    for wrapper in WRAPPERS:
        yield wrapper.format(form), False
    label, _, path = form.partition("](")
    target = path.removesuffix(")") or form
    if form.startswith("#"):
        target = f"/issues/{form[1:]}"
    name = label[1:] if path else form
    yield f'[{name}]({target} "Report")', False
    yield f"[{name}](<{target}>)", False
    yield f"[{name} [draft]]({target})", False
    for suffix in ("?fields=id,total", "?filter[team]=alpha", "#1-design"):
        if path or form.startswith("#"):
            yield f"[{name}]({target}{suffix})", False
        else:
            yield form + suffix, form.startswith("/")
    yield f"[{name}](docs/API_(v2)/{target})", False


def unreadable_cases() -> Iterator[tuple[str, bool]]:
    for text, wrapper in product(UNREADABLE, WRAPPERS):
        yield wrapper.format(text), True


def entry_cases() -> Iterator[tuple[str, bool]]:
    yield from unreadable_cases()
    yield "client call, part two", False
    for form in (*ISSUE_FORMS, *DOCUMENT_FORMS):
        for first, _ in dressings(form.format(12)):
            yield first, False
            yield f"{first} {first}", True
            for separator, second in product(
                (" ", " and ", ", "), (*ISSUE_FORMS, *DOCUMENT_FORMS)
            ):
                yield first + separator + second.format(12), True
            for second in (
                "https://example.org/issues/12",
                "[spec](notes)",
                "https://example.org/brief",
            ):
                yield first + "," + second, True


def issue_cases() -> Iterator[tuple[str, bool]]:
    yield "plain acceptance", False
    for form in ISSUE_FORMS:
        for first, bare_suffix in dressings(form.format(12)):
            yield first, bare_suffix
            for other in ISSUE_FORMS:
                if form != other:
                    yield f"{first} and {other.format(12)}", bare_suffix
                yield f"{first} and {other.format(13)}", True


def request_cases() -> Iterator[tuple[str, bool]]:
    yield from unreadable_cases()
    documents = [item for form in DOCUMENT_FORMS for item, _ in dressings(form)]
    for document in documents:
        yield document, True
    for index, (text, different) in enumerate(issue_cases()):
        yield text, different
        yield f"{text} and {documents[index % len(documents)]}", True


def source_errors(text: str, request: bool) -> list[str]:
    from plan_coverage import SECTION, form_errors

    entry = ONE_SOURCE.replace(
        "client call of 3 March, read in full.", f"read in full, {text}"
    )
    return form_errors(
        {
            SECTION: NO_SOURCES if request else entry,
            "Acceptance + steps": text
            if request
            else "Observe the configured command exit",
        }
    )


@pytest.mark.parametrize("request_only", [False, True])
@pytest.mark.parametrize("wrapper", PROSE_WRAPS)
@pytest.mark.parametrize(
    "citation",
    (
        "https://example.org/issues/12",
        "https://example.org/brief",
        "/issues/12",
        "/pull/12",
        "#12",
    ),
)
def test_marks_around_a_citation(
    citation: str, wrapper: str, request_only: bool
) -> None:
    wrapped = wrapper.format(citation)
    for prefix in ("", "#13 and "):
        assert source_errors(prefix + wrapped, request_only) == source_errors(
            prefix + citation, request_only
        )


def test_marks_never_hide_an_unreadable_link() -> None:
    for wrapper, request_only in product(PROSE_WRAPS, (False, True)):
        errors = source_errors(wrapper.format("]("), request_only)
        assert any(LINK_REPAIR in error for error in errors)


def test_bare_url_keeps_balanced_parentheses(monkeypatch: pytest.MonkeyPatch) -> None:
    import plan_coverage

    targets: list[str] = []
    original = plan_coverage.cite_target

    def record(target: str, found: list[int | None]) -> None:
        targets.append(target)
        original(target, found)

    monkeypatch.setattr(plan_coverage, "cite_target", record)
    path = "example.org/docs_(v2_(draft))"
    for wrapper in PROSE_WRAPS:
        assert source_errors(wrapper.format(f"https://{path}"), True) == [DOCUMENT]
    assert targets == [path] * len(PROSE_WRAPS)


@pytest.mark.parametrize("request_only", [False, True])
def test_source_pairs(request_only: bool) -> None:
    cases = request_cases() if request_only else entry_cases()
    wrong = [
        (text, refuse)
        for text, refuse in cases
        if bool(source_errors(text, request_only)) != refuse
    ]
    assert len(wrong) == 0, wrong[:3]


@pytest.mark.parametrize(
    ("text", "reason"),
    [
        (
            "[install](docs/API_(v2)/install.md) and [design](docs/API_(v2)/design.md)",
            DOCUMENT,
        ),
        (
            "https://example.org/report?fields=id,total and https://example.org/report?fields=id,status",
            DOCUMENT,
        ),
        (
            "[install](https://example.org/docs#1-install) and [design](https://example.org/guide#1-design)",
            DOCUMENT,
        ),
        ("https://example.org/brief is https://example.org/brief.", DOCUMENT),
        ("_#12_ and _#13_", ISSUES),
        (
            "https://example.org/report?filter[team]=alpha and https://example.org/report?filter[team]=beta",
            DOCUMENT,
        ),
        ("#12 and **https://example.org/issues/12.**", ""),
        ("[Spec [draft]](docs/spec.md) and [Brief [draft]](docs/brief.md)", DOCUMENT),
        ('#12 and [bug](https://example.org/issues/12 "Bug report")', ""),
        ("#12 and [bug](<https://example.org/issues/12>)", ""),
        ("/issues/12,/pull/13", ISSUES),
    ],
)
def test_review_citations(text: str, reason: str) -> None:
    assert (source_errors(text, False), source_errors(text, True)) == (
        [ENTRY],
        [reason] if reason else [],
    )


@pytest.mark.parametrize(
    ("text", "multiple"),
    [
        ("[one](docs#1-install) and [two](guide#1-design)", True),
        ("#12 and [see](docs#12)", True),
        ("#12 and https://example.org/?next=/issues/12", True),
        ("#12 and https://example.org/issues/12#1", True),
        ("#12 and https://example.org/pull/12/files", True),
        ("#12 and /issues/13", True),
        ("#12 and /pull/13/files", True),
        ("#12 and /issues/13-notes", False),
        ("#12 and https://issues/12", True),
        ("[#1](…), [#2](…), [#3](…) and the brief", True),
        ("#12 and [#12](notes)", True),
        ("[see #12](notes) and [see #13](notes)", True),
        ("[one](notes) and [two](notes)", True),
        ("[#12](https://example.org/pull/13)", False),
        ("[![icon](img.svg) #13](https://example.org/pull/12)", False),
        ("[item#12](a) and [item#12](b)", True),
        ("#12 and item#13", False),
        ("#12 and #13beta", False),
        ("#12 and #13-install", False),
        ("#12/issues/12", False),
        ("/issues/12#13", False),
        ("https://example.org/docs#13", False),
        ('[bug](https://example.org/issues/12 "See #13")', False),
        ("[doc]: report.md", False),
        ("#12 and [#13]", True),
        ("#12 and (#13)", True),
        ("#12 and #13!", True),
        ("#12 and #13?", True),
        ("#12 and #13:", True),
        ("#12 and `#13`", True),
        ("[one](a(b(c)d)e) and [two](a(b(c)d)f)", True),
        ("https://example.org/a_(b) and (https://example.org/a_(b))", True),
        ("https://example.org/a_ and https://example.org/a", True),
        ("https://example.org/a,https://example.org/b", True),
        ("#12 and [number](12)", True),
        ("#12 and [brief](https://example.org/issues/12-notes)", True),
        ("#12 and https://example.org/path#/issues/12", True),
        ("[both](/issues/12,/pull/13)", True),
        ("https://example.org/issues/12,/pull/13", True),
    ],
)
def test_source_boundaries(text: str, multiple: bool) -> None:
    assert bool(source_errors(text, False)) is multiple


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
        ("#12 and https://example.org/issues/12", True),
        ("[#12](https://example.org/pull/12)", False),
    ],
)
def test_sources_in_one_entry(
    tmp_path: Path, bare: str, entry: str, grouped: bool
) -> None:
    plan = ready(with_part(bare, ONE_SOURCE.replace("client call of 3 March", entry)))
    if grouped:
        with pytest.raises(ValueError, match=ENTRY):
            stage(tmp_path, plan)
        plan = ready(with_part(bare, PART))
    assert stage(tmp_path, plan) == "Ready"


@pytest.mark.parametrize(
    ("cited", "row", "reason"),
    [
        ("#1 and #2", "", ISSUES),
        ("[one](a) and https://example.org/b", "", DOCUMENT),
        ("", "- #1 and #2", ISSUES),
        ("#1", "- [notes](agenda)", DOCUMENT),
        ("#1", "", ""),
        ("#1 and /issues/1 and /pull/1", "", ""),
        ("#012 and #12", "", ""),
        ("[one](https://example.org/a)", "", DOCUMENT),
        ("[see #12](notes)", "", DOCUMENT),
        ("[#12](https://example.org/pull/13)", "", ""),
        ("[both](/issues/12,/pull/13)", "", ISSUES),
        ("https://example.org/issues/12,/pull/13", "", ISSUES),
        ("https://example.org/issues/12,https://example.org/brief", "", DOCUMENT),
        ("#12 and https://example.org/path#/issues/12", "", DOCUMENT),
        ("#12/issues/12", "", ""),
    ],
)
def test_sources_in_a_request_only_plan(
    tmp_path: Path, bare: str, cited: str, row: str, reason: str
) -> None:
    plan = ready(bare).replace("command exit →", f"command exit {cited} →")
    if reason:
        with pytest.raises(ValueError, match=reason):
            stage(tmp_path, with_part(plan, NO_SOURCES + row + "\n"))
    assert stage(tmp_path, with_part(plan, PART if reason else NO_SOURCES)) == "Ready"


@pytest.mark.parametrize("text", UNREADABLE)
def test_unreadable_links(tmp_path: Path, bare: str, text: str) -> None:
    entry = ONE_SOURCE.replace(
        "client call of 3 March, read in full.", f"read in full, {text}"
    )
    plan = ready(with_part(bare, NO_SOURCES)).replace(
        "no product test.", f"no product test. {text}"
    )
    for content, where in (
        (ready(with_part(bare, entry)), "Sources: entry 1"),
        (plan, f"Acceptance + steps line {len(text.splitlines())}"),
    ):
        with pytest.raises(ValueError, match=re.escape(f"{where}: {LINK_REPAIR}")):
            stage(tmp_path, content)


def test_unreadable_link_names_the_entry_or_coverage_row() -> None:
    from plan_coverage import SECTION, form_errors

    entry = PART.replace("price sheet", ESCAPED_TITLE)
    row = NO_SOURCES + "- Rule, first: #12\n- Rule, second: `](`"
    assert f"Sources: entry 2: {LINK_REPAIR}" in form_errors({SECTION: entry})
    assert f"coverage row 2: {LINK_REPAIR}" in form_errors({SECTION: row})
    wrapped = NO_SOURCES + "- Rule: " + WRAPPED_LABEL
    assert f"coverage row 1: {LINK_REPAIR}" in form_errors({SECTION: wrapped})


def test_plain_title() -> None:
    link = '[Spec](docs/spec.md "Use Save as")'
    assert source_errors(link, False) == []
    assert source_errors(link, True) == [DOCUMENT]
    assert source_errors(f"{link} and [brief](brief.md)", False) == [ENTRY]


@pytest.mark.parametrize(
    ("text", "reason"),
    [
        ("[notes](docs/issues/12.md)", DOCUMENT),
        ("docs/issues/12.md", DOCUMENT),
        ("https://example.org/issues/12.md", DOCUMENT),
        ("[notes](/issues/12.)", DOCUMENT),
        ("[notes](/issues/12.md?x=1)", DOCUMENT),
        ("[notes](/issues/12.5)", DOCUMENT),
        ("[notes](docs/file?next=/issues/12)", DOCUMENT),
        ("https://example.org/docs#ref/issues/12", DOCUMENT),
        ("[notes](/pull/13/files)", ""),
        ("[issue](/issues/12#issuecomment-1)", ""),
        ("[issue](/issues/12?x=1)", ""),
        ("https://example.org/pull/13/files", ""),
        ("/pull/13/files", DOCUMENT),
        ("/issues/12#issuecomment-1", DOCUMENT),
        ("/issues/12?x=1", DOCUMENT),
        ("/issues/12.", ""),
        ("#13 and /issues/12.", ISSUES),
        ("/issues/12.5", DOCUMENT),
        ("issues/12.5", ""),
    ],
)
def test_issue_path_ends(tmp_path: Path, bare: str, text: str, reason: str) -> None:
    assert source_errors(text, False) == ([ENTRY] if reason == ISSUES else [])
    plan = ready(with_part(bare, NO_SOURCES)).replace(
        "no product test.", f"no product test. {text}"
    )
    if reason:
        with pytest.raises(ValueError, match=re.escape(reason)):
            stage(tmp_path, plan)
    else:
        assert stage(tmp_path, plan) == "Ready"


def test_a_document_definition_needs_a_source_on_its_own_line() -> None:
    assert source_errors("[doc]: report.md", True) == [DOCUMENT]
    assert source_errors("See [doc]: report.md here", True) == []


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
