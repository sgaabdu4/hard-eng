"""HE-UI-SOURCE (#1718): a plan that nobody can read, or a plan with code blocks, changes no result of the check."""

import json
import os
import subprocess
import sys
from pathlib import Path

import pytest
from conftest import commit, git
from test_design_change import (
    ENTRY,
    LIBRARY,
    PAGE,
    SOURCE,
    SPINNER,
    YES,
    findings,
    gates,
    part,
    project,
)
from test_design_yes import (
    NO_SPINNER_YES,
    OTHER,
    PARENT,
    SPINNER_FILES,
    STEP,
    document,
    look_at_the_picture,
    step,
)

CHECK = """
import sys
from pathlib import Path
hooks, stage = sys.argv[1:]
sys.path.insert(0, hooks)
import gate_config, gate_runner
gate_runner.ROOT = Path.cwd()
gate_config.load_groups = lambda *_, **__: []
gate_runner.provision_tools = gate_runner.judge_settings = lambda *_: None
gate_runner.run_gates = lambda *_: print("the gates ran") is not None
sys.exit(gate_runner.check(base="main", plan_stage=stage))
"""
LATER, UNDER = "features/later/PLAN.md", "features/billing/later/PLAN.md"
CONTEXT = "## Repository context\n"
SCREENS = "UI files found at components/ui/atoms/Button.tsx; add them to ui_paths."
BYTES = "'utf-8' codec can't decode byte 0xff"
TWO = "plan needs one 'Parent:' line at most"
EMPTY = "'Parent:' needs the parent plan's path"
Plans = dict[str, str | bytes]


def no_text(plan: str) -> bytes:
    return plan.encode() + b"\n\xff\xfe\n"


def with_context(plan: str, text: str) -> str:
    assert CONTEXT in plan
    return plan.replace(CONTEXT, f"{CONTEXT}{text}\n")


def spinner_branch(tmp_path: Path, held: Plans, now: Plans) -> Path:
    """A project with no other fault than its screen setting; the branch adds the spinner and these plans, and the picture has a `look` record."""
    config = json.loads(gates(LIBRARY))
    config["shipping"]["ui_paths"] = []
    root = project(
        tmp_path,
        {
            **SPINNER_FILES,
            "hard-eng.gates.json": json.dumps(
                {"version": 1, "shared": [], "packages": [], **config}
            ),
        },
    )

    def put(files: Plans) -> None:
        for name, text in files.items():
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            raw = text if isinstance(text, bytes) else text.encode()
            (root / name).write_bytes(raw)

    git(root, "switch", "-q", "main")
    (root / PAGE).unlink()
    put(held)
    commit(root, "plans")
    git(root, "switch", "-qC", "task")
    put({SPINNER: part("PromoSpinner"), **now})
    look_at_the_picture(root)
    commit(root, "a spinner")
    return root


def check_run(
    root: Path, stage: str, hooks: Path = SOURCE / ".hooks"
) -> tuple[int, bool, list[str]]:
    """The exit code of the whole check, whether its gates ran, and what it refused; a crash is its last line."""
    env = {name: value for name, value in os.environ.items() if name[:7] != "GITHUB_"}
    done = subprocess.run(
        [sys.executable, "-B", "-c", CHECK, str(hooks), stage],
        cwd=root,
        env=env | {"CI": "1"},
        capture_output=True,
        text=True,
        check=False,
    )
    lines = done.stderr.splitlines()
    said = [line[10:] for line in lines if line.startswith("Hard Eng: ")]
    if "Traceback" in done.stderr:
        said.append(lines[-1])
    cut = [line.partition(" in position ")[0] for line in said]
    return done.returncode, "the gates ran" in done.stdout, cut


def family(name: str, stage: str) -> tuple[Plans, Plans]:
    """The plans on the base and the plans that the branch writes."""
    tick = "x" if stage == "Complete" else " "
    own = document(YES, stage, tick=tick)
    where, _, fault = name.partition(": ")
    if where in {"root", "epic"}:
        above, below = ("PLAN.md", LATER) if where == "root" else (PARENT, UNDER)
        draft = document(status="Draft", parent=above)
        line = f"Parent: {above}\n"
        text: str | bytes = {
            "bytes": no_text(draft),
            "two parents": draft.replace(line, line * 2),
            "empty parent": draft.replace(line, "Parent:\n"),
        }[fault]
        done: Plans = {OTHER: own} if stage == "Complete" else {}
        return {below: text}, {above: document(YES), **done}
    if name == "bytes at the branch point":
        return {PARENT: no_text(own)}, {PARENT: own}
    if name == "bytes on disk":
        return {}, {PARENT: no_text(own)}
    block = (
        "````text\n```\ncode\n````" if where == "four" else "```npm test``` starts it."
    )
    if fault == "own":
        return {}, {PARENT: with_context(own, block)}
    child = with_context(step(status=stage), block)
    parent = with_context(document(YES, tick=tick), block)
    return {PARENT: with_context(document(YES), block)}, {STEP: child, PARENT: parent}


FAMILIES: dict[str, list[str]] = {
    "root: bytes": [BYTES],
    "root: two parents": [TWO],
    "root: empty parent": [EMPTY],
    "epic: bytes": [BYTES],
    "epic: two parents": [TWO],
    "epic: empty parent": [EMPTY],
    "bytes at the branch point": [],
    "four: own": [],
    "four: landed": [],
    "span: own": [],
    "span: landed": [],
}


@pytest.mark.parametrize("stage", ["Ready", "Complete"])
@pytest.mark.parametrize("name", list(FAMILIES))
def test_a_plan_changes_no_result_of_the_check(
    tmp_path: Path, name: str, stage: str
) -> None:
    """Each expected value is the result of the same run on the base of this branch, 960d8173b."""
    root = spinner_branch(tmp_path, *family(name, stage))
    assert check_run(root, stage) == (1, True, [*FAMILIES[name], SCREENS])


@pytest.mark.parametrize("stage", ["Ready", "Complete"])
def test_a_changed_plan_with_no_text_reaches_the_gates(
    tmp_path: Path, stage: str
) -> None:
    """The base stops after the gates, where it counts the skipped tests of the plan."""
    root = spinner_branch(tmp_path, *family("bytes on disk", stage))
    code, gates_ran, said = check_run(root, stage)
    assert (code, gates_ran, said[:2]) == (1, True, [BYTES, SCREENS])
    assert "HE-UI-SOURCE" not in str(said)


def test_a_new_part_with_no_yes_is_found_beside_an_old_plan_with_no_text(
    tmp_path: Path,
) -> None:
    root = spinner_branch(tmp_path, {PARENT: no_text(document())}, {PARENT: document()})
    assert findings(root) == NO_SPINNER_YES


@pytest.mark.parametrize(
    ("text", "hidden"),
    [
        (f"```\n{ENTRY}\n```", True),
        (f"````\n```\n{ENTRY}\n````", True),
        (f"~~~~ md\n~~~\n{ENTRY}\n~~~~~", True),
        (f"```\n``` text\n{ENTRY}\n```", True),
        (f"```\n~~~\n{ENTRY}\n```", True),
        (f"```\n{ENTRY}", True),
        (f"```\ncode\n`````\n{ENTRY}", False),
        (f"~~~ a `b`\ncode\n~~~\n{ENTRY}", False),
        (f"```npm test``` starts it.\n{ENTRY}", False),
        (f"``` a `b` c\n{ENTRY}", False),
        (f"Use ``` here.\n{ENTRY}", False),
        (f"```\r\ncode\r\n```\r\n{ENTRY}", False),
    ],
    ids=[
        "three",
        "three-in-four",
        "tildes-and-a-longer-end",
        "end-with-words-is-no-end",
        "other-mark-is-no-end",
        "no-end",
        "longer-end",
        "tilde-block-with-a-backtick-word",
        "span-at-the-line-start",
        "backtick-in-the-opening-line",
        "marks-inside-a-line",
        "windows-line-ends",
    ],
)
def test_which_lines_stand_in_a_code_block(
    tmp_path: Path, text: str, hidden: bool
) -> None:
    """A yes and an entry after the end of a block count; an entry inside a block does not."""
    now = document(entry="").replace("\nCapture:", f"\n{text}\nCapture:", 1)
    now = now.replace("## ux_reference\n", f"## ux_reference\n{YES}\n")
    root = spinner_branch(tmp_path, {}, {PARENT: now})
    found = findings(root)
    assert len(found) == int(hidden), found


def test_a_landed_yes_after_a_code_block_counts_with_windows_line_ends(
    tmp_path: Path,
) -> None:
    landed = with_context(document(YES), "```\ncode\n```").replace("\n", "\r\n")
    root = spinner_branch(tmp_path, {PARENT: landed}, {STEP: step()})
    assert findings(root) == []
