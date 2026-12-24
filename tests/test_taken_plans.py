"""A Stop leaves out the plans that a branch took unchanged from another branch: its answer is the one of the tree without them."""

import fcntl
import json
import re
import subprocess
import sys
from collections import Counter
from collections.abc import Callable
from pathlib import Path
from typing import NamedTuple

import agent_hooks
import project_files
import pytest
from change_size import size_verdict
from conftest import (
    SOURCE,
    add_origin,
    commit,
    draft_plan,
    git,
    init,
    plan_document,
    secrets_gates,
)
from gate_config import JsonObject
from test_plan_parent import with_parent
from test_planned_update import ENTRIES, GAINS, LOCK, manifest
from test_planned_update import KEPT as OWES_NOTHING
from test_plans import install_native_hooks
from test_swift import write

QUICK = (
    "Hard Eng: quick checks passed; the full check runs the tests and the other gates."
)
PLANNED = (
    "Hard Eng: planning checks passed — ready for build within the authorized scope."
)
NEEDS_COMPLETE = "plan is Ready; this check requires Complete"
TAKEN = "features/taken/PLAN.md"
OTHER = "features/other/PLAN.md"
OWN = "features/own/PLAN.md"
EPIC = "features/epic/PLAN.md"
STEP = "features/epic/step-1/PLAN.md"
OWN_STEP = "features/epic/step-2/PLAN.md"
SMALL = {"a.py": "value = 2\n"}
BIG = {"b.py": "".join(f"value_{n} = {n}\n" for n in range(180))}
NOTES = {"NOTES.md": "# Notes\n"}
DONE = plan_document()
type Files = dict[str, str]


def plan(status: str, result: str = "Passed", first: str = "") -> str:
    """A plan with this status and this Verification result; `first` is the first line of its Outcome part."""
    text = DONE.replace("Status: Complete", f"Status: {status}")
    text = text.replace(
        "## Verification\nResult: Passed", f"## Verification\nResult: {result}"
    )
    scope = "## Outcome + scope\n"
    return text.replace(scope, f"{scope}{first}\n" if first else scope)


def project(root: Path, files: dict[str, str], gate: str = "") -> Path:
    """A project with one gate, whose base origin holds."""
    root.parent.mkdir(parents=True, exist_ok=True)
    init(root)
    install_native_hooks(root, gate)
    gates = root / "hard-eng.gates.json"
    config = json.loads(gates.read_text())
    config["shared"][0]["role"] = "lint"
    gates.write_text(json.dumps(config))
    (root / ".git/info/exclude").write_text(".hard-eng/\n__pycache__/\ncoverage/\n")
    write(root, {"a.py": "value = 1\n"} | files)
    commit(root, "the base")
    add_origin(root)
    git(root, "fetch", "-q", "origin")
    return root


def started(root: Path, name: str = "one") -> JsonObject:
    payload: JsonObject = {"session_id": name}
    assert agent_hooks.record_session(root, payload)
    return payload


def helper(root: Path, parent: dict[str, str]) -> JsonObject:
    """The `helper` branch, made from a `parent` branch that holds these files, and its new session."""
    git(root, "switch", "-qc", "parent")
    write(root, NOTES | parent)
    commit(root, "the parent work")
    git(root, "switch", "-qc", "helper")
    return started(root)


def from_another_checkout(root: Path, parent: dict[str, str]) -> None:
    """The `helper` branch, made from a `parent` branch that another checkout of the project committed."""
    other = root.parent / "parent"
    git(root, "worktree", "add", "-q", "-b", "parent", str(other))
    write(other, parent)
    commit(other, "the parent work")
    git(root, "switch", "-qc", "helper", "parent")


def moves_so_far(root: Path) -> int:
    """How many moves the log of this checkout holds, so that no commit in it counts as one of the session."""
    folder = Path(git(root, "rev-parse", "--absolute-git-dir"))
    return len((folder / "logs/HEAD").read_text().splitlines())


ALSO = "the turn is also refused without the plans that this branch took unchanged"


class Answer(NamedTuple):
    verdict: str
    words: str


def same_answer(shown: Answer, without: Answer) -> bool:
    """Whether a Stop answers as without the taken plans. A turn that both looks refuse shows the first refusal and all that Stop says without the taken plans."""
    found = without.words.partition("\n\nVerification failed;")[0]
    both = shown.verdict == without.verdict == "blocks" and found in shown.words
    return shown == without or both


def stop(root: Path, payload: JsonObject, agent: str = "claude") -> Answer:
    """What Stop answers; times, paths, commit IDs and the memory note are left out, because they differ from run to run, and so are the lines of the gates that passed, which the second look does not run again."""
    shown = agent_hooks.completion(root, payload, agent)
    words = str(shown.get("reason") or shown.get("systemMessage"))
    words = re.sub(r"(?s)Gate peak memory .*?\n}\n?", "", words.replace(str(root), "R"))
    words = re.sub(r"\d+\.\d+s|\b[0-9a-f]{7,40}\b", "X", words)
    words = re.sub(r"(?m)^(?:CHECK|OUTPUT|PASS) .*\n", "", words)
    return Answer("blocks" if shown.get("decision") == "block" else "passes", words)


class Tree(NamedTuple):
    """The files of the base, those that the parent branch adds, and the work of the helper branch."""

    taken: dict[str, str]
    work: dict[str, str]
    base: dict[str, str]


def answers(folder: Path, tree: Tree, agent: str = "claude") -> tuple[Answer, Answer]:
    """The answer of a Stop with the taken plans, and on the same tree without them."""
    found = []
    sides: dict[str, dict[str, str]] = {"with": tree.taken, "without": {}}
    for name, taken in sides.items():
        root = project(folder / name / "project", tree.base)
        payload = helper(root, taken)
        write(root, tree.work)
        found.append(stop(root, payload, agent))
    return found[0], found[1]


def made(root: Path, how: str, monkeypatch: pytest.MonkeyPatch) -> Path:
    """The branch that the row makes from `parent`, or `parent` made again."""
    tip = git(root, "rev-parse", "parent")
    if how == "worktree":
        other = root.parent / "helper"
        git(root, "worktree", "add", "-q", "-b", "helper", str(other))
        return other
    if how.startswith("again"):
        git(root, "push", "-q", "origin", "parent")
        git(root, "branch", "second")
        git(root, "switch", "-q", "--detach")
        git(root, "branch", "-qD", "parent")
        start = "origin/parent" if how == "again-from-name" else tip
        git(root, "switch", "-qc", "parent", start)
        return root
    if how == "own":
        return root
    if how != "head":
        git(root, "switch", "-q", "main")
    if how == "pushed-later":
        monkeypatch.setenv("GIT_COMMITTER_DATE", "2026-01-02T00:00:00Z")
    source = {"commit": [tip], "name": ["parent"], "pushed-later": ["parent"]}
    git(root, "switch", "-qc", "helper", *source.get(how, ["parent"][how == "head" :]))
    monkeypatch.delenv("GIT_COMMITTER_DATE", raising=False)
    if how == "pushed-later":
        git(root, "push", "-q", "origin", "helper")
    if how == "source-deleted":
        git(root, "branch", "-qD", "parent")
    if how == "no-record":
        (root / ".git/logs/refs/heads/helper").unlink()
    return root


def branch_stop(folder: Path, how: str, monkeypatch: pytest.MonkeyPatch) -> Answer:
    """The first Stop on that branch, after one code change and no plan change."""
    root = project(folder / "project", {})
    git(root, "switch", "-qc", "parent")
    write(root, NOTES | {TAKEN: plan("Ready")})
    commit(root, "the parent work")
    root = made(root, how, monkeypatch)
    payload = started(root)
    write(root, SMALL)
    return stop(root, payload)


@pytest.mark.parametrize("how", ["name", "head", "commit", "worktree", "pushed-later"])
def test_a_stop_does_not_ask_a_branch_to_complete_a_plan_that_it_took(
    tmp_path: Path, how: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    assert branch_stop(tmp_path, how, monkeypatch) == ("passes", QUICK)


PROJECT, HARD_ENG = "REQ", "HE"
LIVE, OLD_ID, MISSING = (
    f"{PROJECT}-{name}" for name in ("ONE-01", "OLD-01", "MISSING-99")
)
SHIPPED = f"{HARD_ENG}-FIXTURE-ROW"
RULE = "Each saved record of the project keeps the date of its last change."
REGISTRY = f"""# Requirements

## {LIVE}
Status: Active
Proof: guidance

{RULE}

No check because: a person reads it
Example: a record with no date

## {OLD_ID}
Status: Retired — use {LIVE}
"""
HE_FILE = ".agents/skills/he/references/requirements.md"
HE_TEXT = (SOURCE / HE_FILE).read_text()
HE_RULE = "A pull request holds at most the commits that its host can rebase in one go."
RULES = {
    "docs/requirements.md": REGISTRY,
    HE_FILE: f"{HE_TEXT}\n## {SHIPPED}\nProof: guidance\n\n{HE_RULE}\n\nNo check because: a fixture\nExample: a long request\n",
    "AGENTS.md": f"{(SOURCE / 'AGENTS.md').read_text()}\n- Dates: {LIVE}. Commits: {SHIPPED}.\n",
}
LINES = {
    "unknown ID": f"It follows {MISSING}.",
    "retired ID": f"It follows {OLD_ID}.",
    "copied project sentence": RULE,
    "copied Hard Eng sentence": HE_RULE,
}


@pytest.mark.parametrize("work", [SMALL, SMALL | {OWN: DONE}], ids=["small", "own"])
@pytest.mark.parametrize("status", ["Ready", "Complete"])
@pytest.mark.parametrize("line", LINES)
def test_the_requirement_scan_does_not_read_a_taken_plan(
    tmp_path: Path, line: str, status: str, work: dict[str, str]
) -> None:
    root = project(tmp_path / "project", RULES)
    payload = helper(root, {TAKEN: plan(status, first=LINES[line])})
    write(root, work)
    assert stop(root, payload) == ("passes", QUICK)


def undrawn() -> str:
    """A Draft plan whose picture is not made yet."""
    head, _, rest = plan("Draft").partition("## ux_reference\n")
    after = rest.partition("\n## ")[2]
    waits = "Result: Pending\nEvidence: the picture is not made yet"
    return f"{head}## ux_reference\n{waits}\n## {after}"


CARRIED = {
    "a passed step": {STEP: with_parent(plan("Ready"), EPIC)},
    "a step in work": {
        STEP: with_parent(plan("Ready", "Pending"), EPIC),
        TAKEN: plan("Ready"),
    },
}


@pytest.mark.parametrize("row", CARRIED)
def test_a_taken_step_does_not_carry_an_own_draft_parent(
    tmp_path: Path, row: str
) -> None:
    work = BIG | {EPIC: undrawn(), OTHER: DONE}
    shown, without = answers(tmp_path, Tree(CARRIED[row], work, {}))
    assert same_answer(shown, without)
    assert shown.verdict == "blocks"
    assert f"Planning incomplete — {EPIC}: ux_reference: " in shown.words


ROW = "- [{}] Logic: the app gives one value → `tests/test_app.py::test_one`"
APP_TEST = {"tests/test_app.py": "def test_one():\n    assert 1 == 1\n"}


def rowed(text: str, rows: str) -> str:
    head, _, rest = text.partition("## Acceptance + steps\n")
    return f"{head}## Acceptance + steps\n\n{rows}\n\n## {rest.partition(chr(10) + '## ')[2]}"


def open_parent(mark: str) -> str:
    """A Ready parent with an open row and with no E2E line, which breaks a rule."""
    rows = f"{ROW.format(mark)}\n- [ ] Logic: a second thing is open → N/A — later step"
    return re.sub(r"(?m)^E2E:.*\n", "", rowed(plan("Ready"), rows))


def test_a_taken_step_proves_no_tick_of_an_own_parent(tmp_path: Path) -> None:
    done = with_parent(rowed(DONE, ROW.format("x")), EPIC)
    taken = {STEP: done, TAKEN: plan("Ready")}
    work = BIG | {EPIC: open_parent("x"), OWN_STEP: with_parent(DONE, EPIC)}
    base = {EPIC: open_parent(" ")} | APP_TEST
    shown, without = answers(tmp_path, Tree(taken, work, base))
    assert same_answer(shown, without)
    assert shown.verdict == "blocks"
    assert f"{EPIC}: Verification: plan needs one 'E2E:' field, found 0" in shown.words


def test_an_own_parent_closes_above_a_taken_step(tmp_path: Path) -> None:
    root = project(tmp_path / "project", {})
    payload = helper(
        root, {EPIC: plan("Ready"), STEP: with_parent(plan("Ready"), EPIC)}
    )
    write(root, BIG | {EPIC: DONE})
    assert stop(root, payload) == ("passes", QUICK)


@pytest.mark.parametrize(
    "how", ["own", "source-deleted", "no-record", "again-from-name", "again-from-id"]
)
def test_a_plan_that_is_not_taken_is_judged_as_before(
    tmp_path: Path, how: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    shown = branch_stop(tmp_path, how, monkeypatch)
    assert shown.verdict == "blocks"
    assert f"Hard Eng: {TAKEN}: {NEEDS_COMPLETE}" in shown.words


@pytest.mark.parametrize("case", ["edited", "added", "renamed", "merged", "draft"])
def test_a_plan_that_the_branch_changed_is_judged_as_before(
    tmp_path: Path, case: str
) -> None:
    text = plan("Ready")
    if case == "draft":
        text = draft_plan(DONE, "Clarification", "Who signs off?")
    root = project(tmp_path / "project", {})
    payload = helper(root, {TAKEN: text})
    write(root, BIG)
    named = {"added": OWN, "renamed": OWN}.get(case, TAKEN)
    if case == "edited":
        write(root, {TAKEN: f"{text}\nA note of the helper.\n"})
    if case == "added":
        write(root, {OWN: text})
    if case == "renamed":
        (root / OWN).parent.mkdir(parents=True)
        git(root, "mv", TAKEN, OWN)
    if case == "merged":
        git(root, "switch", "-q", "parent")
        write(root, {TAKEN: f"{text}\nA later note of the parent.\n"})
        git(root, "add", TAKEN)
        git(root, "commit", "-qm", "the parent changes its plan")
        git(root, "switch", "-q", "helper")
        git(root, "merge", "-q", "--no-edit", "parent")
    status = "Draft" if case == "draft" else "Ready"
    shown = stop(root, payload)
    assert shown.verdict == "blocks"
    assert f"{named}: plan is {status}; this check requires Complete" in shown.words


UNKNOWN = plan("Ready", first=LINES["unknown ID"])
FOUND = {
    "beside an unknown ID": ({EPIC: plan("Ready"), TAKEN: UNKNOWN}, DONE, QUICK),
    "with the unknown ID": (
        {EPIC: UNKNOWN},
        DONE,
        f"{EPIC}:4 names unknown {MISSING}",
    ),
    "below a Complete parent": (
        {EPIC: DONE},
        plan("Ready"),
        f"{EPIC}: step {OWN_STEP} is Ready; a parent closes after every step is Complete",
    ),
}


@pytest.mark.parametrize("row", FOUND)
def test_a_step_finds_its_taken_parent(tmp_path: Path, row: str) -> None:
    taken, step, words = FOUND[row]
    root = project(tmp_path / "project", RULES)
    payload = helper(root, taken)
    write(root, BIG | {OWN_STEP: with_parent(step, EPIC)})
    shown = stop(root, payload)
    assert words in shown.words
    assert shown.verdict == ("passes" if words == QUICK else "blocks")


TEST_FILE = "tests/test_app.py"
SPOKEN = {
    "removed test": f"Removed test: {TEST_FILE} :: test_2 :: the parent says so",
    "home path": f"See {Path('/', 'home', 'someone', 'notes.txt')}.",
}


@pytest.mark.parametrize("row", SPOKEN)
def test_no_line_of_a_taken_plan_speaks_for_the_change_or_against_it(
    tmp_path: Path, row: str
) -> None:
    """The session starts on the base branch, so the whole parent branch is a part of its change."""
    tests = "".join(f"def test_{n}():\n    assert {n} == {n}\n\n\n" for n in (1, 2))
    shown = []
    for name, first in (("with", SPOKEN[row]), ("without", "")):
        root = project(tmp_path / name / "project", {TEST_FILE: tests})
        payload = started(root)
        taken = {TAKEN: plan("Ready", first=first)} if first else {}
        from_another_checkout(root, NOTES | taken)
        cut = tests.partition("def test_2")[0]
        write(root, {OWN: DONE, TEST_FILE: cut})
        shown.append(stop(root, payload))
    assert same_answer(*shown)


RECORD = """# 0001. Pages keep their notes

Status: Accepted
Applies to: `features/taken/`

The notes of a page stay beside it.
"""


def test_a_decision_record_for_the_folder_of_a_taken_plan_is_not_called_empty(
    tmp_path: Path,
) -> None:
    held = {"docs/adr/0001-notes.md": RECORD, TAKEN: plan("Ready")}
    root = project(tmp_path / "project", held)
    payload = helper(root, {OTHER: plan("Ready")})
    write(root, SMALL)
    assert stop(root, payload) == ("passes", QUICK)


@pytest.mark.parametrize("taken", [{}, {TAKEN: plan("Ready")}], ids=["none", "taken"])
def test_a_version_update_beside_a_taken_plan_owes_no_debt_fixes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, taken: dict[str, str]
) -> None:
    files = {"package.json": manifest("1.0.0"), LOCK: ENTRIES}
    root = project(tmp_path / "project", files)
    helper(root, taken)
    write(root, {"package.json": manifest("1.0.1"), LOCK: GAINS})
    monkeypatch.setattr("project_files.LEFT_OUT", set(taken), raising=False)
    with project_files.keeping("references", "listings"):
        assert OWES_NOTHING in size_verdict(root)[1]


@pytest.mark.parametrize("own", [False, True], ids=["taken", "own-parent"])
def test_a_push_still_judges_a_taken_plan(tmp_path: Path, own: bool) -> None:
    root = project(tmp_path / "project", {})
    step = {EPIC: plan("Ready"), STEP: with_parent(plan("Ready"), EPIC)}
    helper(root, step if own else {TAKEN: plan("Ready")})
    write(root, BIG | ({EPIC: DONE} if own else {}))
    commit(root, "the helper work")
    words = ["check", "--base", git(root, "rev-parse", "main"), "--quick"]
    run = subprocess.run(
        [sys.executable, ".hooks/hard-eng.py", *words],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    fault = f"{TAKEN}: {NEEDS_COMPLETE}"
    if own:
        fault = f"{EPIC}: step {STEP} is Ready; a parent closes after every step is Complete"
    assert run.returncode == 1
    assert f"Hard Eng: {fault}" in run.stderr


READY = {TAKEN: plan("Ready")}
WORDS = f"{TAKEN}: {NEEDS_COMPLETE}"
BLOCK_COMMENT = {
    "b.py": "# The first line of a long note.\n# The second line.\nx = 1\n"
}
STARTS: dict[str, tuple[Files, Files, int, str]] = {
    "passes": ({TAKEN: DONE}, {OWN: DONE}, 1, QUICK),
    "no change": (READY, {}, 0, "No changes since session base"),
    "a Draft plan stops the turn": (READY, {EPIC: undrawn()}, 0, "Planning incomplete"),
    "another check holds the lock": (READY, SMALL, 0, "holds this checkout's lock"),
    "a gate failed": (READY, SMALL, 1, "Failed gates: fixture-check"),
    "the check crashed": (READY, SMALL, 1, "a crash"),
    "refused, none taken": (
        {},
        SMALL | {OWN: plan("Ready")},
        1,
        f"{OWN}: {NEEDS_COMPLETE}",
    ),
    "refused, a file changed": (READY, SMALL, 1, WORDS),
    "refused": (READY, SMALL, 2, QUICK),
    "refused by a rule": (READY, BLOCK_COMMENT, 2, "HE-COMMENT-LINES"),
}


Checked = tuple[int, str]


def counted_checks(
    monkeypatch: pytest.MonkeyPatch,
    answer: Callable[[Callable[[], Checked], int], Checked] = lambda check, _: check(),
) -> list[object]:
    """The arguments of each check that a Stop starts; `answer` gets the real check and its number, and gives the answer that the hook reads."""
    real: Callable[..., Checked] = agent_hooks.run_check
    runs: list[object] = []

    def run(*arguments: object, **named: object) -> Checked:
        runs.append(arguments)
        return answer(lambda: real(*arguments, **named), len(runs))

    monkeypatch.setattr(agent_hooks, "run_check", run)
    return runs


@pytest.mark.parametrize("row", STARTS)
def test_the_second_look_starts_by_the_table(
    tmp_path: Path, row: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    taken, work, checks, words = STARTS[row]
    gate = f"raise SystemExit({WORDS!r})" if row == "a gate failed" else ""
    root = project(tmp_path / "project", {}, gate)
    payload = helper(root, taken)
    write(root, work)

    def answered(check: Callable[[], Checked], _: int) -> Checked:
        if row == "the check crashed":
            return 1, "a crash"
        answer = check()
        if row == "refused, a file changed":
            write(root, {"a.py": "value = 3\n"})
        return answer

    runs = counted_checks(monkeypatch, answered)
    with (root / ".git/hard-eng-check.lock").open("w") as lock:
        if row == "another check holds the lock":
            fcntl.flock(lock, fcntl.LOCK_EX)
        shown = stop(root, payload)
    assert len(runs) == checks
    assert words in shown.words
    passes = words == QUICK or row == "no change"
    assert shown.verdict == ("passes" if passes else "blocks")


PLAN_TURNS: dict[str, tuple[Files, str, str]] = {
    "an own Complete plan alone": ({OWN: DONE}, QUICK, "None"),
    "an own Ready plan alone": ({OWN: plan("Ready")}, PLANNED, "None"),
    "a note alone": ({"features/own/notes.md": "# Notes\n"}, QUICK, QUICK),
    "an own Complete plan and a small change": ({OWN: DONE} | SMALL, QUICK, "None"),
}


@pytest.mark.parametrize("agent", ["claude", "agy"])
@pytest.mark.parametrize("row", PLAN_TURNS)
def test_a_second_look_that_passes_gives_the_words_of_the_plan_stage(
    tmp_path: Path, row: str, agent: str
) -> None:
    work, *words = PLAN_TURNS[row]
    tree = Tree({TAKEN: plan("Complete", "Pending")}, work, {})
    taken, without = answers(tmp_path, tree, agent)
    assert without == ("passes", words[agent == "agy"])
    assert taken == without


PICTURE = "features/taken/screen.png"
GATE_RUNS: dict[str, tuple[Files, Files, Files, dict[str, int]]] = {
    "refused after the gates": ({}, READY, {}, {"app": 1}),
    "refused before the gates": (RULES, {TAKEN: UNKNOWN}, {}, {"app": 1}),
    "a picture that no package reads": (
        {},
        READY,
        {PICTURE: "2"},
        {"app": 1, "lib": 1},
    ),
    "a picture that a package reads": ({}, READY, {PICTURE: "2"}, {"app": 1, "lib": 1}),
}


def two_packages(
    folder: Path, files: Files, lint: str = "print('lint')", reads: Files | None = None
) -> Path:
    """A project with the packages `app` and `lib`; `lint` is the code of their lint gate, and `lib` reads the files of `reads`."""
    packages = [
        {
            "path": name,
            "depends_on": [],
            "impact_inputs": list(reads or {}) if name == "lib" else [],
            "performance_exception": "a fixture package with no code",
            "checks": [
                {
                    "name": role,
                    "role": role,
                    "command": [
                        sys.executable,
                        "-c",
                        lint if role == "lint" else f"print({role!r})",
                    ],
                }
                for role in ("lockfiles", "vulnerabilities", "lint")
            ],
        }
        for name in ("app", "lib")
    ]
    root = project(folder, files | {"app/one.txt": "1\n", "lib/two.txt": "1\n"})
    gates = {"packages": packages, "shared": secrets_gates()}
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))
    commit(root, "two packages")
    git(root, "push", "-q", "origin", "main")
    return root


@pytest.mark.parametrize("row", GATE_RUNS)
def test_no_gate_runs_two_times_in_one_stop(
    tmp_path: Path, row: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    base, taken, work, runs = GATE_RUNS[row]
    seen = tmp_path / "runs.txt"
    note = f"import os; open({str(seen)!r}, 'a').write(os.path.basename(os.getcwd()) + ' ')"
    reads = work if row == "a picture that a package reads" else {}
    root = two_packages(tmp_path / "project", base, note, reads)
    payload = helper(root, taken | ({PICTURE: "1"} if work else {}))
    write(root, {"app/one.txt": "2\n", OWN: DONE} | work)
    shown = stop(root, payload)
    assert shown == ("passes", QUICK)
    assert Counter(seen.read_text().split()) == runs
    if row == "a picture that no package reads":
        monkeypatch.setenv("HARD_ENG_STOP_FROM", str(moves_so_far(root)))
        again = quick_check(root, "--quick", "--stop-look", "passed")
        assert "Hard Eng: gates run in this look: 1;" in again.stdout
        assert "Checking every package: " in again.stdout
        assert " checks passed" not in again.stdout


def quick_check(
    root: Path, *words: str, python: str = sys.executable
) -> subprocess.CompletedProcess[str]:
    base = git(root, "rev-parse", "main")
    return subprocess.run(
        [python, ".hooks/hard-eng.py", "check", "--base", base, *words],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )


def broken(error: str) -> Files:
    """The hooks with a check that raises this error before its gates."""
    code = (SOURCE / ".hooks/plans.py").read_text()
    fault = f"def validate_records(root, base):\n    raise {error}('it stops here')\n"
    return {".hooks/plans.py": f"{code}\n\n{fault}"}


FAILS = "raise SystemExit(1)"
UNFINISHED = {OWN: plan("Ready")}
ENDS: dict[str, tuple[Files, Files, str, int]] = {
    "passes": ({}, {OWN: DONE}, "", 0),
    "a plan refusal after the gates": ({}, UNFINISHED, "", 3),
    "a rule refusal before the gates": ({}, {OWN: DONE} | BLOCK_COMMENT, "", 4),
    "a failed gate": ({}, UNFINISHED, FAILS, 1),
    "an install that does not finish": ({}, UNFINISHED, FAILS, 1),
    "a crash": (broken("RuntimeError"), {OWN: DONE}, "", 1),
    "a file that cannot be read": (broken("OSError"), {OWN: DONE}, "", 1),
}


@pytest.mark.parametrize("cause", ENDS)
def test_only_the_check_of_a_stop_has_its_own_exit_codes(
    tmp_path: Path, cause: str
) -> None:
    files, work, gate, code = ENDS[cause]
    root = project(tmp_path / "project", files, gate)
    if cause == "an install that does not finish":
        gates = root / "hard-eng.gates.json"
        gates.write_text(gates.read_text().replace('"lint"', '"lockfiles"'))
        commit(root, "the gate installs")
        git(root, "push", "-q", "origin", "main")
    git(root, "switch", "-qc", "helper")
    write(root, SMALL | work)
    plain = quick_check(root, "--quick")
    asked = quick_check(root, "--quick", "--stop-look", "first")
    assert asked.returncode == code, asked.stderr
    assert plain.returncode == min(code, 1), plain.stderr


IN_APP = {"app/one.txt": "2\n"}
SCOPES: dict[str, tuple[Files, str]] = {
    "one package": (IN_APP, "Affected packages and dependents: app"),
    "every package": ({"other.bin": "1\n"}, "Checking every package: no package owns"),
    "no package": ({}, "No package reads this change; "),
    "refused before its gates": (BLOCK_COMMENT, "Checking every package: "),
}


@pytest.mark.parametrize("look", ["passed", "owed"])
@pytest.mark.parametrize("row", SCOPES)
def test_a_later_look_names_what_it_checks_only_when_it_starts_a_gate(
    tmp_path: Path, row: str, look: str
) -> None:
    work, scope = SCOPES[row]
    root = two_packages(tmp_path / "project", {})
    git(root, "switch", "-qc", "helper")
    write(root, {OWN: DONE} | work)
    assert scope in quick_check(root, "--quick", "--stop-look", "first").stdout
    later = quick_check(root, "--quick", "--stop-look", look).stdout
    starts = look == "owed" and row != "refused before its gates"
    assert ("\nPASS " in later) == starts
    assert (scope in later) == starts


def test_the_exit_code_of_a_refusal_passes_through_the_restart_with_uv(
    tmp_path: Path,
) -> None:
    """A new environment has no YAML reader, so the check starts itself again with uv."""
    bare = tmp_path / "bare"
    make = [sys.executable, "-m", "venv", "--without-pip", str(bare)]
    subprocess.run(make, check=True)
    root = project(tmp_path / "project", {})
    git(root, "switch", "-qc", "helper")
    write(root, SMALL | UNFINISHED)
    words = ("--quick", "--stop-look", "first")
    run = quick_check(root, *words, python=str(bare / "bin/python"))
    assert run.returncode == 3, run.stderr


ALONE = "run the check without `--stop-look`"
ASKED: dict[str, tuple[list[str], int, str]] = {
    "a path": (["--quick", "--stop-look", TAKEN], 2, "invalid choice"),
    "a glob": (["--quick", "--stop-look", "features/*"], 2, "invalid choice"),
    "passed in a full check": (["--stop-look", "passed"], 1, ALONE),
    "owed in a full check": (["--stop-look", "owed"], 1, ALONE),
    "passed in a static check": (["--static", "--stop-look", "passed"], 1, ALONE),
    "owed in both": (["--quick", "--static", "--stop-look", "owed"], 1, ALONE),
    "passed": (["--quick", "--stop-look", "passed"], 0, "gates run in this look: 0;"),
    "owed": (["--quick", "--stop-look", "owed"], 0, QUICK),
}


@pytest.mark.parametrize("row", ASKED)
def test_the_stop_option_takes_only_its_three_words(tmp_path: Path, row: str) -> None:
    words, code, shown = ASKED[row]
    root = project(tmp_path / "project", {})
    git(root, "switch", "-qc", "helper")
    write(root, SMALL | {OWN: DONE})
    run = quick_check(root, *words)
    assert run.returncode == code, run.stderr
    assert shown in run.stdout + run.stderr
    ran = [line for line in run.stdout.splitlines() if line[:5] in {"CHECK", "PASS "}]
    assert bool(ran) == (row == "owed")
    assert (" checks passed" in run.stdout) == (row == "owed")


STOPPED = {
    "the check reaches its time limit": subprocess.TimeoutExpired("check", 1),
    "the check cannot start": OSError("no process"),
    "Git cannot be read": subprocess.CalledProcessError(128, "git"),
}


@pytest.mark.parametrize("row", [*STOPPED, "another check takes the lock"])
def test_a_second_look_that_fails_gives_the_first_answer(
    tmp_path: Path, row: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = project(tmp_path / "project", {})
    payload = helper(root, READY)
    write(root, SMALL)

    def fail(*_arguments: object) -> dict[str, str]:
        raise STOPPED[row]

    with (root / ".git/hard-eng-check.lock").open("w") as lock:

        def answered(check: Callable[[], Checked], number: int) -> Checked:
            if number == 2:
                fail()
            answer = check()
            if row == "Git cannot be read":
                monkeypatch.setattr(agent_hooks, "dirty_files", fail)
            if row == "another check takes the lock":
                fcntl.flock(lock, fcntl.LOCK_EX)
            return answer

        runs = counted_checks(monkeypatch, answered)
        shown = stop(root, payload)
    assert shown.verdict == "blocks"
    assert f"Hard Eng: {WORDS}" in shown.words
    assert "Verification failed; don't claim done." in shown.words
    assert len(runs) == (2 if row.startswith("the check") else 1)
    assert project_files.left_out() == []


def test_a_passed_second_look_is_not_remembered(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Its answer holds for one branch, and `parent` has the same files at the same commit."""
    root = project(tmp_path / "project", {})
    payload = helper(root, READY)
    write(root, SMALL)
    runs = counted_checks(monkeypatch)
    assert stop(root, payload) == ("passes", QUICK)
    assert stop(root, payload) == ("passes", QUICK)
    assert len(runs) == 4
    git(root, "switch", "-q", "parent")
    shown = stop(root, payload)
    assert shown.verdict == "blocks"
    assert f"Hard Eng: {WORDS}" in shown.words


def test_a_printed_rerun_command_does_not_hold_the_stop_option(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    root = project(tmp_path / "project", {})
    git(root, "switch", "-qc", "helper")
    write(root, SMALL | UNFINISHED)
    plain = quick_check(root, "--quick").stdout
    asked = quick_check(root, "--quick", "--stop-look", "first").stdout
    line = next(each for each in plain.splitlines() if " CI repro: " in each)
    assert line in asked.splitlines()
