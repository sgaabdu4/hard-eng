"""HE-UI-SOURCE (#1718): one closed `Decision:` line records a person's yes for a new library part or library folder."""

import re
from functools import partial
from pathlib import Path

import pytest
from conftest import commit, plan_document, plan_stage
from test_design_change import (
    BUTTON,
    CARD,
    ENTRY,
    ENTRY_STEP,
    FOLDER,
    FOLDER_STEP,
    LIBRARY,
    MOCKUP,
    NO_ENTRY,
    NO_YES,
    PAGE,
    SOURCE,
    SPINNER,
    UI,
    YES,
    YES_STEP,
    block,
    findings,
    gates,
    part,
    plan,
    project,
)
from test_planned_update import write
from test_ui_quality import REAL_UX, full_ship, ready, serve_attachments, ship_setup

DAY = "2026-12-22"
KIT = "app/kit/*"
NO_FOLDER_YES = "hard-eng.gates.json: ui_library adds {} with no yes."


def said(choice: str, question: str, answer: str = "yes", end: str = DAY) -> str:
    return f'Decision: {choice} — asked "{question}", the owner said "{answer}" {end}'


ADD = 'add "PromoSpinner"'
ASKS_BUTTON = "Add the new part Button?"
ASK = "Add the new part PromoSpinner?"


@pytest.mark.parametrize(
    ("name", "line", "agreed"),
    [
        (
            "Banner",
            said('keep the "banner" on `/billing`', "Keep the banner on /billing?"),
            False,
        ),
        ("PromoSpinner", said('keep "PromoSpinner"', "Keep PromoSpinner?"), False),
        ("PromoSpinner", said('hide "PromoSpinner"', "Hide PromoSpinner?"), False),
        ("PromoSpinner", said('remove "PromoSpinner"', "Remove PromoSpinner?"), False),
        ("PromoSpinner", said('do not add "PromoSpinner"', ASK), False),
        ("PromoSpinner", said('add the "PromoSpinner"', ASK), False),
        ("PromoSpinner", said(f"{ADD} later", ASK), False),
        ("PromoSpinner", said('add "Card" and "PromoSpinner"', "Add Card?"), False),
        ("PromoSpinner", said("add `PromoSpinner`", ASK), False),
        ("PromoSpinner", said('add "promospinner"', ASK.lower()), False),
        ("PromoSpinner", said(ADD, "Add the new part promospinner?"), False),
        ("PromoSpinner", said(ADD, "Add the new part PromoSpinnerLarge?"), False),
        ("PromoSpinner", said(ADD, "Remove PromoSpinner?"), False),
        ("PromoSpinner", said(ADD, "Do not add the new part PromoSpinner?"), False),
        ("PromoSpinner", said(ADD, "Add the new round part PromoSpinner?"), False),
        ("PromoSpinner", said(ADD, "Add the new part PromoSpinner? "), False),
        ("PromoSpinner", said(ADD, "add the new part PromoSpinner?"), False),
        ("PromoSpinner", said(ADD, "Add the new part `PromoSpinner`?"), False),
        ("PromoSpinner", said(ADD, "Add the new part PromoSpinner"), False),
        ("PromoSpinner", said(ADD, "Add PromoSpinner?"), False),
        (
            "PromoSpinner",
            said(ADD, "Add the folder PromoSpinner to the library?"),
            False,
        ),
        ("PromoSpinner", said(ADD, "Add the new part?"), False),
        ("Confirmed", said('add "Confirmed"', ASKS_BUTTON, "confirmed"), False),
        ("PromoSpinner", said(ADD, ASK, "yes, but smaller"), False),
        ("PromoSpinner", said(ADD, ASK, "add PromoSpinner"), False),
        ("PromoSpinner", said(ADD, ASK, end=f"{DAY} for the header"), False),
        ("PromoSpinner", said(f'{ADD}, "Card"', ASK), False),
        ("PromoSpinner", said(ADD, ASK, end=f'{DAY} (session a"b"c)'), False),
        (
            "PromoSpinner",
            said(f'{ADD}, "a — b"', "Add the new parts PromoSpinner and a — b?"),
            False,
        ),
        (
            "PromoSpinner",
            said(ADD, ASK, end="2026-99-99"),
            False,
        ),
        ("PromoSpinner", said(ADD, ASK), True),
        ("PromoSpinner", said(ADD, ASK, "Go ahead"), True),
        ("PromoSpinner", said(ADD, ASK, end=f"{DAY} (session 0a1b-2c3d)"), True),
        (
            "Confirmed",
            said('add "Confirmed"', "Add the new part Confirmed?", "confirmed"),
            True,
        ),
    ],
)
def test_only_the_closed_form_is_a_yes(
    tmp_path: Path, name: str, line: str, agreed: bool
) -> None:
    """Only `add` and quoted names, each equal letter for letter to the part, the printed question for those names, and an answer that is an agreement."""
    root = project(tmp_path)
    write(root, {SPINNER: part(name), "PLAN.md": plan(ENTRY, line)})
    expected: list[str] = (
        [] if agreed else [f"{SPINNER}: the new part {name} {NO_YES}."]
    )
    assert findings(root) == expected


def test_a_line_whose_question_leaves_out_a_name_gives_no_yes_at_all(
    tmp_path: Path,
) -> None:
    root = project(tmp_path)
    both = part("PromoSpinner") + part("PromoCard")
    line = said('add "PromoSpinner", "PromoCard"', ASK)
    write(root, {SPINNER: both, "PLAN.md": plan(ENTRY, line)})
    assert len(findings(root)) == 2


@pytest.mark.parametrize(
    ("question", "agreed"),
    [
        ("Add the new parts PromoSpinner, PromoCard and PromoRing?", True),
        ("Add the new parts PromoCard, PromoSpinner and PromoRing?", False),
        ("Add the new parts PromoSpinner and PromoCard and PromoRing?", False),
        ("Add the new parts PromoSpinner, PromoCard, and PromoRing?", False),
        ("Add the new parts PromoSpinner and PromoCard?", False),
    ],
    ids=["printed-order", "other-order", "no-comma", "extra-comma", "two-of-three"],
)
def test_three_parts_need_the_question_in_the_order_of_the_line(
    tmp_path: Path, question: str, agreed: bool
) -> None:
    root = project(tmp_path)
    names = ("PromoSpinner", "PromoCard", "PromoRing")
    line = said('add "PromoSpinner", "PromoCard", "PromoRing"', question)
    files = {SPINNER: "".join(map(part, names)), "PLAN.md": plan(ENTRY, line)}
    write(root, {**files})
    assert len(findings(root)) == (0 if agreed else 3)


def test_an_older_decision_with_no_quoted_question_gives_the_finding(
    tmp_path: Path,
) -> None:
    root = project(tmp_path)
    line = 'Decision: use "PromoSpinner" for the wait — the owner said "use PromoSpinner" 2026-11-02'
    write(root, {SPINNER: part("PromoSpinner"), "PLAN.md": plan(ENTRY, line)})
    assert block(root) == [f"{SPINNER}: the new part PromoSpinner {NO_YES}.", YES_STEP]


@pytest.mark.parametrize(
    ("lines", "rows", "agreed"),
    [
        ([FOLDER.format(KIT)], "", True),
        ([said(f'add "{KIT}"', "Add the folder to the library?")], "", False),
        ([FOLDER.format(KIT).replace("folder app", "folder src/app")], "", False),
        ([FOLDER.format(KIT).replace("* to", "** to")], "", False),
        ([FOLDER.format("app/kit")], "", False),
        ([said(f'add "{KIT}"', f"Add the new part {KIT}?")], "", False),
        (
            [said(f'add "{KIT}", "b/*"', f"Add the folder {KIT} to the library?")],
            "",
            False,
        ),
        ([said(f'remove "{KIT}"', f"Remove the folder {KIT}?")], "", False),
        (
            [],
            f"- Library folder: Proposal — add `{KIT}` to ui_library; yes — user, <place of the answer, such as chat of 2026-12-22>",
            False,
        ),
        (
            [],
            f"- Library folder: Proposal — add `{KIT}` to ui_library; yes — user, chat of 22 December",
            False,
        ),
    ],
    ids=[
        "closed-form",
        "question-with-no-entry",
        "question-with-a-longer-path",
        "question-with-a-wider-pattern",
        "folder-with-no-star",
        "question-for-a-part",
        "two-folders-in-one-line",
        "remove",
        "proposal-row-with-a-placeholder",
        "proposal-row",
    ],
)
def test_the_same_form_records_the_yes_for_a_folder(
    tmp_path: Path, lines: list[str], rows: str, agreed: bool
) -> None:
    root = project(tmp_path)
    write(
        root,
        {
            "hard-eng.gates.json": gates([*LIBRARY, KIT]),
            "PLAN.md": plan(*lines, rows=rows),
        },
    )
    assert findings(root) == ([] if agreed else [NO_FOLDER_YES.format(KIT)])


def test_ship_accepts_the_folder_yes_in_a_plan_with_one_request(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A plan with `Sources: N/A` records the yes in its normal section, also when only the settings change."""
    old = "Controls: None — the fixture changes only wording.\n"
    ux = REAL_UX.replace(old, f"{old}{FOLDER.format(KIT)}\n")
    settings: dict[str, object] = {
        "filename": "hard-eng.gates.json",
        "patch": "@@ -1 +1 @@\n-a\n+b",
    }
    monkeypatch.setattr(
        "test_ui_quality.ship_setup", partial(ship_setup, files=[settings])
    )
    monkeypatch.setattr("test_ui_quality.BEFORE_BYTES", b"after-390")
    fixture, _, after = full_ship(tmp_path, monkeypatch, ux=ux)
    serve_attachments(monkeypatch, after)
    text = fixture.plan.read_text()
    assert "\nSources: N/A — " in text
    ready(fixture.root, fixture)
    root = project(tmp_path / "app")
    write(root, {"hard-eng.gates.json": gates([*LIBRARY, KIT]), "PLAN.md": text})
    assert findings(root) == []


@pytest.mark.parametrize("folder", [True, False], ids=["folder", "part"])
def test_a_printed_step_works_from_a_plan_with_no_visual_section(
    tmp_path: Path, folder: bool
) -> None:
    """The line alone breaks a plan whose section is N/A; the full section first, as the step says, passes the plan check of ship."""
    import design_change

    step = design_change.FOLDER_STEP if folder else design_change.YES_STEP
    line = filled(forms(step)[0], {"<entry>": KIT, "<part>": "PromoSpinner"})
    before = plan_document()
    none = "N/A — fixture commands have no visual interface.\n"
    assert none in before
    assert "A ux_reference section that is `N/A` must first become" in step
    with pytest.raises(ValueError, match="ux_reference"):
        plan_stage(tmp_path, before.replace(none, f"{none}{line}\n"))
    text = before.replace(none, f"{REAL_UX}\n{line}\n")
    assert plan_stage(tmp_path, text) == "Complete"
    root = project(tmp_path / "app")
    write(root, {"PLAN.md": text})
    if folder:
        write(root, {"hard-eng.gates.json": gates([*LIBRARY, KIT])})
        assert block(root) == []
    else:
        write(root, {SPINNER: part("PromoSpinner")})
        assert findings(root) == [f"{SPINNER}: the new part PromoSpinner {NO_ENTRY}."]


SMUGGLED = f"Controls: None — no visual change; Spinner — new `{SPINNER}`"


@pytest.mark.parametrize(
    "lines",
    [
        [SMUGGLED],
        [f"{SMUGGLED} — {MOCKUP}"],
        ["```", ENTRY, "```"],
        ["~~~text", ENTRY, "~~~"],
        [f"Controls: Spinner — new `{SPINNER}`"],
        [f"Controls: Spinner — new `{SPINNER}` — a picture follows"],
        [f"Controls: Pay button — reuses `{BUTTON}`", ENTRY],
    ],
    ids=[
        "none-line",
        "none-line-with-mockup",
        "code-fence",
        "tilde-fence",
        "no-mockup",
        "words-in-place-of-a-mockup",
        "two-controls-lines",
    ],
)
def test_only_a_judged_entry_counts(tmp_path: Path, lines: list[str]) -> None:
    """An entry counts only on the one `Controls:` line that the plan check judges, with its file and its mockup."""
    root = project(tmp_path)
    write(root, {SPINNER: part("PromoSpinner"), "PLAN.md": plan(*lines, YES)})
    assert findings(root) == [f"{SPINNER}: the new part PromoSpinner {NO_ENTRY}."]


def filled(form: str, blanks: dict[str, str]) -> str:
    for blank, words in {**blanks, "<YYYY-MM-DD>": DAY}.items():
        form = form.replace(blank, words)
    assert "<" not in form
    return form


def forms(step: str) -> list[str]:
    return re.findall(r"`(Decision: .*?)`(?= |$)", step)


def test_each_printed_form_passes_when_it_is_filled_in(tmp_path: Path) -> None:
    """One part, two and three parts in one line, two files on the `Controls:` line, and one folder."""
    root = project(tmp_path)
    write(root, {SPINNER: part("PromoSpinner"), CARD: part("PromoCard")})
    one, two = forms(YES_STEP)
    form = ENTRY_STEP[ENTRY_STEP.index("<control>") :]
    entries = "; ".join(
        filled(
            form,
            {
                "<control>": name,
                "<file>": file,
                "<name>": "Mockup",
                "<image in the repository>": f"design/{name}.png",
            },
        )
        for name, file in (("Spinner", SPINNER), ("Card", CARD))
    )
    assert "`; ` between two entries" in ENTRY_STEP
    single = [filled(one, {"<part>": name}) for name in ("PromoSpinner", "PromoCard")]
    write(root, {"PLAN.md": plan(f"Controls: {entries}", *single)})
    assert block(root) == []
    blanks = {"<part A>": "PromoSpinner", "<part B>": "PromoCard"}
    pair = filled(two, blanks)
    write(root, {"PLAN.md": plan(f"Controls: {entries}", pair)})
    assert block(root) == []
    three = YES_STEP.rpartition("ask: `")[2].removesuffix("`")
    line = said(
        'add "PromoSpinner", "PromoCard", "PromoRing"',
        filled(three, {**blanks, "<part C>": "PromoRing"}),
    )
    ring = {CARD: part("PromoCard") + part("PromoRing")}
    write(root, {**ring, "PLAN.md": plan(f"Controls: {entries}", line)})
    assert block(root) == []
    (folder,) = forms(FOLDER_STEP)
    write(
        root,
        {
            SPINNER: None,
            CARD: None,
            "hard-eng.gates.json": gates([*LIBRARY, KIT]),
            "PLAN.md": plan(filled(folder, {"<entry>": KIT})),
        },
    )
    assert block(root) == []


def test_the_rule_text_holds_each_printed_form() -> None:
    rules = SOURCE / ".agents/skills/he/references/ui-source.md"
    text = rules.read_text(encoding="utf-8")
    printed = [*forms(YES_STEP), *forms(FOLDER_STEP)]
    assert len(printed) == 3
    assert [form for form in printed if f"`{form}`" not in text] == []


BILLING = "app/billing/*"


@pytest.mark.parametrize("agreed", [True, False], ids=["folder-yes", "no-folder-yes"])
@pytest.mark.parametrize(
    "change",
    [
        {PAGE: part("Page", "<b />")},
        {PAGE: None, f"{UI}organisms/Page.tsx": part("Page")},
    ],
    ids=["edit-of-an-old-file", "move-into-an-old-library-folder"],
)
def test_a_folder_yes_covers_what_the_folder_held(
    tmp_path: Path, change: dict[str, str | None], agreed: bool
) -> None:
    root = project(tmp_path)
    lines = [FOLDER.format(BILLING)] if agreed else []
    settings = gates([*LIBRARY, BILLING])
    write(root, {**change, "hard-eng.gates.json": settings, "PLAN.md": plan(*lines)})
    assert findings(root) == ([] if agreed else [NO_FOLDER_YES.format(BILLING)])


@pytest.mark.parametrize("file", [PAGE, "app/billing/Totals.tsx"], ids=["old", "new"])
def test_a_folder_yes_covers_no_part_that_the_branch_adds(
    tmp_path: Path, file: str
) -> None:
    root = project(tmp_path)
    held = part("Page") if file == PAGE else ""
    write(
        root,
        {
            file: held + part("Totals"),
            "hard-eng.gates.json": gates([*LIBRARY, BILLING]),
            "PLAN.md": plan(FOLDER.format(BILLING)),
        },
    )
    assert findings(root) == [f"{file}: the new part Totals {NO_YES}."]


def test_the_whole_branch_check_finds_a_yes_that_a_later_commit_took_out(
    tmp_path: Path,
) -> None:
    root = project(tmp_path)
    write(root, {SPINNER: part("PromoSpinner"), "PLAN.md": plan(ENTRY, YES)})
    commit(root, "add a spinner")
    assert findings(root) == []
    write(root, {"PLAN.md": plan(ENTRY)})
    commit(root, "drop the yes")
    assert findings(root) == [f"{SPINNER}: the new part PromoSpinner {NO_YES}."]
