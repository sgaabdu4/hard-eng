"""HE-UI-SOURCE (#1718): the design check reads each plan as the plan check reads it, and a plan that nobody can read changes no result."""

import ast
import json
import os
import random
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

import pytest
from conftest import commit, git
from decision_lines import scan_decisions
from plan_controls import control_entries
from plans import _parse_sections
from test_design_change import (
    ASKED,
    ENTRY,
    HEADER,
    LIBRARY,
    NO_ENTRY,
    NO_YES,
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
NOT_UTF8 = "{}: is not valid UTF-8"
TWO = "plan needs one 'Parent:' line at most"
EMPTY = "'Parent:' needs the parent plan's path"
Plans = dict[str, str | bytes]
BLOCKS = {
    "four spaces": "    ```",
    "tab": "\t```",
    "four spaces in three marks": "```\n    ```\ncode\n```",
    "tab in three marks": "```\n\t```\ncode\n```",
    "four spaces in four marks": "````\n    ````\ncode\n````",
    "four spaces in tildes": "~~~\n    ~~~\ncode\n~~~",
    "two lines with four spaces": "```\n    ```\n    ```\n```",
    "three marks in four": "````text\n```\ncode\n````",
    "word line": "```npm test``` starts it.",
    "plain": "```\ncode\n```",
    "longer end": "```\ncode\n`````",
    "end with words": "```\n``` text\ncode\n```",
    "tildes in backticks": "```\n~~~\ncode\n```",
    "no end": "```\ncode",
    "marks inside a line": "Use ``` here.",
}
HIDING = ["no end"]
SHOWN = [
    "four spaces",
    "tab",
    "four spaces in three marks",
    "tab in three marks",
    "four spaces in four marks",
    "four spaces in tildes",
    "three marks in four",
    "word line",
]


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
                {
                    "version": 1,
                    "shared": [{"name": "suite", "command": ["pytest"]}],
                    "packages": [],
                    **config,
                }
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
    cut = [line.partition(" (byte ")[0] for line in said]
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
    block = BLOCKS[where]
    if fault == "own":
        return {}, {PARENT: with_context(own, block)}
    child = with_context(step(status=stage), block)
    parent = with_context(document(YES, tick=tick), block)
    return {PARENT: with_context(document(YES), block)}, {STEP: child, PARENT: parent}


FAMILIES: dict[str, list[str]] = {
    "root: bytes": [NOT_UTF8.format(LATER)],
    "root: two parents": [TWO],
    "root: empty parent": [EMPTY],
    "epic: bytes": [NOT_UTF8.format(UNDER)],
    "epic: two parents": [TWO],
    "epic: empty parent": [EMPTY],
    "bytes at the branch point": [],
    "plain: own": [],
    "plain: landed": [],
    "two lines with four spaces: own": [],
    "two lines with four spaces: landed": [],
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
@pytest.mark.parametrize("where", ["own", "landed"])
@pytest.mark.parametrize("block", HIDING)
def test_a_yes_that_the_plan_check_does_not_read_is_no_yes(
    tmp_path: Path, block: str, where: str, stage: str
) -> None:
    """The known limit: these fence marks hide the rest of the plan from the plan check, so its yes line counts for neither check. The gates still run."""
    root = spinner_branch(tmp_path, *family(f"{block}: {where}", stage))
    code, gates_ran, said = check_run(root, stage)
    assert (code, gates_ran, said[0], len(said)) == (1, True, SCREENS, 2)
    assert said[1].startswith(HEADER)


@pytest.mark.parametrize("stage", ["Ready", "Complete"])
@pytest.mark.parametrize("where", ["own", "landed"])
@pytest.mark.parametrize("block", SHOWN)
def test_a_yes_after_a_block_that_a_viewer_closes_counts(
    tmp_path: Path, block: str, where: str, stage: str
) -> None:
    root = spinner_branch(tmp_path, *family(f"{block}: {where}", stage))
    assert check_run(root, stage) == (1, True, [SCREENS])


@pytest.mark.parametrize("stage", ["Ready", "Complete"])
def test_a_changed_plan_with_no_text_reaches_the_gates(
    tmp_path: Path, stage: str
) -> None:
    """The base stops after the gates, where it counts the skipped tests of the plan."""
    root = spinner_branch(tmp_path, *family("bytes on disk", stage))
    code, gates_ran, said = check_run(root, stage)
    assert (code, gates_ran, said[:2]) == (1, True, [NOT_UTF8.format(PARENT), SCREENS])
    assert "HE-UI-SOURCE" not in str(said)


def test_a_new_part_with_no_yes_is_found_beside_an_old_plan_with_no_text(
    tmp_path: Path,
) -> None:
    root = spinner_branch(tmp_path, {PARENT: no_text(document())}, {PARENT: document()})
    assert findings(root) == NO_SPINNER_YES


def read_by_the_plan_check(text: str) -> tuple[set[str], list[str]]:
    """The `Decision:` lines and the `Controls:` entries that the plan check reads in this plan, from the owner of each."""
    section = _parse_sections(text, allow_placeholders=True)[0].get("ux_reference", "")
    return {line for _, line, _ in scan_decisions(text)}, control_entries(section) or []


def expected(
    yes_plan: str, entry_plan: str, name: str = "PromoSpinner", file: str = SPINNER
) -> list[str]:
    """The finding for a new part when the check uses exactly those lines."""
    if ASKED.format(name) not in read_by_the_plan_check(yes_plan)[0]:
        return [f"{file}: the new part {name} {NO_YES}."]
    entries = read_by_the_plan_check(entry_plan)[1]
    if any(f"new `{file}`" in entry for entry in entries):
        return []
    return [f"{file}: the new part {name} {NO_ENTRY}."]


@pytest.mark.parametrize("landed", [False, True], ids=["own", "landed"])
@pytest.mark.parametrize("place", ["context", "section"])
@pytest.mark.parametrize("block", list(BLOCKS))
def test_which_lines_stand_in_a_code_block(
    tmp_path: Path, block: str, place: str, landed: bool
) -> None:
    """The yes and the entry stand after these lines; the design check uses the lines that the plan check reads, also when a Markdown viewer shows the block another way."""

    def after(plan: Callable[..., str], line: str) -> str:
        if place == "context":
            return with_context(plan(line), BLOCKS[block])
        return plan(line, entry=f"{BLOCKS[block]}\n{ENTRY}")

    if landed:
        parent, child = after(document, YES), after(step, "")
        root = spinner_branch(tmp_path, {PARENT: parent}, {STEP: child})
        assert findings(root) == expected(parent, child)
    else:
        own = after(document, YES)
        assert findings(spinner_branch(tmp_path, {}, {PARENT: own})) == expected(
            own, own
        )


def fence_lines(rng: random.Random) -> str:
    """Up to four lines, most of them fence marks: 3 to 5 marks after 0 to 8 spaces or a tab."""
    lines: list[str] = []
    for _ in range(rng.randrange(5)):
        indent = rng.choice(["\t", *(" " * width for width in range(9))])
        mark = rng.choice("`~") * rng.randint(3, 5)
        tail = rng.choice(["", "", "", " text", "npm test``` starts it."])
        lines.append(rng.choice([f"{indent}{mark}{tail}"] * 3 + ["code"]))
    return "\n".join(lines)


def test_generated_plans_are_read_as_the_plan_check_reads_them(tmp_path: Path) -> None:
    """300 plans, each with its own new part: 200 hold the yes themselves, and for 100 it landed in the parent."""
    rng = random.Random(1718)
    held: Plans = {}
    now: Plans = {}
    wanted: list[str] = []
    for number in range(300):
        name = f"Part{number}"
        file = f"components/ui/organisms/{name}.tsx"
        entry = f"{fence_lines(rng)}\n{ENTRY.replace(SPINNER, file)}"
        line = f"{fence_lines(rng)}\n{ASKED.format(name)}\n{fence_lines(rng)}"
        above = f"features/plan{number}/PLAN.md"
        text = with_context(document(line, entry=entry), fence_lines(rng))
        child = text
        now[file] = part(name)
        if number < 200:
            now[above] = text
        else:
            held[above] = text
            child = document(parent=above, entry=entry)
            now[f"features/plan{number}/step/PLAN.md"] = child
        wanted += expected(text, child, name, file)
    root = spinner_branch(tmp_path, held, {**now, PARENT: document(YES)})
    assert 50 < len(wanted) < 250
    assert sorted(findings(root)) == sorted(wanted)


def test_the_design_check_has_no_reader_of_code_blocks() -> None:
    """The owners decide which lines are plan lines, so the module holds one pattern, the form of a yes, and no fence mark."""
    tree = ast.parse((SOURCE / ".hooks/design_change.py").read_text())
    patterns = [
        ast.unparse(node.targets[0])
        for node in ast.walk(tree)
        if isinstance(node, ast.Assign) and "re.compile(" in ast.unparse(node.value)
    ]
    words = [
        node.value
        for node in ast.walk(tree)
        if isinstance(node, ast.Constant) and isinstance(node.value, str)
    ]
    assert patterns == ["YES_FORM"]
    assert not [word for word in words if "```" in word or "~" in word]


def test_a_landed_yes_after_a_code_block_counts_with_windows_line_ends(
    tmp_path: Path,
) -> None:
    landed = with_context(document(YES), "```\ncode\n```").replace("\n", "\r\n")
    root = spinner_branch(tmp_path, {PARENT: landed}, {STEP: step()})
    assert findings(root) == []
