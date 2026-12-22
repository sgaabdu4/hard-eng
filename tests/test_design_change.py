"""HE-UI-SOURCE (#1718): a person says yes to each library part and library folder that a branch adds."""

import hashlib
import json
import re
import subprocess
import sys
from functools import partial
from pathlib import Path

import pytest
from comments import validate_suppressions
from conftest import commit, git, init
from debt_rules import rule_lines
from test_ui_quality import REAL_UX, full_ship, ready, serve_attachments, ship_setup

SOURCE = Path(__file__).resolve().parents[1]
UI = "components/ui/"
SPINNER = f"{UI}organisms/PromoSpinner.tsx"
CARD = f"{UI}organisms/PromoCard.tsx"
BUTTON = f"{UI}atoms/Button.tsx"
PAGE = "app/billing/page.tsx"
LIBRARY = [f"{UI}*"]
MOCKUP = "mockup ![Mockup](design/spinner.png)"
ENTRY = f"Controls: Spinner — new `{SPINNER}` — {MOCKUP}"
ASKED = 'Decision: add `{0}` — asked "Add the new part {0}?", the owner said "yes" 2026-12-22'
YES = ASKED.format("PromoSpinner")
HEADER = "HE-UI-SOURCE: A person says yes"
NO_YES = "has no yes from a person"
NO_ENTRY = "has no `new` entry"
YES_STEP = (
    "In a web library, move each name that draws nothing on the screen to a `.ts` file. "
    "With no person to answer, remove the new part and use the other parts in UI-LIBRARY.md. "
    "List the part that you want in the plan. "
    "When a person can answer, show them a picture of the part and ask. "
    "Then write their answer in the ux_reference section of the plan: "
    '`Decision: add "<part>" — asked "Add the new part <part>?", '
    'the owner said "yes" <YYYY-MM-DD>`'
)
ENTRY_STEP = (
    "Add one for each file to the `Controls:` line of the plan: "
    "<control> — new `<file>` — mockup ![<name>](<image in the repository>)"
)
FOLDER_STEP = (
    "Remove the entry, or show the person the folder and ask. "
    "After a yes, add this row to the Sources + coverage section of the plan: "
    "- Library folder: Proposal — add `<entry>` to ui_library; "
    "yes — user, <place of the answer, such as chat of 2026-12-22>"
)


def part(name: str, body: str = "<i />") -> str:
    return f"export function {name}() {{\n  return {body};\n}}\n"


def gates(library: list[str] | None) -> str:
    shipping: dict[str, object] = {
        "base": "main",
        "checks": ["hard-eng"],
        "ui_paths": ["app/**", "components/**", "lib/**", "ios/**", "android/**"],
        "ci_seconds": 180,
        "pre_push_seconds": 180,
        "delivery": [],
    }
    if library is not None:
        shipping["ui_library"] = library
    return json.dumps({"shipping": shipping})


def plan(*lines: str, rows: str = "") -> str:
    return (
        f"# Plan\n\nStatus: Ready\n\n## Sources + coverage\n\n{rows}\n\n"
        "## ux_reference\n\nResult: Passed\n" + "\n".join(lines) + "\n"
    )


def write(root: Path, files: dict[str, str | None]) -> None:
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        if text is None:
            path.unlink()
        else:
            path.write_text(text)


def project(
    tmp_path: Path,
    files: dict[str, str | None] | None = None,
    library: list[str] | None = LIBRARY,
) -> Path:
    """A small app on a task branch whose base holds a button, a page frame and a page."""
    root = tmp_path / "repo"
    root.parent.mkdir(exist_ok=True)
    init(root)
    write(
        root,
        {
            "README.md": "fixture\n",
            "hard-eng.gates.json": gates(library),
            BUTTON: part("Button"),
            f"{UI}templates/PageFrame.tsx": part("PageFrame"),
            PAGE: part("Page"),
            **(files or {}),
        },
    )
    commit(root, "base")
    git(root, "branch", "-M", "main")
    git(root, "switch", "-qc", "task")
    return root


def block(root: Path, *, full: bool = True) -> list[str]:
    """The findings and steps that the real check prints below the header of this rule; in CI the debt rule repeats the lines of a stale record in its own block."""
    try:
        validate_suppressions(root, None, full=full)
    except ValueError as error:
        return [
            line.strip() for line in str(error).partition(HEADER)[2].splitlines()[1:]
        ]
    return []


def findings(root: Path, *, full: bool = True) -> list[str]:
    return [
        line
        for line in block(root, full=full)
        if ": the new part " in line or ": ui_library adds " in line
    ]


def test_the_reproduction_fails_until_the_part_goes(tmp_path: Path) -> None:
    """The issue's app: the plan names only the button, and the branch adds a spinner."""
    root = project(tmp_path)
    write(
        root,
        {
            SPINNER: part("PromoSpinner"),
            PAGE: part("Page", "<><Button /><PromoSpinner /></>"),
            "PLAN.md": plan(f"Controls: Pay button — reuses `{BUTTON}`"),
        },
    )
    commit(root, "add a spinner")
    found = findings(root)
    assert len(found) == 1, found
    assert found[0].startswith(f"{SPINNER}: the new part PromoSpinner {NO_YES}.")
    write(root, {SPINNER: None, PAGE: part("Page", "<Button />")})
    assert findings(root) == []


@pytest.mark.parametrize(
    ("lines", "words"),
    [
        ([], NO_YES),
        ([ENTRY], NO_YES),
        ([YES], NO_ENTRY),
        ([ENTRY.replace("new", "reuses", 1), YES], NO_ENTRY),
        ([ENTRY.replace(SPINNER, CARD), YES], NO_ENTRY),
        ([ENTRY, ASKED.format("PromoCard")], NO_YES),
        ([ENTRY, YES.replace('"yes"', '"pending"')], NO_YES),
        ([ENTRY, YES.replace('"yes"', '"no"')], NO_YES),
        ([ENTRY, YES.removesuffix(" 2026-12-22")], NO_YES),
        ([ENTRY, YES.replace("2026-12-22", "2026-13-41")], NO_YES),
        (
            [
                ENTRY,
                'Decision: add `PromoSpinner` — the owner said "add PromoSpinner" 2026-12-22',
            ],
            NO_YES,
        ),
        (
            [
                ENTRY,
                'Decision: add `PromoSpinner` — the owner said "do not add PromoSpinner" 2026-12-22',
            ],
            NO_YES,
        ),
        (
            [
                ENTRY,
                'Mock approval: Autonomous — "build PromoSpinner on your own" (chat)',
            ],
            NO_YES,
        ),
        (
            [
                ENTRY,
                'Decision: add `PromoSpinner` — "build it on your own" 2026-12-22',
            ],
            NO_YES,
        ),
        ([ENTRY, YES], None),
        ([f"Controls: Pay button — reuses `{BUTTON}`; {ENTRY[10:]}", YES], None),
    ],
    ids=[
        "nothing",
        "entry-and-mockup-only",
        "yes-only",
        "entry-reuses",
        "entry-of-another-file",
        "yes-for-another-part",
        "answer-still-to-come",
        "answer-is-no",
        "no-date",
        "date-that-does-not-exist",
        "typed-words-with-no-question",
        "quoted-refusal",
        "autonomous-mock-approval",
        "autonomous-words-in-a-decision",
        "entry-and-asked-yes",
        "second-entry-and-asked-yes",
    ],
)
def test_a_new_part_needs_an_asked_yes(
    tmp_path: Path, lines: list[str], words: str | None
) -> None:
    """The part passes only with a `new` entry for its file and a dated yes to a question that names it."""
    root = project(tmp_path)
    write(root, {SPINNER: part("PromoSpinner"), "PLAN.md": plan(*lines)})
    commit(root, "add a spinner")
    found = findings(root)
    assert len(found) == (words is not None), found
    assert words is None or words in found[0]


def test_a_yes_in_a_plan_that_the_branch_did_not_change_does_not_count(
    tmp_path: Path,
) -> None:
    root = project(tmp_path, {"PLAN.md": plan(ENTRY, YES)})
    write(root, {SPINNER: part("PromoSpinner")})
    assert len(findings(root)) == 1


def test_two_parts_and_one_yes_give_one_finding(tmp_path: Path) -> None:
    """One `new` entry covers its file, and each part of that file needs its own yes."""
    root = project(tmp_path)
    both = part("PromoSpinner") + part("PromoCard")
    write(root, {SPINNER: both, "PLAN.md": plan(ENTRY, YES)})
    found = findings(root)
    assert len(found) == 1, found
    assert f"{SPINNER}: the new part PromoCard {NO_YES}" in found[0]
    write(root, {"PLAN.md": plan(ENTRY, YES, ASKED.format("PromoCard"))})
    assert findings(root) == []


def test_one_question_can_name_several_parts(tmp_path: Path) -> None:
    root = project(tmp_path)
    three = "".join(map(part, ("PromoSpinner", "PromoCard", "PromoRing")))
    line = (
        'Decision: add "PromoSpinner", "PromoCard" — asked "Add the new parts '
        'PromoSpinner and PromoCard?", the owner said "yes" 2026-12-22'
    )
    write(root, {SPINNER: three, "PLAN.md": plan(ENTRY, line)})
    assert findings(root) == [f"{SPINNER}: the new part PromoRing {NO_YES}."]


@pytest.mark.parametrize(
    ("change", "new"),
    [
        ({BUTTON: None, f"{UI}molecules/Button.tsx": part("Button")}, []),
        ({BUTTON: part("PushButton")}, ["PushButton"]),
        ({BUTTON: None}, []),
        ({BUTTON: part("Button", "<b />")}, []),
        ({"app/parts/Promo.tsx": part("Promo")}, []),
        (
            {"app/parts/Old.tsx": None, f"{UI}atoms/Old.tsx": part("Old")},
            ["Old"],
        ),
    ],
    ids=[
        "moved",
        "renamed",
        "removed",
        "edited",
        "added-outside-the-library",
        "moved-into-the-library",
    ],
)
def test_moves_renames_and_removals(
    tmp_path: Path, change: dict[str, str | None], new: list[str]
) -> None:
    root = project(tmp_path, {"app/parts/Old.tsx": part("Old")})
    write(root, change)
    found = findings(root)
    assert len(found) == len(new), found
    assert all(
        f"the new part {name} " in line for name, line in zip(new, found, strict=True)
    )


def test_the_same_name_in_another_language_is_new(tmp_path: Path) -> None:
    root = project(tmp_path)
    write(root, {f"{UI}button.dart": "class Button extends StatelessWidget {}\n"})
    found = findings(root)
    assert len(found) == 1, found
    assert f"{UI}button.dart: the new part Button " in found[0]


@pytest.mark.parametrize(
    ("name", "text"),
    [
        ("lib/ui/promo.dart", "class PromoSpinner extends StatelessWidget {}\n"),
        (
            "ios/UI/Promo.swift",
            (
                "import SwiftUI\n\nstruct PromoSpinner: View {\n"
                '    var body: some View { Text("x") }\n}\n'
            ),
        ),
        (
            "android/ui/Promo.kt",
            'package app.ui\n\n@Composable\nfun PromoSpinner() {\n    Text("x")\n}\n',
        ),
    ],
    ids=["dart", "swift", "kotlin"],
)
def test_the_part_rule_in_each_language(tmp_path: Path, name: str, text: str) -> None:
    root = project(tmp_path, library=["lib/ui/*", "ios/UI/*", "android/ui/*"])
    write(root, {name: text})
    found = findings(root)
    assert len(found) == 1, found
    assert f"{name}: the new part PromoSpinner {NO_YES}" in found[0]
    entry = ENTRY.replace(SPINNER, name)
    write(root, {"PLAN.md": plan(entry, YES)})
    assert findings(root) == []


FILE = f"{UI}atoms/names"


@pytest.mark.parametrize(
    ("name", "text"),
    [
        (f"{UI}atoms/Promo.stories.tsx", part("PromoStory")),
        (f"{UI}atoms/Promo.test.tsx", part("PromoTest")),
        (
            f"{UI}preview.kt",
            "package app.ui\n\n@Preview\n@Composable\nfun PromoPreview() {\n}\n",
        ),
        (f"{FILE}.tsx", "export type PromoProps = { a: string };\n"),
        (f"{FILE}.tsx", "export interface PromoProps { a: string }\n"),
        (f"{FILE}.tsx", "export enum Tone { Calm }\n"),
        (f"{FILE}.tsx", "export function usePromo() {\n  return 1;\n}\n"),
        (f"{FILE}.tsx", "export const MAX_ROWS = 3;\n"),
        (f"{FILE}.tsx", "export const rows = 3;\n"),
        (f"{FILE}.ts", "export const PromoContext = createContext(null);\n"),
        (f"{FILE}.ts", "export const Sizes = { small: 1 };\nexport const MAX = 3;\n"),
    ],
    ids=[
        "story",
        "test",
        "preview",
        "type",
        "interface",
        "enum",
        "hook",
        "constant-with-underscore",
        "lower-case-constant",
        "context-in-ts",
        "constants-in-ts",
    ],
)
def test_names_that_are_no_part(tmp_path: Path, name: str, text: str) -> None:
    root = project(tmp_path)
    write(root, {name: text})
    assert findings(root) == []


@pytest.mark.parametrize(
    ("name", "text"),
    [
        ("PromoContext", "export const PromoContext = createContext(null);\n"),
        ("MAX", "export const MAX = 3;\n"),
        ("Sizes", "export const Sizes = { small: 1 };\n"),
    ],
    ids=["context", "capitalised-constant", "capitalised-object"],
)
def test_names_that_the_count_decides(tmp_path: Path, name: str, text: str) -> None:
    """The name filter of the library reader counts each one in a `.tsx` file; the repair is a `.ts` file."""
    root = project(tmp_path)
    write(root, {f"{FILE}.tsx": text})
    assert block(root) == [f"{FILE}.tsx: the new part {name} {NO_YES}.", YES_STEP]
    write(root, {f"{FILE}.tsx": None, f"{FILE}.ts": text})
    assert findings(root) == []


def test_a_part_that_the_base_removed_later_is_not_new(tmp_path: Path) -> None:
    """The branch is compared with the commit where it left the base, not with the tip of the base."""
    root = project(tmp_path)
    write(root, {BUTTON: part("Button", "<b />")})
    commit(root, "edit the button")
    git(root, "switch", "-q", "main")
    write(root, {BUTTON: None})
    commit(root, "remove the button")
    tip = git(root, "rev-parse", "HEAD")
    git(root, "switch", "-q", "task")
    with pytest.raises(ValueError) as error:
        validate_suppressions(root, tip, full=True)
    assert "the new part" not in str(error.value)


def test_a_later_push_judges_the_whole_branch(tmp_path: Path) -> None:
    """A push range starts at the last push, so a part that moved in an earlier push is still no new part."""
    root = project(tmp_path)
    moved = f"{UI}molecules/Button.tsx"
    write(root, {BUTTON: None, moved: part("Button")})
    pushed = commit(root, "move the button")
    write(root, {moved: part("Button", "<b />")})
    with pytest.raises(ValueError) as error:
        validate_suppressions(root, pushed, full=True)
    assert "the new part" not in str(error.value)


def test_a_moved_library_folder_adds_no_part(tmp_path: Path) -> None:
    """The base and the head lists together decide which file is a library file."""
    root = project(tmp_path)
    new = "components/kit/"
    git(root, "mv", "components/ui", "components/kit")
    write(root, {"hard-eng.gates.json": gates([f"{new}*"])})
    commit(root, "rename the folder")
    assert not [line for line in findings(root) if "the new part" in line]
    write(root, {f"{new}atoms/Promo.tsx": part("Promo")})
    found = [line for line in findings(root) if "the new part" in line]
    assert len(found) == 1 and "the new part Promo " in found[0], found


@pytest.mark.parametrize("library", [None, []], ids=["no-setting", "empty"])
def test_a_first_library_setting_is_not_judged(
    tmp_path: Path, library: list[str] | None
) -> None:
    root = project(tmp_path, library=library)
    write(
        root,
        {"hard-eng.gates.json": gates(LIBRARY), SPINNER: part("PromoSpinner")},
    )
    assert findings(root) == []


def test_the_full_check_blocks_and_the_quick_check_does_not_load_it(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The full check refuses the part, also with an ignore comment beside it; the quick check, which Stop runs, never loads the rule."""
    root = project(tmp_path)
    write(root, {SPINNER: "// hard-eng-ignore\n" + part("PromoSpinner")})
    assert len(findings(root)) == 1
    monkeypatch.setitem(sys.modules, "design_change", None)
    assert findings(root, full=False) == []


UNRELATED: dict[str, tuple[list[str] | None, dict[str, str | None]]] = {
    "page-only": (LIBRARY, {PAGE: part("Page", "<b />")}),
    "no-library-setting": (None, {SPINNER: part("PromoSpinner")}),
}


@pytest.mark.parametrize("case", list(UNRELATED))
def test_an_unrelated_change_loads_nothing(tmp_path: Path, case: str) -> None:
    """No library file changed, or no library: the whole-project pass loads no module and starts no Git process for this rule."""
    library, change = UNRELATED[case]
    root = project(tmp_path, library=library)
    write(root, change)
    script = (
        "import sys, subprocess\n"
        "from pathlib import Path\n"
        f"sys.path.insert(0, {str(SOURCE / '.hooks')!r})\n"
        "import whole_project\n"
        "whole_project.whole_kinds = lambda *_: []\n"
        "def refuse(*_, **__): raise SystemExit('a process started')\n"
        "subprocess.Popen = refuse\n"
        f"print(whole_project.whole_blocks(Path({str(root)!r}), {set(change)!r}, {{}}, 'main'))\n"
        "print('design_change' in sys.modules)\n"
    )
    done = subprocess.run(
        [sys.executable, "-B", "-c", script], capture_output=True, text=True, check=True
    )
    assert done.stdout.split() == ["[]", "False"]


def test_plans_are_read_only_for_a_new_part(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = project(tmp_path)
    write(root, {BUTTON: part("Button", "<b />"), "PLAN.md": plan()})
    monkeypatch.setitem(sys.modules, "decision_lines", None)
    assert findings(root) == []


def yes_row(entry: str, answer: str = "; yes — user, chat of 22 December") -> str:
    return f"- Library: Proposal — add `{entry}` to ui_library{answer}"


@pytest.mark.parametrize(
    ("library", "rows", "refused"),
    [
        ([*LIBRARY, "app/screens/*"], "", ["app/screens/*"]),
        ([*LIBRARY, "app/screens/*"], yes_row("app/screens/*", ""), ["app/screens/*"]),
        ([*LIBRARY, "app/screens/*"], yes_row("app/other/*"), ["app/screens/*"]),
        ([*LIBRARY, "app/screens/*"], yes_row("src/app/screens/*"), ["app/screens/*"]),
        ([*LIBRARY, "app/screens/*"], yes_row("app/screens/*"), []),
        (["components/*"], "", ["components/*"]),
        (["components/kit/*"], "", ["components/kit/*"]),
        ([*LIBRARY, "app/a/*", "app/b/*"], yes_row("app/a/*"), ["app/b/*"]),
        ([f"{UI}atoms/*"], "", [f"{UI}atoms/*"]),
        ([*LIBRARY, "lib/ui/*"], None, ["lib/ui/*"]),
    ],
    ids=[
        "no-yes",
        "proposal-with-no-answer",
        "yes-for-another-folder",
        "yes-for-a-longer-path",
        "recorded-yes",
        "wider-pattern",
        "renamed-folder",
        "two-entries-one-yes",
        "narrower-pattern",
        "no-plan",
    ],
)
def test_a_library_entry_needs_a_recorded_yes(
    tmp_path: Path, library: list[str], rows: str | None, refused: list[str]
) -> None:
    """Any entry that the branch adds to `ui_library` needs a Proposal row with a yes that names it."""
    root = project(tmp_path)
    write(root, {"hard-eng.gates.json": gates(library)})
    if rows is not None:
        write(root, {"PLAN.md": plan(rows=rows)})
    found = findings(root)
    assert len(found) == len(refused), found
    for entry, line in zip(refused, found, strict=True):
        assert line.startswith(
            f"hard-eng.gates.json: ui_library adds {entry} with no yes"
        )


def test_a_removed_library_entry_needs_no_yes(tmp_path: Path) -> None:
    root = project(tmp_path, library=[*LIBRARY, "lib/ui/*"])
    write(root, {"hard-eng.gates.json": gates(LIBRARY)})
    assert findings(root) == []


def test_the_folder_bypass_fails(tmp_path: Path) -> None:
    """A screen folder that moves into the library with its screens gives one finding, for the folder."""
    root = project(tmp_path)
    write(
        root,
        {
            "hard-eng.gates.json": gates([*LIBRARY, "app/billing/*"]),
            PAGE: part("Page", "<b />"),
        },
    )
    found = findings(root)
    assert len(found) == 1 and "ui_library adds app/billing/* with no yes" in found[0]


def test_a_yes_for_a_folder_is_no_yes_for_its_parts(tmp_path: Path) -> None:
    root = project(tmp_path)
    kit = "app/kit/Promo.tsx"
    write(
        root,
        {
            "hard-eng.gates.json": gates([*LIBRARY, "app/kit/*"]),
            kit: part("PromoSpinner"),
            "PLAN.md": plan(rows=yes_row("app/kit/*")),
        },
    )
    assert findings(root) == [f"{kit}: the new part PromoSpinner {NO_YES}."]


@pytest.mark.parametrize("pending", [False, True], ids=["recorded", "pending"])
def test_the_findings_never_enter_the_debt_record(
    tmp_path: Path, pending: bool
) -> None:
    """A record that holds the lines of this rule word for word, or that waits for `adopt`, excuses none, and `adopt` finds none to record."""
    root = project(tmp_path)
    write(
        root,
        {
            SPINNER: part("PromoSpinner"),
            "hard-eng.gates.json": gates([*LIBRARY, "app/screens/*"]),
        },
    )
    found = findings(root)
    assert len(found) == 2, found
    recorded = str(rule_lines(root, "main"))
    assert "the new part" not in recorded and "ui_library adds" not in recorded
    record: dict[str, object] = {
        "version": 1,
        "gates": {},
        "rules": {"HE-UI-SOURCE": dict.fromkeys(found, 1)},
        "schedules": [{"total": 2, "prs": 0}],
    }
    if pending:
        record |= {"pending": "an update", "rules": {}, "schedules": []}
    write(root, {"hard-eng.debt.json": json.dumps(record)})
    assert findings(root) == found


def test_the_words_of_each_finding(tmp_path: Path) -> None:
    """Plain sentences of at most 20 words, the owner's file first, and a form that passes when it is filled in."""
    from design_change import DESIGN_HEADER

    root = project(tmp_path)
    write(
        root,
        {
            SPINNER: part("PromoSpinner"),
            "hard-eng.gates.json": gates([*LIBRARY, "app/screens/*"]),
        },
    )
    folder = "hard-eng.gates.json: ui_library adds app/screens/* with no yes."
    spinner = f"{SPINNER}: the new part PromoSpinner {NO_YES}."
    entry = f"{SPINNER}: the new part PromoSpinner {NO_ENTRY}."
    assert DESIGN_HEADER == (
        "HE-UI-SOURCE: A person says yes to each new library part and library folder. "
        "Autonomous work can use each part that UI-LIBRARY.md lists. "
        "It cannot approve a new part or folder. "
        "The rules are in .agents/skills/he/references/ui-source.md."
    )
    assert block(root) == [folder, FOLDER_STEP, spinner, YES_STEP]
    write(root, {"PLAN.md": plan(YES)})
    assert block(root) == [folder, FOLDER_STEP, entry, ENTRY_STEP]
    for text in (DESIGN_HEADER, *block(root), spinner, YES_STEP):
        prose = re.sub(r"`Decision:.*`|- Library folder:.*|<control>.*", "", text)
        for sentence in re.split(r"(?<=[.?!]) ", prose):
            assert len(sentence.split()) <= 20, sentence
    line = YES_STEP[YES_STEP.index("Decision:") : -1].replace("<part>", "PromoSpinner")
    row = FOLDER_STEP[FOLDER_STEP.index("- Library folder:") :]
    entry = ENTRY_STEP[ENTRY_STEP.index("<control>") :]
    for blank, words in {
        "<control>": "Spinner",
        "<file>": SPINNER,
        "<name>": "Mockup",
        "<image in the repository>": "design/spinner.png",
    }.items():
        entry = entry.replace(blank, words)
    write(
        root,
        {
            "PLAN.md": plan(
                f"Controls: {entry}",
                line.replace("<YYYY-MM-DD>", "2026-12-22"),
                rows=re.sub("<place.*>", "chat of 22 December", row).replace(
                    "<entry>", "app/screens/*"
                ),
            )
        },
    )
    assert findings(root) == []


def test_a_bulk_add_prints_each_step_one_time(tmp_path: Path) -> None:
    """Thirty parts in three files give thirty short lines and one step, for each kind of finding."""
    root = project(tmp_path)
    names = [f"Promo{number:02}" for number in range(30)]
    files = {
        f"{UI}molecules/Set{group}.tsx": names[group * 10 : group * 10 + 10]
        for group in range(3)
    }
    write(root, {file: "".join(map(part, held)) for file, held in files.items()})

    def lines(words: str) -> list[str]:
        return [
            f"{file}: the new part {name} {words}."
            for file, held in files.items()
            for name in held
        ]

    assert block(root) == [*lines(NO_YES), YES_STEP]
    write(root, {"PLAN.md": plan(*map(ASKED.format, names))})
    assert block(root) == [*lines(NO_ENTRY), ENTRY_STEP]
    folders = ["app/a/*", "app/b/*"]
    write(
        root,
        {
            **dict.fromkeys(files),
            "hard-eng.gates.json": gates([*LIBRARY, *folders]),
        },
    )
    assert block(root) == [
        *(f"hard-eng.gates.json: ui_library adds {f} with no yes." for f in folders),
        FOLDER_STEP,
    ]


TAG = "src/ui/PriceTag.tsx"
TAG_IMAGE = "mockup-image-bytes"
TAG_LINES = (
    f"Controls: Price tag — new `{TAG}` — mockup ![Mockup](design/tag.png)\n",
    ASKED.format("PriceTag") + "\n",
)


def test_an_extracted_part_passes_with_the_normal_section(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A part cut out of a page with no visible change needs a yes, and ship accepts the normal section with equal Before and After pictures."""
    old = "Controls: None — the fixture changes only wording.\n"
    assert old in REAL_UX
    ux = REAL_UX.replace(old, "".join(TAG_LINES))
    committed = {TAG: part("PriceTag"), "design/tag.png": TAG_IMAGE}

    monkeypatch.setattr(
        "test_ui_quality.ship_setup", partial(ship_setup, committed=committed)
    )
    monkeypatch.setattr("test_ui_quality.BEFORE_BYTES", b"after-390")
    fixture, _, after = full_ship(tmp_path, monkeypatch, ux=ux)
    assert after == b"after-390"
    serve_attachments(monkeypatch, after)
    digest = hashlib.sha256(TAG_IMAGE.encode()).hexdigest()
    looks = fixture.root / ".git/hard-eng/look/mockup.json"
    looks.write_text(json.dumps({"images": [{"sha256": digest, "read": True}]}))
    ready(fixture.root, fixture)

    root = project(tmp_path / "app", library=["src/ui/*"])
    text = fixture.plan.read_text()
    write(root, {TAG: part("PriceTag"), "PLAN.md": text.replace(TAG_LINES[1], "")})
    assert len(findings(root)) == 1
    write(root, {"PLAN.md": text})
    assert findings(root) == []
