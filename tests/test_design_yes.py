"""HE-UI-SOURCE (#1718): one closed `Decision:` line records a person's yes for a new library part or library folder."""

import hashlib
import json
import re
from collections.abc import Callable
from functools import partial
from pathlib import Path

import plans
import pytest
from conftest import commit, git, plan_document, plan_stage
from test_design_change import (
    ASKED,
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
from test_local_ui_proof import clear_ci
from test_look_prepare import fake_reviewer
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
        ("PromoSpinner", said('change "PromoSpinner"', ASK), False),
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
        [f"Controls: Spinner — new `{SPINNER}`"],
        [f"Controls: Spinner — new `{SPINNER}` — a picture follows"],
        [f"Controls: Pay button — reuses `{BUTTON}`", ENTRY],
    ],
    ids=[
        "none-line",
        "none-line-with-mockup",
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


@pytest.mark.parametrize("marks", ["```", "~~~"], ids=["backticks", "tildes"])
def test_an_entry_in_a_code_block_counts_in_neither_check(
    tmp_path: Path, marks: str
) -> None:
    """The plan check reads no `Controls:` line in a code block, so the design check counts no entry there."""
    from plan_controls import control_entries
    from plans import plan_sections

    root = project(tmp_path)
    text = document(YES, entry=f"{marks}\n{ENTRY}\n{marks}")
    write(root, {SPINNER: part("PromoSpinner"), "PLAN.md": text})
    assert control_entries(plan_sections(text)["ux_reference"]) is None
    assert findings(root) == [f"{SPINNER}: the new part PromoSpinner {NO_ENTRY}."]


OWN, BESIDE = "features/billing/PLAN.md", "features/later/PLAN.md"
NO_SECTION = plan_document().replace(
    "## Verification\n", "## Verification\nDelivery target: PR\n"
)
WHOLE = [f"Controls: Spinner — new `{SPINNER}` — {MOCKUP}", YES, FOLDER.format(KIT)]


def draft(*lines: str) -> str:
    return plan(*lines).replace("Status: Ready", "Status: Draft")


def with_both(tmp_path: Path, plans: dict[str, str | None]) -> list[str]:
    """The findings for a new part and a new folder, with these plans on the branch."""
    root = project(tmp_path)
    settings = gates([*LIBRARY, KIT])
    write(root, {SPINNER: part("PromoSpinner"), "hard-eng.gates.json": settings})
    write(root, plans)
    return findings(root)


NO_YES_YET = [
    NO_FOLDER_YES.format(KIT),
    f"{SPINNER}: the new part PromoSpinner {NO_YES}.",
]


@pytest.mark.parametrize(
    ("own", "beside", "expected"),
    [
        (NO_SECTION, draft(*WHOLE), NO_YES_YET),
        (plan(WHOLE[0]), draft(*WHOLE[1:]), NO_YES_YET),
        (
            plan(*WHOLE[1:]),
            draft(WHOLE[0]),
            [f"{SPINNER}: the new part PromoSpinner {NO_ENTRY}."],
        ),
        (plan(*WHOLE), draft(), []),
        (plan(*WHOLE).replace("Ready", "Complete"), draft(), []),
        (draft(*WHOLE), None, []),
        (draft(*WHOLE), draft(), []),
    ],
    ids=[
        "all-in-the-draft-beside",
        "yes-in-the-draft-beside",
        "entry-in-the-draft-beside",
        "all-in-the-ready-plan",
        "all-in-the-complete-plan",
        "only-plan-is-a-draft",
        "each-plan-is-a-draft",
    ],
)
def test_a_draft_beside_the_plan_of_the_branch_gives_nothing(
    tmp_path: Path, own: str, beside: str | None, expected: list[str]
) -> None:
    """The plan check judges no section of a Draft that rides along; a branch with only Drafts cannot ship, so its plan counts already."""
    plans: dict[str, str | None] = {OWN: own}
    if beside is not None:
        plans[BESIDE] = beside
    assert with_both(tmp_path, plans) == expected


def test_the_plan_check_passes_a_draft_with_a_false_mockup_beside_a_complete_plan(
    tmp_path: Path,
) -> None:
    """The reason for the row above: these lines pass each plan check, so only this rule can refuse them."""
    lines = "\n".join(["N/A — no visible change.", *WHOLE])
    none = "N/A — fixture commands have no visual interface."
    beside = NO_SECTION.replace("Status: Complete", "Status: Draft")
    root = project(tmp_path)
    write(root, {OWN: NO_SECTION, BESIDE: beside.replace(none, lines)})
    assert not (root / "design").exists()
    assert plans.validate_plans(root, "main", "Complete") == "Complete"


@pytest.mark.parametrize("change", ["move", "new-line-breaks", "link"])
def test_an_old_yes_in_a_plan_that_no_person_edited_gives_nothing(
    tmp_path: Path, change: str
) -> None:
    """A moved plan, a plan with the same words and a plan file that is a link are not plans that the plan check judges for this branch."""
    old = plan(*WHOLE).replace("Ready", "Complete")
    held: dict[str, str | None] = {BESIDE: old, "notes/old.md": old}
    root = project(tmp_path, held)
    write(root, {SPINNER: part("PromoSpinner"), OWN: NO_SECTION})
    if change == "move":
        write(root, {BESIDE: None, "features/moved/PLAN.md": old})
    elif change == "new-line-breaks":
        write(root, {BESIDE: old.replace("# Plan\n", "# Plan\n\n")})
    else:
        (root / "features/linked").mkdir()
        (root / "features/linked/PLAN.md").symlink_to("../../notes/old.md")
    assert findings(root) == [NO_YES_YET[1]]


PARENT, STEP = "features/billing/PLAN.md", "features/billing/spinner/PLAN.md"
STEP_ROW = "tests/test_spinner.py::test_spinner"


JOBS = (
    "| Role | Job on the screen | Proof row |\n| --- | --- | --- |\n"
    "| Buyer | Wait for the payment | Show it |\n\n"
)


def document(
    line: str = "",
    status: str = "Ready",
    *,
    parent: str = "",
    entry: str = ENTRY,
    tick: str = " ",
    section: str = REAL_UX,
) -> str:
    """A plan with every section, one row that names the test of the step, and this line in its `ux_reference` section."""
    old = "Controls: None — the fixture changes only wording.\n"
    named = f"Parent: {parent}\n" if parent else ""
    return (
        NO_SECTION.replace("Status: Complete\n", f"Status: {status}\n{named}")
        .replace("## Sources + coverage", f"{JOBS}## Sources + coverage")
        .replace("[x] Observe the configured command exit", f"[{tick}] Show it")
        .replace("N/A — fixture plan has no product test.", f"`{STEP_ROW}`")
        .replace(
            "N/A — fixture commands have no visual interface.",
            f"{section.replace(old, entry + chr(10))}\n{line}",
        )
    )


SPINNER_FILES = {
    ".gitignore": ".hard-eng/\n",
    "design/spinner.png": "picture",
    "tests/test_spinner.py": "def test_spinner():\n    pass\n",
}


def look_at_the_picture(root: Path) -> None:
    looks = root / ".git/hard-eng/look"
    looks.mkdir(parents=True)
    digest = hashlib.sha256(b"picture").hexdigest()
    record = {"images": [{"sha256": digest, "read": True}]}
    (looks / "mockup.json").write_text(json.dumps(record))


def step_branch(
    tmp_path: Path, landed: str, plans_now: dict[str, str | None], grand: str = ""
) -> Path:
    """A branch that adds the spinner in a step plan; the text `landed` of the parent plan is on the base."""
    held = {
        **SPINNER_FILES,
        PARENT: landed,
        **({"PLAN.md": grand} if grand else {}),
    }
    root = project(tmp_path, dict(held))
    write(root, {SPINNER: part("PromoSpinner"), **plans_now})
    return root


def step(line: str = "", status: str = "Complete", entry: str = ENTRY) -> str:
    return document(line, status, parent=PARENT, entry=entry, tick="x")


def test_a_yes_that_landed_in_the_parent_plan_counts_for_its_step(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The branch only ticks the row of the parent, so the plan check does not judge the parent; the step plan holds its own entry."""
    from plan_progress import required_ticks_only

    clear_ci(monkeypatch)
    now: dict[str, str | None] = {PARENT: document(YES, tick="x"), STEP: step()}
    root = step_branch(tmp_path, document(YES), now)
    look_at_the_picture(root)
    assert required_ticks_only(root, "main", {PARENT}) == {PARENT}
    assert plans.validate_plans(root, "main", "Complete") == "Complete"
    assert block(root) == []


NO_SPINNER_YES = [NO_YES_YET[1]]
NO_VISUAL = "N/A — no visual change."
OTHER = "features/other/PLAN.md"


@pytest.mark.parametrize(
    ("landed", "now", "expected"),
    [
        (document(YES), {STEP: step()}, []),
        (document(YES), {STEP: step(), PARENT: document()}, []),
        (document(YES), {STEP: step(status="Draft")}, []),
        (
            document(YES),
            {STEP: step(entry=f"Controls: Pay button — reuses `{BUTTON}`")},
            [f"{SPINNER}: the new part PromoSpinner {NO_ENTRY}."],
        ),
        (document(YES, "Draft"), {STEP: step()}, NO_SPINNER_YES),
        (document(YES, section=NO_VISUAL), {STEP: step()}, NO_SPINNER_YES),
        (document(f"```\n{YES}\n```"), {STEP: step()}, NO_SPINNER_YES),
        (document(ASKED.format("PromoCard")), {STEP: step()}, NO_SPINNER_YES),
        (
            document(),
            {STEP: step(), PARENT: document(YES, "Draft")},
            NO_SPINNER_YES,
        ),
        (
            document(YES),
            {STEP: step(status="Draft"), OTHER: NO_SECTION},
            NO_SPINNER_YES,
        ),
        (
            document(YES),
            {STEP: step().replace("Parent: ", f"Parent: {PARENT}\nParent: ")},
            [],
        ),
        (
            document(YES),
            {STEP: step(), PARENT: document().replace("Status: Ready\n", "")},
            [],
        ),
    ],
    ids=[
        "parent-not-touched",
        "line-removed-by-the-branch",
        "only-plan-is-a-draft-step",
        "entry-only-in-the-parent",
        "parent-was-a-draft",
        "parent-section-is-not-applicable",
        "line-in-a-code-block",
        "line-names-another-part",
        "line-added-to-a-parent-that-rides-along",
        "step-rides-along",
        "two-parent-lines",
        "parent-lost-its-status",
    ],
)
def test_which_line_of_a_parent_plan_is_a_yes(
    tmp_path: Path, landed: str, now: dict[str, str | None], expected: list[str]
) -> None:
    """The parent is read as it was where the branch started, and gives only the yes. A plan that the plan check cannot read gives no finding here."""
    assert findings(step_branch(tmp_path, landed, now)) == expected


def test_the_parent_of_the_parent_gives_no_yes(tmp_path: Path) -> None:
    landed = document(parent="PLAN.md")
    root = step_branch(tmp_path, landed, {STEP: step()}, grand=document(YES))
    assert findings(root) == NO_SPINNER_YES


def test_a_folder_yes_that_landed_in_the_parent_plan_counts(tmp_path: Path) -> None:
    root = step_branch(tmp_path, document(FOLDER.format(KIT)), {STEP: step(YES)})
    write(root, {"hard-eng.gates.json": gates([*LIBRARY, KIT])})
    assert findings(root) == []


@pytest.mark.parametrize(
    ("change", "line", "plan_reads", "parent_reads"),
    [
        ({SPINNER: None, BUTTON: part("Button", "<b />")}, "", 0, 0),
        ({}, YES, 1, 0),
        ({}, "", 1, 1),
    ],
    ids=["no-new-part", "yes-in-the-step", "no-yes-in-the-step"],
)
def test_the_parent_is_read_only_for_a_new_part_with_no_yes_in_the_step(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    change: dict[str, str | None],
    line: str,
    plan_reads: int,
    parent_reads: int,
) -> None:
    import design_change

    root = step_branch(tmp_path, document(YES), {STEP: step(line)})
    write(root, change)
    calls: list[str] = []
    for name in ("changed_plans", "landed_parents"):
        kept = getattr(design_change, name)

        def counted(
            *given: object, name: str = name, kept: Callable[..., object] = kept
        ) -> object:
            calls.append(name)
            return kept(*given)

        monkeypatch.setattr(design_change, name, counted)
    assert findings(root) == []
    assert calls.count("changed_plans") == plan_reads
    assert calls.count("landed_parents") == parent_reads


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
    one, two, three = forms(YES_STEP)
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
    line = filled(three, {**blanks, "<part C>": "PromoRing"})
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


REPLACES = "If the line is `Controls: None — <reason>`, the first entry replaces `None — <reason>`. "
TRACKED = "Commit each image in a folder that Git does not ignore. "
OPENED = (
    "Open each image: `python3 .hooks/hard-eng.py look <image in the repository>`. "
)


def follow(root: Path, step: str, parts: dict[str, str]) -> None:
    """Do what the entry step says for each part and its file, and nothing that it leaves out."""
    import look

    form = step[step.index("<control>") :]
    folder = "design" if TRACKED in step else ".hard-eng"
    images = {name: f"{folder}/{name}.png" for name in parts}
    write(root, {image: f"picture of {name}" for name, image in images.items()})
    if TRACKED in step:
        git(root, "add", *images.values())
        git(root, "commit", "-qm", "mockups")
    entries = "; ".join(
        filled(
            form,
            {
                "<control>": name,
                "<file>": file,
                "<name>": "Mockup",
                "<image in the repository>": images[name],
            },
        )
        for name, file in parts.items()
    )
    none = "Controls: None — the fixture changes only wording."
    line = f"Controls: {entries}" if REPLACES in step else f"{none}; {entries}"
    text = (root / "PLAN.md").read_text()
    assert none in text
    write(root, {"PLAN.md": text.replace(none, line)})
    if OPENED in step:
        with pytest.MonkeyPatch.context() as patch:
            fake_reviewer(root.parent, patch, 1)
            patch.setenv("CLAUDECODE", "1")
            for image in images.values():
                assert look.look_command(root, [image]) == 0


@pytest.fixture
def with_yes(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A branch with two new parts, a yes for both, and a Complete plan whose line is `Controls: None — <reason>`."""
    clear_ci(monkeypatch)
    root = project(tmp_path, {".gitignore": ".hard-eng/\n"})
    monkeypatch.chdir(root)
    none = "N/A — fixture commands have no visual interface.\n"
    pair = said('add "PromoSpinner", "PromoCard"', BOTH)
    text = NO_SECTION.replace(none, f"{REAL_UX}\n{pair}\n")
    write(root, {SPINNER: part("PromoSpinner"), "PLAN.md": text})
    commit(root, "a spinner")
    return root


BOTH = "Add the new parts PromoSpinner and PromoCard?"
TWO_PARTS = {"Spinner": SPINNER, "Card": CARD}


@pytest.mark.parametrize("count", [1, 2])
def test_the_entry_step_alone_passes_this_rule_and_the_plan_check(
    with_yes: Path, count: int
) -> None:
    root = with_yes
    if count == 2:
        write(root, {CARD: part("PromoCard")})
    *found, step = block(root)
    assert len(found) == count and all(NO_ENTRY in line for line in found)
    follow(root, step, dict([*TWO_PARTS.items()][:count]))
    assert block(root) == []
    assert plans.validate_plan(root / "PLAN.md") == "Complete"


@pytest.mark.parametrize(
    ("clause", "words"),
    [
        (REPLACES, NO_ENTRY),
        (TRACKED, "is ignored by Git"),
        (OPENED, "has no `look` record"),
    ],
    ids=["replaces", "tracked", "look"],
)
def test_the_entry_step_needs_each_of_its_clauses(
    with_yes: Path, clause: str, words: str
) -> None:
    from design_change import ENTRY_STEP as step

    assert step.count(clause) == 1
    follow(with_yes, step.replace(clause, ""), {"Spinner": SPINNER})
    if clause == REPLACES:
        assert words in block(with_yes)[0]
        return
    assert block(with_yes) == []
    with pytest.raises(ValueError, match=words):
        plans.validate_plan(with_yes / "PLAN.md")


ONE_LINE = "ux_reference needs one `Controls:` line"
FORM = "needs `— reuses `<repo path>`` or `— new `<repo path>` — mockup"


@pytest.mark.parametrize(
    ("controls", "words"),
    [
        (f"Spinner — new `{UI}Promo Spinner.tsx` — {MOCKUP}", FORM),
        (f"Spinner — new `{UI}Promo`Spinner.tsx` — {MOCKUP}", FORM),
        (f"Spinner — new `{SPINNER}` — mockup ![A]b](design/spinner.png)", FORM),
        (f"Spinner — new `{SPINNER}` — mockup ![A](design/a b.png)", FORM),
        (f"Spinner — new `{SPINNER}` — mockup ![A](design/a(1).png)", FORM),
        (f"Spinner; round — new `{SPINNER}`", FORM),
        (f" — new `{SPINNER}` — {MOCKUP}", FORM),
        (f"Spinner — new `{SPINNER}` — {MOCKUP}\nControls: None — two", ONE_LINE),
        ("", ONE_LINE),
    ],
    ids=[
        "space-in-file",
        "backtick-in-file",
        "bracket-in-name",
        "space-in-image",
        "parenthesis-in-image",
        "separator-in-control",
        "no-control",
        "two-lines",
        "empty-line",
    ],
)
def test_the_plan_check_names_the_form_for_an_entry_of_another_form(
    with_yes: Path, controls: str, words: str
) -> None:
    path = with_yes / "PLAN.md"
    none = "Controls: None — the fixture changes only wording."
    path.write_text(path.read_text().replace(none, f"Controls: {controls}"))
    assert NO_ENTRY in block(with_yes)[0]
    with pytest.raises(ValueError) as error:
        plans.validate_plan(path)
    assert words in str(error.value)


def test_the_rule_text_holds_each_printed_form() -> None:
    rules = SOURCE / ".agents/skills/he/references/ui-source.md"
    text = rules.read_text(encoding="utf-8")
    printed = [*forms(YES_STEP), *forms(FOLDER_STEP)]
    assert len(printed) == 4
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
