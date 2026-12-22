"""Each place that a debt line names takes the fix: a test does the named steps and nothing else, and the debt rule that printed the line then passes."""

import json
import os
import subprocess
from pathlib import Path
from unittest import mock

import debt
import debt_change
import debt_update
import pytest
import release_history
from conftest import commit, git
from gate_config import SOURCE_FILE
from test_debt_hop import pins, rule_blocks, todos
from test_debt_schedule import NEW, install, project
from test_join_debt import (
    GROUPS,
    TWO_LINT,
    amend_debt,
    ci_env,
    finish_join_merge,
    merge_commit,
    setup_join_repo,
    synthetic_ci_merge,
    update_origin,
    write_gates,
)

__all__ = ["project"]

BAD = "import os  # no" + "qa: F401\n"
GOOD = "good = 1\n"
ADOPT = "run `python3 .hooks/hard-eng.py adopt`"
IN_BASE = "in a separate pull request into the base branch"
AGAIN = ". After it merges, run `python3 .hooks/hard-eng.py update-pr` again"
ALSO = f"{IN_BASE}. In that pull request, also "
RECORDED = "fix 3 of the findings that hard-eng.debt.json records, then "
ON_BASE = IN_BASE + AGAIN
COUNTED = f"{ALSO}{ADOPT} and commit its changes{AGAIN}"
CUT = f"{ALSO}{RECORDED}{ADOPT} and commit its changes{AGAIN}"
AMEND = "`git add` each changed file, run `git commit --amend --no-edit`, then `git push --force-with-lease origin HEAD`"
IN_MERGE = f"in the merge commit on the branch that this check ran on: after the fix, {ADOPT}, "
JOIN_PLACE = IN_MERGE + AMEND
MERGING = f"{IN_MERGE}`git add` each changed file and run `git commit --no-edit`"
NEW_JOIN = f"on a new branch: run `git fetch origin`, `git switch -c <name> origin/develop` and `git merge --no-ff --no-commit origin/main`. Fix the files there, {ADOPT}, `git add` each changed file and run `git commit --no-edit`. Then open a pull request from that branch into develop in place of this one"
HEAD = "HE-DEBT-SHRINK-ONLY: "
NEVER = f"{HEAD}rule HE-NO-SWITCH-OFF has 1 finding that hard-eng.debt.json can never record; fix the reported project files "
LACKS = f"{HEAD}hard-eng.debt.json lacks 1 finding that the merged tree still fails with; do not edit that file, fix the reported project files "


def lint(root: Path) -> tuple[set[str], dict[str, str]]:
    """The lint result of this tree: the old lines that a record of it holds, and one new line for the bad file."""
    recorded = debt.base_record(root, "origin/main")
    text = TWO_LINT if recorded and "./lint" in recorded.gates else ""
    if (root / "d.py").is_file() and (root / "d.py").read_text() == BAD:
        text += "d.py:1:1: E1 new\n"
    return ({"./lint"}, {"./lint": text}) if text else (set(), {})


def adopt(root: Path) -> None:
    assert debt.record(root, GROUPS, *lint(root)) == 0


def add_changed_files(root: Path) -> None:
    changed = git(root, "status", "--porcelain", "--no-renames").splitlines()
    git(root, "add", "--", *(line[2:].strip() for line in changed))


def judged(root: Path, base: str) -> str:
    """What the debt rule and the judge of an update print about this change; empty when both pass."""
    try:
        debt.require_shrink(root, base, full=True)
        debt_update.judge_update(root, base, (GROUPS, GROUPS), lint(root))
    except ValueError as refused:
        return str(refused)
    assert rule_blocks(root, base) == []
    return ""


def give_develop_a_record(root: Path) -> None:
    merge_commit(root, "first-join")
    git(root, "switch", "-q", "develop")
    git(root, "merge", "-q", "--ff-only", "first-join")
    update_origin(root, "develop")
    git(root, "switch", "-q", "main")
    (root / "later.txt").write_text("later\n")
    commit(root, "main moves on")
    update_origin(root, "main")


def give_develop_a_mark_of_main(root: Path) -> None:
    """Develop holds the mark that an update of main left for main to record, and main has recorded it since."""
    give_develop_a_record(root)
    assert debt_change.foreign(
        root, "origin/develop", debt.base_record(root, "origin/develop")
    )
    git(root, "switch", "-q", "main")
    assert debt.record(root, GROUPS, set(), {}) == 0
    amend_debt(root)
    update_origin(root, "main")


def branches_with_a_fault(root: Path, held: str, branch: str) -> None:
    marked = held == "a mark of main"
    setup_join_repo(root, main_waiting_mark=marked, fork_base="main")
    if marked:
        give_develop_a_mark_of_main(root)
    if held == "a record":
        give_develop_a_record(root)
    git(root, "switch", "-q", branch)
    (root / "d.py").write_text(BAD)
    commit(root, f"a new finding on {branch}")
    update_origin(root, branch)


@pytest.mark.parametrize("branch", ["develop", "main"])
@pytest.mark.parametrize("held", ["no record", "a record", "a mark of main"])
@pytest.mark.parametrize("merging", [False, True], ids=["committed", "merging"])
def test_a_join_takes_the_fix_in_its_merge_commit(
    project: Path, tmp_path: Path, held: str, branch: str, merging: bool
) -> None:
    branches_with_a_fault(project, held, branch)
    git(project, "switch", "-qc", "join", "origin/develop")
    merge = ["git", "merge", "-q", "--no-ff", "--no-edit"]
    merge += ["--no-commit"] if merging else []
    done = subprocess.run([*merge, "origin/main"], cwd=project, check=False)
    adopt(project)
    if not merging:
        finish_join_merge(project, bool(done.returncode))
    place = MERGING if merging else JOIN_PLACE
    assert judged(project, "origin/develop") == f"{NEVER}{place}\n{LACKS}{place}"

    (project / "d.py").write_text(GOOD)
    adopt(project)
    add_changed_files(project)
    git(project, "commit", "-q", *([] if merging else ["--amend"]), "--no-edit")
    assert judged(project, "origin/develop") == ""
    head = git(project, "rev-parse", "HEAD")
    synthetic_ci_merge(project, git(project, "rev-parse", "origin/develop"), head)
    for forge in ("github", "gitlab"):
        with mock.patch.dict(os.environ, ci_env(tmp_path, forge)):
            assert judged(project, "origin/develop") == ""


def test_a_join_drops_a_fixed_recorded_line_in_its_merge_commit(project: Path) -> None:
    branches_with_a_fault(project, "a record", "main")
    (project / "d.py").write_text(GOOD)
    commit(project, "main fixes it")
    update_origin(project, "main")
    git(project, "switch", "-qc", "join", "origin/develop")
    git(project, "merge", "-q", "--no-ff", "--no-commit", "origin/main")
    todos(project, 8)
    add_changed_files(project)
    git(project, "commit", "-q", "--no-edit")
    assert judged(project, "origin/develop") == (
        f"{HEAD}hard-eng.debt.json holds 2 recorded lines already fixed on this branch; "
        f"{ADOPT}, {AMEND}"
    )
    adopt(project)
    add_changed_files(project)
    git(project, "commit", "-q", "--amend", "--no-edit")
    assert judged(project, "origin/develop") == ""


def test_a_fix_commit_on_the_join_itself_is_refused(project: Path) -> None:
    branches_with_a_fault(project, "a record", "develop")
    merge_commit(project, "join")
    adopt(project)
    amend_debt(project)
    (project / "d.py").write_text(GOOD)
    commit(project, "Fix the finding on the join")
    with pytest.raises(ValueError, match="this PR must bring|does not count this PR"):
        debt.require_shrink(project, "origin/develop", full=True)


@pytest.mark.parametrize("forge", ["github", "gitlab"])
@pytest.mark.parametrize("branch", ["develop", "main"])
@pytest.mark.parametrize("held", ["no record", "a record"])
def test_a_pull_request_of_the_default_branch_itself_takes_the_fix_in_a_new_join(
    project: Path, tmp_path: Path, held: str, branch: str, forge: str
) -> None:
    branches_with_a_fault(project, held, branch)
    develop = git(project, "rev-parse", "origin/develop")
    synthetic_ci_merge(project, develop, "origin/main")
    with mock.patch.dict(os.environ, ci_env(tmp_path, forge)):
        shown = judged(project, develop)
    assert shown.splitlines()[0] == f"{NEVER}{NEW_JOIN}"

    git(project, "switch", "-qc", "new-join", "origin/develop")
    git(project, "merge", "-q", "--no-ff", "--no-commit", "origin/main")
    (project / "d.py").write_text(GOOD)
    adopt(project)
    add_changed_files(project)
    git(project, "commit", "-q", "--no-edit")
    assert judged(project, "origin/develop") == ""


@pytest.mark.parametrize("forge", ["github", "gitlab"])
@pytest.mark.parametrize("direct", [True, False], ids=["direct", "join-branch"])
def test_a_landed_join_takes_the_fix_in_a_pull_request_of_its_own(
    project: Path, tmp_path: Path, direct: bool, forge: str
) -> None:
    branches_with_a_fault(project, "no record", "develop")
    develop = git(project, "rev-parse", "origin/develop")
    git(project, "switch", "-q", "develop")
    if direct:
        git(project, "merge", "-q", "--no-ff", "--no-edit", "origin/main")
    else:
        merge_commit(project, "join")
        adopt(project)
        amend_debt(project)
        git(project, "switch", "-q", "develop")
        git(project, "merge", "-q", "--ff-only", "join")
    landed = {**ci_env(tmp_path, forge, push=True), "GITHUB_REF_NAME": "develop"}
    with mock.patch.dict(os.environ, landed):
        shown = judged(project, develop)
    share = RECORDED.replace("3", "1")
    assert shown.splitlines()[0] == (
        f"{NEVER}{ALSO.replace('the base branch', 'develop')}{share}{ADOPT} and commit its changes"
    )

    update_origin(project, "develop")
    git(project, "switch", "-qc", "fix", "origin/develop")
    (project / "d.py").write_text(GOOD)
    todos(project, 9)
    adopt(project)
    commit(project, "Fix the finding and one recorded one")
    debt.require_shrink(project, "origin/develop", full=True)
    assert rule_blocks(project, "origin/develop") == []


def base_with_a_fault(root: Path, held: str) -> None:
    """The base holds the finding that no record can hold, and the named debt record of its old findings."""
    write_gates(root, "main")
    pins(root, "1.0", "1.0")
    (root / "app/blog/[slug]/page2.py").write_text(GOOD)
    if held != "no record":
        todos(root, 4 if held == "a small record" else 30)
        commit(root, "Old findings")
        assert debt.record(root, [], set(), {}, update=True) == 0
        path = root / debt.DEBT_FILE
        record = json.loads(path.read_text())
        marks = {"a waiting record": "main", "a mark for develop": "develop"}
        if held in marks:
            record = {"version": 1, "pending": marks[held], **record}
        if held == "a small record":
            record["schedules"] = [{"total": 30, "prs": 0}]
        path.write_text(json.dumps(record, indent=2) + "\n")
    (root / "d.py").write_text(BAD)
    commit(root, "The base")
    update_origin(root, "main")
    git(root, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")


def build_the_update(root: Path) -> None:
    git(root, "switch", "-qC", "hard-eng/update", "origin/main")
    install(root, NEW)
    assert debt.record(root, [], set(), {}, update=True) == 0
    commit(root, "Update Hard Eng")


@pytest.mark.parametrize(
    ("held", "place"),
    [
        ("no record", ON_BASE),
        ("a record", CUT),
        ("a small record", COUNTED),
        ("a waiting record", COUNTED),
    ],
)
def test_an_update_finding_is_fixed_on_the_base_with_the_named_steps(
    project: Path, held: str, place: str
) -> None:
    base_with_a_fault(project, held)
    build_the_update(project)
    with pytest.raises(ValueError) as refused:
        debt_update.judge_update(project, "origin/main", ([], []), (set(), {}))
    assert str(refused.value) == f"{NEVER}{place}"

    git(project, "switch", "-qc", "fix", "origin/main")
    (project / "d.py").write_text(GOOD)
    if place == CUT:
        todos(project, 27)
    if place != ON_BASE:
        assert debt.record(project, [], set(), {}) == 0
    commit(project, "Fix the finding")
    debt.require_shrink(project, "origin/main", full=True)
    assert rule_blocks(project, "origin/main") == []
    update_origin(project, "main")
    build_the_update(project)
    debt.require_shrink(project, "origin/main", full=True)
    assert debt_update.judge_update(project, "origin/main", ([], []), (set(), {})) == 0


def test_no_debt_line_prints_for_a_base_without_an_install(project: Path) -> None:
    """CI judges a debt record again only for an update, and a base without an install takes none."""
    base_with_a_fault(project, "no record")
    (project / SOURCE_FILE).unlink()
    commit(project, "The base has no install")
    update_origin(project, "main")
    build_the_update(project)
    assert release_history.update_candidate(project, "origin/main") is None
    assert debt_change.judged_update(project, "origin/main") is False


def test_no_debt_line_prints_for_a_base_with_a_mark_of_another_branch(
    project: Path,
) -> None:
    """An update keeps such a mark as it is, and the pull request into the named branch records the findings."""
    base_with_a_fault(project, "a mark for develop")
    git(project, "switch", "-qc", "hard-eng/update")
    install(project, NEW)
    commit(project, "Update Hard Eng")
    assert debt_update.judge_update(project, "origin/main", ([], []), (set(), {})) == 0


STARTS = "an update keeps each schedule (`schedules` in hard-eng.debt.json) and starts one for the findings it adds"
DIFFERS = "the update's hard-eng.debt.json holds 1 line a fresh scan does not find and lacks 0 it finds"
WAITS = "a waiting hard-eng.debt.json keeps the base record as it is"
RECORD_AGAIN = "run `python3 .hooks/hard-eng.py adopt --update` on this branch and commit hard-eng.debt.json, then run `python3 .hooks/hard-eng.py update-pr` to push it"


@pytest.mark.parametrize("fault", [STARTS, DIFFERS, WAITS])
def test_a_changed_record_of_an_update_passes_after_its_named_steps(
    project: Path, fault: str
) -> None:
    base_with_a_fault(project, "no record")
    (project / "d.py").write_text(GOOD)
    todos(project, 2)
    commit(project, "Two old findings alone")
    update_origin(project, "main")
    build_the_update(project)
    path = project / debt.DEBT_FILE
    record = json.loads(path.read_text())
    [(rule, lines)] = record["rules"].items()
    more = {rule: {**lines, "src/gone.py:N holds a TODO marker": 1}}
    changed = {
        STARTS: {"schedules": [{"total": 3, "prs": 0}]},
        DIFFERS: {"rules": more, "schedules": [{"total": 3, "prs": 0}]},
        WAITS: {"pending": "main"},
    }
    path.write_text(json.dumps({**record, **changed[fault]}))
    commit(project, "A changed record")
    with pytest.raises(ValueError) as refused:
        debt_update.judge_update(project, "origin/main", ([], []), (set(), {}))
    assert str(refused.value) == f"{HEAD}{fault}; {RECORD_AGAIN}"
    assert debt.record(project, [], set(), {}, update=True) == 0
    commit(project, "The record")
    assert debt_update.judge_update(project, "origin/main", ([], []), (set(), {})) == 0
    debt.require_shrink(project, "origin/main", full=True)
