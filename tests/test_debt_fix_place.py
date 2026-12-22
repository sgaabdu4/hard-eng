"""Each place that a debt line names takes the fix: a test does the named steps and nothing else, and the debt rule that printed the line then passes."""

import json
import os
import subprocess
from collections.abc import Generator
from contextlib import AbstractContextManager, contextmanager
from pathlib import Path
from unittest import mock

import debt
import debt_change
import debt_rules
import debt_update
import pytest
import release_history
from conftest import commit, git
from gate_config import SOURCE_FILE, Group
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
RECORDED = "fix 3 of the lines that hard-eng.debt.json records, then "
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
FIXED = f"{HEAD}hard-eng.debt.json holds {{}} recorded lines already fixed on this branch; {ADOPT}"
LACKS = f"{HEAD}hard-eng.debt.json lacks 1 finding that the merged tree still fails with; do not edit that file, fix the reported project files "


OLDER = "fix them on this branch"
OLD_LACKS = f"{HEAD}hard-eng.debt.json lacks 1 finding that the merged tree still fails with; {OLDER}"
PLACES = ("", "github", "gitlab")


def request(tmp_path: Path, forge: str, branch: str, target: str) -> dict[str, str]:
    """The environment of a CI run for the pull request of `branch` into `target`."""
    return {
        **ci_env(tmp_path, forge),
        "GITHUB_HEAD_REF": branch,
        "GITHUB_BASE_REF": target,
        "CI_MERGE_REQUEST_SOURCE_BRANCH_NAME": branch,
        "CI_MERGE_REQUEST_TARGET_BRANCH_NAME": target,
    }


@contextmanager
def judged_at(
    root: Path, tmp_path: Path, forge: str, target: str = "develop"
) -> Generator[None]:
    """The present branch, judged here, or as CI of `forge` judges its pull request into `target`."""
    if not forge:
        yield
        return
    branch = git(root, "branch", "--show-current")
    synthetic_ci_merge(root, f"origin/{target}", branch)
    with mock.patch.dict(os.environ, request(tmp_path, forge, branch, target)):
        yield
    git(root, "switch", "-q", branch)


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


JOINED = {"no record": "no record", "a record": "a share", "a mark of main": "a mark"}


@pytest.mark.parametrize("branch", ["develop", "main"])
@pytest.mark.parametrize("held", JOINED)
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
    for forge in PLACES[:1] if merging else PLACES:
        with judged_at(project, tmp_path, forge):
            state = debt_rules.judged_state(project, "origin/develop", True)
            assert state == f"{'open ' * merging}join, {JOINED[held]}"
            shown = judged(project, "origin/develop")
        assert shown == f"{NEVER}{place}\n{LACKS}{place}"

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


@pytest.mark.parametrize("forge", PLACES)
def test_a_join_drops_a_fixed_recorded_line_in_its_merge_commit(
    project: Path, tmp_path: Path, forge: str
) -> None:
    branches_with_a_fault(project, "a record", "main")
    (project / "d.py").write_text(GOOD)
    commit(project, "main fixes it")
    update_origin(project, "main")
    git(project, "switch", "-qc", "join", "origin/develop")
    git(project, "merge", "-q", "--no-ff", "--no-commit", "origin/main")
    todos(project, 8)
    add_changed_files(project)
    git(project, "commit", "-q", "--no-edit")
    with judged_at(project, tmp_path, forge):
        state = debt_rules.judged_state(project, "origin/develop", True)
        assert state == "join, a share"
        assert judged(project, "origin/develop") == f"{FIXED.format(2)}, {AMEND}"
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
    with mock.patch.dict(os.environ, request(tmp_path, forge, "main", "develop")):
        state = debt_rules.judged_state(project, develop, True)
        assert state == f"direct join, {JOINED[held]}"
        assert judged(project, develop) == f"{NEVER}{NEW_JOIN}\n{OLD_LACKS}"

    git(project, "switch", "-qc", "new-join", "origin/develop")
    git(project, "merge", "-q", "--no-ff", "--no-commit", "origin/main")
    (project / "d.py").write_text(GOOD)
    adopt(project)
    add_changed_files(project)
    git(project, "commit", "-q", "--no-edit")
    assert judged(project, "origin/develop") == ""


def landed_on_develop(folder: Path, forge: str) -> AbstractContextManager[object]:
    """CI judges a push that is on develop already."""
    pushed = {**ci_env(folder, forge, push=True), "GITHUB_REF_NAME": "develop"}
    return mock.patch.dict(os.environ, pushed)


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
    with landed_on_develop(tmp_path, forge):
        state = debt_rules.judged_state(project, develop, True)
        assert state == "landed join, a share"
        shown = judged(project, develop)
    share = RECORDED.replace("3", "1")
    place = f"{ALSO.replace('the base branch', 'develop')}{share}{ADOPT} and commit its changes"
    assert shown == f"{NEVER}{place}\n{LACKS}{place}"

    update_origin(project, "develop")
    git(project, "switch", "-qc", "fix", "origin/develop")
    (project / "d.py").write_text(GOOD)
    todos(project, 9)
    adopt(project)
    commit(project, "Fix the finding and one recorded one")
    debt.require_shrink(project, "origin/develop", full=True)
    assert rule_blocks(project, "origin/develop") == []


@pytest.mark.parametrize("forge", ["github", "gitlab"])
@pytest.mark.parametrize("fault", [False, True], ids=["clean", "with-a-new-finding"])
@pytest.mark.parametrize("left", [8, 0])
def test_a_landed_join_that_holds_fixed_lines_names_no_count(
    project: Path, tmp_path: Path, left: int, fault: bool, forge: str
) -> None:
    """The record says more than the tree holds, so a count of it would be false: the lines keep their older words."""
    branches_with_a_fault(project, "a record", "main")
    if not fault:
        (project / "d.py").write_text(GOOD)
        commit(project, "main fixes it")
        update_origin(project, "main")
    develop = git(project, "rev-parse", "origin/develop")
    git(project, "switch", "-qc", "join", "origin/develop")
    git(project, "merge", "-q", "--no-ff", "--no-commit", "origin/main")
    todos(project, left) if left else (project / "src/many.py").write_text(GOOD)
    add_changed_files(project)
    git(project, "commit", "-q", "--no-edit")
    git(project, "switch", "-q", "develop")
    git(project, "merge", "-q", "--ff-only", "join")
    with landed_on_develop(tmp_path, forge):
        shown = judged(project, develop)
    if fault:
        assert shown == f"{NEVER.partition('; ')[0]}; {OLDER}\n{OLD_LACKS}"
    else:
        assert shown == FIXED.format(10 - left)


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


CHECK: Group = {
    "path": ".",
    "checks": [{"name": "tests", "role": "tests", "command": ["pytest"]}],
}
REFUSED = f"{HEAD}the check ./tests changed in this Hard Eng release, and hard-eng.debt.json cannot record its failure; fix the reported project files "
UPDATED = {
    "no record": ("no record", ON_BASE),
    "a record": ("a share", CUT),
    "a small record": ("no share", COUNTED),
    "a waiting record": ("a waiting record", COUNTED),
}


def update_judged(root: Path, fault: bool) -> str:
    """What the judge prints about the update; with the `fault`, a check fails that no record can hold."""
    failed = ({"./tests"}, {"./tests": "1 failed"}) if fault else (set(), {})
    try:
        debt_update.judge_update(root, "origin/main", ([CHECK], [CHECK]), failed)
    except ValueError as refused:
        return str(refused)
    return ""


@pytest.mark.parametrize(("held", "named"), UPDATED.items(), ids=list(UPDATED))
def test_an_update_finding_is_fixed_on_the_base_with_the_named_steps(
    project: Path, tmp_path: Path, held: str, named: tuple[str, str]
) -> None:
    base_with_a_fault(project, held)
    build_the_update(project)
    record, place = named
    for forge in PLACES:
        with judged_at(project, tmp_path, forge, "main"):
            state = debt_rules.judged_state(project, "origin/main", False)
            assert state == f"update{' request' if forge else ''}, {record}"
            shown = update_judged(project, True)
        assert shown == f"{REFUSED}{place}\n{NEVER}{place}"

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
    assert update_judged(project, False) == ""


def test_an_update_on_a_base_that_holds_fixed_lines_names_no_count(
    project: Path,
) -> None:
    base_with_a_fault(project, "a record")
    todos(project, 27)
    commit(project, "Three old findings are gone, and the record holds them")
    update_origin(project, "main")
    git(project, "switch", "-qC", "hard-eng/update", "origin/main")
    install(project, NEW)
    commit(project, "Update Hard Eng")
    assert NEVER.partition("; ")[0] + f"; {OLDER}" in update_judged(project, False)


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


STARTS = "an update keeps each schedule and starts one for the lines it adds"
DIFFERS = "the update's hard-eng.debt.json holds 1 line a fresh scan does not find and lacks 0 it finds"
WAITS = "a waiting hard-eng.debt.json keeps the base record as it is"
FAULTS = (STARTS, DIFFERS, WAITS)
RECORD_AGAIN = "run `python3 .hooks/hard-eng.py adopt --update` on this branch and commit hard-eng.debt.json, then run `python3 .hooks/hard-eng.py update-pr` to push it"
OLD_AGAIN = "run `python3 .hooks/hard-eng.py adopt --update`"


def change_the_record(root: Path, fault: str) -> None:
    """The record of the update in this checkout gets the named fault."""
    path = root / debt.DEBT_FILE
    record = json.loads(path.read_text())
    [(rule, lines)] = record["rules"].items()
    total = sum(lines.values()) + 1
    more = {rule: {**lines, "src/gone.py:N holds a TODO marker": 1}}
    changed = {
        STARTS: {"schedules": [{"total": total, "prs": 0}]},
        DIFFERS: {"rules": more, "schedules": [{"total": total, "prs": 0}]},
        WAITS: {"pending": "main", "rules": more},
    }
    path.write_text(json.dumps({"version": 1, **record, **changed[fault]}))


def update_with_a_changed_record(root: Path, held: str, fault: str) -> None:
    base_with_a_fault(root, held)
    (root / "d.py").write_text(GOOD)
    if held == "no record":
        todos(root, 2)
    commit(root, "Old findings alone")
    update_origin(root, "main")
    build_the_update(root)
    change_the_record(root, fault)
    commit(root, "A changed record")


@pytest.mark.parametrize("held", ["no record", "a record"])
@pytest.mark.parametrize("fault", FAULTS)
def test_a_changed_record_of_an_update_passes_after_its_named_steps(
    project: Path, tmp_path: Path, fault: str, held: str
) -> None:
    update_with_a_changed_record(project, held, fault)
    for forge in ("github", "gitlab"):
        with judged_at(project, tmp_path, forge, "main"):
            state = debt_rules.judged_state(project, "origin/main", False)
            assert state == f"update request, {JOINED[held]}"
            assert update_judged(project, False) == f"{HEAD}{fault}; {RECORD_AGAIN}"
    assert debt.record(project, [], set(), {}, update=True) == 0
    commit(project, "The record")
    assert update_judged(project, False) == ""
    debt.require_shrink(project, "origin/main", full=True)


@pytest.mark.parametrize("forge", ["github", "gitlab"])
@pytest.mark.parametrize("fault", FAULTS)
def test_a_changed_record_names_update_pr_only_in_a_pull_request_of_the_update_branch(
    project: Path, tmp_path: Path, fault: str, forge: str
) -> None:
    """`update-pr` pushes no other branch, and a change on the base is no change of the update branch."""
    update_with_a_changed_record(project, "no record", fault)
    older = f"{HEAD}{fault}; {OLD_AGAIN}{' on this branch' if fault != WAITS else ''}"
    assert update_judged(project, False) == older
    git(project, "switch", "-qc", "my-update")
    with judged_at(project, tmp_path, forge, "main"):
        assert update_judged(project, False) == older
    landed = {**ci_env(tmp_path, forge, push=True), "GITHUB_REF_NAME": "main"}
    landed |= {"CI_COMMIT_BRANCH": "main"}
    with mock.patch.dict(os.environ, landed):
        assert update_judged(project, False) == older
