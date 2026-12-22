"""What the judge of an update prints about an update, a join and a changed record, and what the debt rule asks of a fix on a join."""

import json
import os
import subprocess
from collections import Counter
from collections.abc import Callable, Generator
from contextlib import AbstractContextManager, contextmanager
from functools import partial
from pathlib import Path
from unittest import mock

import debt
import debt_change
import debt_update
import pytest
import release_history
from ci_jobs import NO_LANGUAGES, LanguageFilter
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


def judged(root: Path, base: str, languages: LanguageFilter = NO_LANGUAGES) -> str:
    """What the debt rule and the judge of an update print about this change; empty when both pass."""
    try:
        debt.require_shrink(root, base, full=True)
        debt_update.judge_update(root, base, (GROUPS, GROUPS), lint(root), languages)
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


def test_a_fix_commit_on_the_join_itself_is_refused(project: Path) -> None:
    branches_with_a_fault(project, "a record", "develop")
    merge_commit(project, "join")
    adopt(project)
    amend_debt(project)
    (project / "d.py").write_text(GOOD)
    commit(project, "Fix the finding on the join")
    with pytest.raises(ValueError, match="this PR must bring|does not count this PR"):
        debt.require_shrink(project, "origin/develop", full=True)


def landed_on_develop(folder: Path, forge: str) -> AbstractContextManager[object]:
    """CI judges a push that is on develop already."""
    pushed = {**ci_env(folder, forge, push=True), "GITHUB_REF_NAME": "develop"}
    return mock.patch.dict(os.environ, pushed)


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


def update_judged(
    root: Path, fault: bool, languages: LanguageFilter = NO_LANGUAGES
) -> str:
    """What the judge prints about the update; with the `fault`, a check fails that no record can hold."""
    failed = ({"./tests"}, {"./tests": "1 failed"}) if fault else (set(), {})
    try:
        run = ([*GROUPS, CHECK], [CHECK])
        debt_update.judge_update(root, "origin/main", run, failed, languages)
    except ValueError as refused:
        return str(refused)
    return ""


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


def update(held: str, root: Path, tmp_path: Path, forge: str) -> str:
    base_with_a_fault(root, held)
    build_the_update(root)
    with judged_at(root, tmp_path, forge, "main"):
        return update_judged(root, True)


def update_on_fixed_lines(
    gate: bool, languages: LanguageFilter, root: Path, tmp_path: Path, forge: str
) -> str:
    """The base holds 30 recorded lines that are fixed there, in a gate that this release did not change or in a rule."""
    base_with_a_fault(root, "a record")
    if gate:
        lines = [f"a{n}.py: F{n} bad" for n in range(30)]
        record = debt.Record({"./lint": Counter(lines)}, {}, [(30, 0)])
        (root / debt.DEBT_FILE).write_text(record.text())
    (root / "src/many.py").write_text(GOOD)
    commit(root, "The old findings are gone, and the record holds them")
    update_origin(root, "main")
    git(root, "switch", "-qC", "hard-eng/update", "origin/main")
    install(root, NEW)
    commit(root, "Update Hard Eng")
    with judged_at(root, tmp_path, forge, "main"):
        return update_judged(root, True, languages)


def changed_record(
    held: str, fault: str, branch: str, root: Path, tmp_path: Path, forge: str
) -> str:
    update_with_a_changed_record(root, held, fault)
    if not branch:
        pushed = {**ci_env(tmp_path, forge, push=True), "GITHUB_REF_NAME": "main"}
        with mock.patch.dict(os.environ, {**pushed, "CI_COMMIT_BRANCH": "main"}):
            return update_judged(root, False)
    git(root, "switch", "-qC", branch)
    with judged_at(root, tmp_path, forge, "main"):
        return update_judged(root, False)


def join(held: str, merging: bool, root: Path, tmp_path: Path, forge: str) -> str:
    branches_with_a_fault(root, held, "main")
    git(root, "switch", "-qc", "join", "origin/develop")
    merge = ["git", "merge", "-q", "--no-ff", "--no-edit"]
    merge += ["--no-commit"] if merging else []
    done = subprocess.run([*merge, "origin/main"], cwd=root, check=False)
    adopt(root)
    if not merging:
        finish_join_merge(root, bool(done.returncode))
    with judged_at(root, tmp_path, forge):
        return judged(root, "origin/develop")


def direct_join(held: str, root: Path, tmp_path: Path, forge: str) -> str:
    branches_with_a_fault(root, held, "main")
    develop = git(root, "rev-parse", "origin/develop")
    synthetic_ci_merge(root, develop, "origin/main")
    with mock.patch.dict(os.environ, request(tmp_path, forge, "main", "develop")):
        return judged(root, develop)


def landed_join(root: Path, tmp_path: Path, forge: str) -> str:
    branches_with_a_fault(root, "no record", "develop")
    develop = git(root, "rev-parse", "origin/develop")
    git(root, "switch", "-q", "develop")
    git(root, "merge", "-q", "--no-ff", "--no-edit", "origin/main")
    with landed_on_develop(tmp_path, forge):
        return judged(root, develop)


def join_with_fixed_lines(
    left: int,
    fault: bool,
    languages: LanguageFilter,
    landed: bool,
    root: Path,
    tmp_path: Path,
    forge: str,
) -> str:
    """The join holds `left` of its ten recorded comment lines, and with the `fault` one new line."""
    branches_with_a_fault(root, "a record", "main")
    if not fault:
        (root / "d.py").write_text(GOOD)
        commit(root, "main fixes it")
        update_origin(root, "main")
    develop = git(root, "rev-parse", "origin/develop")
    git(root, "switch", "-qc", "join", "origin/develop")
    git(root, "merge", "-q", "--no-ff", "--no-commit", "origin/main")
    todos(root, left) if left else (root / "src/many.py").write_text(GOOD)
    add_changed_files(root)
    git(root, "commit", "-q", "--no-edit")
    if not landed:
        with judged_at(root, tmp_path, forge):
            return judged(root, "origin/develop")
    git(root, "switch", "-q", "develop")
    git(root, "merge", "-q", "--ff-only", "join")
    with landed_on_develop(tmp_path, forge):
        return judged(root, develop, languages)


HEAD = "HE-DEBT-SHRINK-ONLY: "
REFUSED = f"{HEAD}./tests changed in this release and fails in a way hard-eng.debt.json cannot record; fix it on this branch"
NEVER = f"{HEAD}rule HE-NO-SWITCH-OFF has 1 finding that hard-eng.debt.json can never record; fix them on this branch"
LACKS = f"{HEAD}hard-eng.debt.json lacks 1 finding that the merged tree still fails with; fix them on this branch"
FIXED = f"{HEAD}hard-eng.debt.json holds {{}} recorded lines already fixed on this branch; {ADOPT}"
AGAIN = "run `python3 .hooks/hard-eng.py adopt --update`"
ANY = NO_LANGUAGES
PYTHON = LanguageFilter(only=("python",))
CI = PLACES[1:]
Scenario = Callable[[Path, Path, str], str]
THIRTY = DIFFERS.replace("1 line", "30 lines")
PRINTED: dict[str, tuple[Scenario, tuple[str, ...], tuple[str, ...]]] = {
    **{
        f"update, {held}": (partial(update, held), PLACES, (REFUSED, NEVER))
        for held in ("no record", "a record", "a small record", "a waiting record")
    },
    "update, fixed lines of an unchanged gate": (
        partial(update_on_fixed_lines, True, ANY),
        PLACES,
        (REFUSED, NEVER),
    ),
    "update, fixed lines of a rule": (
        partial(update_on_fixed_lines, False, ANY),
        PLACES,
        (REFUSED, NEVER, f"{HEAD}{THIRTY}; {AGAIN} on this branch"),
    ),
    "update, fixed lines of a rule, one language": (
        partial(update_on_fixed_lines, False, PYTHON),
        PLACES,
        (REFUSED,),
    ),
    **{
        f"changed record, {held}, {branch or 'landed'}, {name}": (
            partial(changed_record, held, fault, branch),
            CI if not branch else PLACES,
            (f"{HEAD}{fault}; {AGAIN}{'' if fault == WAITS else ' on this branch'}",),
        )
        for held in ("no record", "a record")
        for branch in ("hard-eng/update", "my-update", "")
        for name, fault in zip(("schedule", "lines", "mark"), FAULTS, strict=True)
    },
    **{
        f"join, {held}": (partial(join, held, False), PLACES, (NEVER, LACKS))
        for held in ("no record", "a record", "a mark of main")
    },
    **{
        f"open join, {held}": (partial(join, held, True), ("",), (NEVER, LACKS))
        for held in ("no record", "a record", "a mark of main")
    },
    **{
        f"direct join, {held}": (partial(direct_join, held), CI, (NEVER, LACKS))
        for held in ("no record", "a record")
    },
    "landed join": (landed_join, CI, (NEVER, LACKS)),
    "join, two fixed lines": (
        partial(join_with_fixed_lines, 8, False, ANY, False),
        PLACES,
        (FIXED.format(2),),
    ),
    "landed join, two fixed lines": (
        partial(join_with_fixed_lines, 8, False, ANY, True),
        CI,
        (FIXED.format(2),),
    ),
    "landed join, ten fixed lines and a new one": (
        partial(join_with_fixed_lines, 0, True, ANY, True),
        CI,
        (NEVER, LACKS),
    ),
    "landed join, ten fixed lines and a new one, one language": (
        partial(join_with_fixed_lines, 0, True, PYTHON, True),
        CI,
        (LACKS,),
    ),
}


@pytest.mark.parametrize(
    ("row", "forge"),
    [(row, forge) for row, (_, places, _) in PRINTED.items() for forge in places],
)
def test_the_judge_of_an_update_prints_the_lines_of_the_release_before_this_change(
    project: Path, tmp_path: Path, row: str, forge: str
) -> None:
    """The lines are written by hand from a run of that release."""
    scenario, _, lines = PRINTED[row]
    assert scenario(project, tmp_path, forge).splitlines() == list(lines)
