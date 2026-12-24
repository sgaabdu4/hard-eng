"""HE-UI-SOURCE (#1718): `parts` gives the library parts and templates that fit a job in plain words."""

import shutil
import subprocess
import sys
from pathlib import Path

import pytest
from conftest import commit, init
from test_design_change import LIBRARY, UI, gates, part
from test_planned_update import write
from ui_library import FIXED_ROLES, index_text, read_index

from ui_parts import parts_text

SOURCE = Path(__file__).resolve().parents[1]
FIXED = sorted({names[0] for names in FIXED_ROLES.values()} - {"PageFrame"})
MORE = ("Button", "Select", "Switch", "DatePicker", "Skeleton", "Toast", "Dropzone")
MORE += ("Table", "Tabs", "Avatar", "Badge", "Tooltip", "TextField")
USES = {
    "ConfirmDialog": "Ask a person before a step that has no undo",
    "Button": "Start a step, also to delete or to confirm",
    "PageFrame": "The title, the actions and the body of a page",
}


def library(
    names: tuple[str, ...], uses: dict[str, str] | None = None
) -> dict[str, str]:
    """The files of a library with these parts, and its list with these use lines."""
    texts = {f"{UI}{name}.tsx": part(name) for name in names}
    old = {LIBRARY[0]: uses if uses is not None else USES}
    return texts | {"UI-LIBRARY.md": index_text(texts, LIBRARY, old)}


FULL = library((*FIXED, *MORE, "PageFrame"))


def first(job: str, texts: dict[str, str] | None = None) -> str:
    text, code = parts_text(texts or FULL, LIBRARY, job)
    assert code == 0
    return text.splitlines()[1].split()[1]


@pytest.mark.parametrize(
    ("names", "best"),
    [
        ((*FIXED, *MORE), "ConfirmDialog"),
        (("Button", "DeleteAccountButton", "Dialog"), "Dialog"),
        (("Button", "DeleteButton", "AlertDialog", "ConfirmLink"), "AlertDialog"),
        (("Button", "DeleteOrderModal", "DeleteList"), "DeleteOrderModal"),
        (("Card", "DetailDialog", "DeleteCard"), "DetailDialog"),
    ],
)
def test_confirm_a_delete_gives_the_dialog_first(
    names: tuple[str, ...], best: str
) -> None:
    """The dialog part stands before each other part, also before one that holds both words in its name, its use line and its variants."""
    loud = 'type P = { kind: "confirm" | "delete" };\nexport function ConfirmDeleteLink() {}\n'
    uses = USES | {
        "ConfirmDeleteLink": "Confirm a delete",
        "DeleteAccountButton": "Confirm and delete an account",
    }
    texts = library(names, uses) | {f"{UI}ConfirmDeleteLink.tsx": loud}
    assert first("confirm a delete", texts) == best
    assert first("Deleting an order: please CONFIRM", texts) == best


JOBS = {
    "remove a member": "ConfirmDialog",
    "sign in with a password": "PasswordField",
    "search orders": "SearchField",
    "show that nothing is here yet": "EmptyState",
    "tell that a field is wrong": "ErrorMessage",
    "open the details in a popup": "DetailDialog",
    "press to save": "Button",
    "choose a country": "Select",
    "switch alerts off": "Switch",
    "pick a date": "DatePicker",
    "wait while the orders load": "Skeleton",
    "notify a person of success": "Toast",
    "upload a photo file": "Dropzone",
    "compare columns": "Table",
    "navigation between tabs": "Tabs",
    "the status of an order": "Badge",
    "explain a word": "Tooltip",
    "type a name": "TextField",
}


@pytest.mark.parametrize(("job", "best"), JOBS.items(), ids=JOBS.keys())
def test_each_job_gives_its_part_first(job: str, best: str) -> None:
    assert first(job) == best


def test_the_output_holds_each_fact() -> None:
    """The parts best first, then the templates; each with its layer, use line, file and variants."""
    texts = library(("ConfirmDialog", "Dialog", "PageFrame", "AuthPageFrame"))
    texts[f"{UI}Dialog.tsx"] = (
        'type P = { size: "small" | "large" };\n' + texts[f"{UI}Dialog.tsx"]
    )
    text, code = parts_text(texts, LIBRARY, "confirm a delete on a page")
    assert code == 0
    assert text == (
        'Parts for "confirm a delete on a page", best first:\n'
        "1. ConfirmDialog (organism) — Ask a person before a step that has no undo\n"
        f"   File: {UI}ConfirmDialog.tsx\n"
        "2. Dialog (atom) — no use line in UI-LIBRARY.md\n"
        f"   File: {UI}Dialog.tsx. Variants: small, large\n"
        "Templates, best first:\n"
        "1. PageFrame (template) — The title, the actions and the body of a page\n"
        f"   File: {UI}PageFrame.tsx\n"
        "2. AuthPageFrame (template) — no use line in UI-LIBRARY.md\n"
        f"   File: {UI}AuthPageFrame.tsx"
    )


def test_a_part_that_the_list_does_not_hold_yet_is_found() -> None:
    """The parts come from the code, so a missing or old list hides none, and a moved layer counts."""
    texts = library(("Button", "PageFrame"))
    texts[f"{UI}ConfirmDialog.tsx"] = part("ConfirmDialog")
    assert first("confirm a delete", texts) == "ConfirmDialog"
    assert first("confirm a delete", texts | {"UI-LIBRARY.md": ""}) == "ConfirmDialog"
    moved = texts["UI-LIBRARY.md"].replace("### atom", "### template")
    assert read_index(moved)
    text, _ = parts_text(texts | {"UI-LIBRARY.md": moved}, LIBRARY, "press")
    assert "Button (template)" in text.partition("Templates, best first:")[2]


def test_each_other_case_has_its_line() -> None:
    """No setting, no part, no fit, no template and more parts than the limit."""
    assert parts_text(FULL, [], "press") == (
        "No shared library: hard-eng.gates.json has no `ui_library`.",
        1,
    )
    assert parts_text({"README.md": "x\n"}, LIBRARY, "press") == (
        "No part found in the files of `ui_library`.",
        1,
    )
    text, code = parts_text(FULL, LIBRARY, "zebra")
    assert code == 0
    assert text.startswith(
        'No part fits the words "zebra". Read UI-LIBRARY.md for each part.\n'
        "Templates, best first:\n1. PageFrame"
    )
    text, code = parts_text(library(("Button",)), LIBRARY, "press")
    assert (text.splitlines()[-1], code) == ("No template in the library.", 0)
    many = library(tuple(f"Blue{letter}Button" for letter in "ABCDEFGHIJ"))
    text, _ = parts_text(many, LIBRARY, "press")
    assert "2 more not shown. Read UI-LIBRARY.md." in text.splitlines()
    assert "8. BlueHButton" in text
    assert "BlueIButton" not in text


def test_small_words_and_endings_change_nothing() -> None:
    assert parts_text(FULL, LIBRARY, "the of a to")[0].startswith("No part fits")
    for job in ("delete", "deletes", "deleted", "deleting"):
        assert first(job) == "ConfirmDialog"
    entries = library(("Row", "DeliveryRow"), {})
    assert first("deliveries", entries) == "DeliveryRow"
    assert first("delivery", entries) == "DeliveryRow"


def test_the_command_runs_from_the_command_line(tmp_path: Path) -> None:
    """The real command in a project, with sockets off and no agent program on PATH; quotes round the job are optional."""
    root = tmp_path / "app"
    init(root)
    shutil.copytree(
        SOURCE / ".hooks",
        root / ".hooks",
        ignore=shutil.ignore_patterns("__pycache__"),
    )
    write(root, {**FULL, "hard-eng.gates.json": gates(LIBRARY)})
    commit(root, "base")
    run = (
        "import runpy, socket, sys\nsocket.socket.connect = None\n"
        "sys.path.insert(0, '.hooks')\nsys.argv = ['.hooks/hard-eng.py', *sys.argv[1:]]\n"
        "runpy.run_path('.hooks/hard-eng.py', run_name='__main__')\n"
    )
    for job in (["confirm  a delete"], ["confirm", "a", "delete"]):
        done = subprocess.run(
            [sys.executable, "-c", run, "parts", *job],
            cwd=root,
            env={"PATH": "/usr/bin:/bin"},
            capture_output=True,
            text=True,
            check=False,
        )
        assert done.returncode == 0, done.stderr
        assert done.stdout.startswith(
            'Parts for "confirm a delete", best first:\n1. ConfirmDialog'
        )
