"""In the second look of a Stop no Hard Eng code reads a taken plan: a trace of file opens, folder scans and Git listings, with no list of allowed readers."""

import subprocess
from pathlib import Path

import pytest
from conftest import commit, git
from stop_trace import Traced, traced_stop
from test_plan_parent import with_parent
from test_swift import write
from test_taken_plans import (
    DONE,
    EPIC,
    LINES,
    NOTES,
    OWN,
    RULES,
    SMALL,
    SPOKEN,
    STEP,
    TAKEN,
    plan,
    project,
    started,
)

MARKER = "Only this taken plan holds this line."
SPEAKS = "\n".join([MARKER, *LINES.values(), *SPOKEN.values()])
HIDDEN = {
    TAKEN: plan("Ready", first=SPEAKS),
    STEP: with_parent(plan("Ready", first=MARKER), EPIC),
}
SCREEN = "web/src/App.tsx"
JAVASCRIPT = {
    "environments/staging.json": '{"API_URL": "https://staging.example.test"}\n',
    SCREEN: "export const App = () => <p>One</p>;\n",
}


def readers(root: Path, turn: Traced) -> set[str]:
    """Each Hard Eng function that opened a hidden plan, scanned its folder, or got its name or its text from Git while it was hidden."""
    found = set()
    for event in turn.events:
        if not event.hidden:
            continue
        near = " < ".join(event.functions[:5]) or event.process
        if event.kind in {"open", "folder"}:
            path = Path(event.detail)
            path = path if path.is_absolute() else root / path
            names = {root / name for name in HIDDEN}
            if path in names | {name.parent for name in names}:
                found.add(f"{near}: {event.kind} {path.relative_to(root)}")
        elif event.git and "--batch" not in event.detail:
            again = subprocess.run(
                event.command,
                cwd=event.folder,
                stdin=subprocess.DEVNULL,
                capture_output=True,
                check=False,
            )
            shown = again.stdout.decode(errors="replace")
            if any(word in shown for word in (MARKER, *HIDDEN)):
                found.add(f"{near}: {event.detail}")
    return found


def branch(root: Path, tree: str) -> None:
    """The helper branch with the hidden plans and the work of this tree, and its session `one`."""
    javascript = tree == "a JavaScript project"
    project(root, RULES | (JAVASCRIPT if javascript else {}))
    if tree == "a session from the base branch":
        started(root)
    git(root, "switch", "-qc", "parent")
    write(root, NOTES | HIDDEN)
    commit(root, "the parent work")
    git(root, "switch", "-qc", "helper")
    if tree != "a session from the base branch":
        started(root)
    if tree == "two sessions":
        started(root, "two")
    write(root, SMALL | {OWN: DONE, EPIC: DONE})
    if javascript:
        write(root, {SCREEN: "export const App = () => <p>Two</p>;\n"})
    if tree == "a merge in progress":
        git(root, "switch", "-qc", "side", "main")
        write(root, {"side.txt": "a side file\n"})
        git(root, "add", "side.txt")
        git(root, "commit", "-qm", "the side work")
        git(root, "switch", "-q", "helper")
        git(root, "merge", "-q", "--no-commit", "--no-ff", "side")


TREES = (
    "a Python project",
    "a JavaScript project",
    "a merge in progress",
    "a session from the base branch",
    "two sessions",
)


def second_look(turn: Traced) -> set[str]:
    """The processes that worked while the taken plans were hidden."""
    return {event.process for event in turn.events if event.hidden}


@pytest.mark.parametrize("tree", TREES)
def test_only_the_two_named_readers_see_a_taken_plan(tmp_path: Path, tree: str) -> None:
    """The two readers, the search for the taken plans and the search for the parents that own steps name, end before a plan is hidden."""
    root = tmp_path / "project"
    branch(root, tree)
    turn = traced_stop(root, "one", tmp_path / "trace")
    assert second_look(turn) == {"hook", "second check"}
    assert readers(root, turn) == set()
    assert turn.verdict == "passes", turn.words


@pytest.mark.parametrize(
    ("module", "named"),
    [
        ("requirement_registry", "requirement_registry."),
        ("plans", "plans."),
    ],
    ids=["one scan", "the plan list"],
)
def test_the_guard_names_a_reader_that_asks_git_itself(
    tmp_path: Path, module: str, named: str
) -> None:
    root = tmp_path / "project"
    branch(root, "a Python project")
    code = root / f".hooks/{module}.py"
    own = code.read_text().replace("*left_out()", "*()")
    assert own != code.read_text()
    code.write_text(own)
    found = readers(root, traced_stop(root, "one", tmp_path / "trace"))
    assert any(named in each for each in found), found
