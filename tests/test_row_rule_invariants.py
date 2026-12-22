"""The ticked Regression row rule against a generated table of each invariant: the range it reads and the Git starts it adds."""

from collections import Counter
from pathlib import Path

import pytest
from conftest import commit, git, init
from test_independent_failures import (
    GATES,
    NO_FILE,
    _ci_request,
    _faults,
    _git_starts,
    _rows_and_test,
)
from test_plan_order import FIX, PLAN, TEST, fix_plan
from test_swift import write

START = "a = 0\nb = 0\nc = 0\nd = 0\ne = 0\n"
ROW = f"- [x] Regression: the total skips tax; `{FIX}` → `{TEST}::test_tax`"


def _set(root: Path, line: int) -> None:
    rows = (root / FIX).read_text().splitlines()
    rows[line] = rows[line].replace("0", "1")
    write(root, {FIX: "\n".join(rows) + "\n"})


def _merge(root: Path, side: str, *edit: int) -> None:
    git(root, "merge", "-q", "--no-ff", "--no-commit", side)
    for line in edit:
        _set(root, line)
    commit(root, f"merge {side}")


def _moved_base(
    root: Path, monkeypatch: pytest.MonkeyPatch, shape: str, joined: bool
) -> dict[str, str]:
    init(root)
    write(root, {FIX: START, "README.md": "x\n"})
    start = commit(root, "base")
    git(root, "branch", "-M", "develop")
    git(root, "checkout", "-q", "-b", "work")
    _rows_and_test(root, monkeypatch, ROW)
    if shape == "normal":
        _set(root, 4)
        commit(root, "fix")
    if shape == "merge":
        git(root, "checkout", "-q", "-b", "side", start)
        write(root, {"docs/side.md": "x\n"})
        commit(root, "side")
        git(root, "checkout", "-q", "work")
        _merge(root, "side", 4)
    for line in (0, 1) if joined else (0,):
        git(root, "checkout", "-q", "develop")
        if shape == "base-only":
            _set(root, line)
        else:
            write(root, {f"docs/base{line}.md": "x\n"})
        commit(root, "the base moves on")
        git(root, "checkout", "-q", "work")
        if joined and line == 0:
            _merge(root, "develop")
    return {
        "merge-base": git(root, "merge-base", "develop", "HEAD"),
        "tip": git(root, "rev-parse", "develop"),
        "name": "develop",
    }


D_FAULTED = {("faulted", "local"), ("base-only", "local")}


@pytest.mark.parametrize("path", ["local", "push"])
@pytest.mark.parametrize("joined", [False, True], ids=["moved", "joined-then-moved"])
@pytest.mark.parametrize("shape", ["faulted", "normal", "merge", "base-only"])
def test_the_row_rule_reads_only_the_branch_own_change(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    shape: str,
    joined: bool,
    path: str,
) -> None:
    root = tmp_path / "repository"
    points = _moved_base(root, monkeypatch, shape, joined)
    if path == "push":
        monkeypatch.setenv("HARD_ENG_PUSH_REF", "refs/heads/work")
    wanted = [NO_FILE] if (shape, path) in D_FAULTED else []
    assert {form: _faults(root, at) for form, at in points.items()} == {
        form: wanted for form in points
    }


def _dated(monkeypatch: pytest.MonkeyPatch, when: str) -> None:
    monkeypatch.setenv("GIT_AUTHOR_DATE", when)
    monkeypatch.setenv("GIT_COMMITTER_DATE", when)


@pytest.mark.parametrize("develop_first", [True, False])
def test_two_merge_bases_give_no_refusal_that_the_merge_base_form_lacks(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, develop_first: bool
) -> None:
    root = tmp_path / "repository"
    init(root)
    write(root, {FIX: START, "README.md": "x\n"})
    commit(root, "base")
    git(root, "branch", "-M", "develop")
    git(root, "checkout", "-q", "-b", "work")
    early, late = "2026-01-01T00:00:00", "2026-01-02T00:00:00"
    git(root, "checkout", "-q", "develop")
    _dated(monkeypatch, early if develop_first else late)
    _set(root, 4)
    edit = commit(root, "the base edits the named file")
    git(root, "checkout", "-q", "work")
    _dated(monkeypatch, late if develop_first else early)
    write(root, {"docs/work.md": "x\n"})
    own = commit(root, "the branch edits another file")
    monkeypatch.delenv("GIT_AUTHOR_DATE")
    monkeypatch.delenv("GIT_COMMITTER_DATE")
    git(root, "merge", "-q", "--no-ff", "-m", "join the base", edit)
    git(root, "checkout", "-q", "develop")
    git(root, "merge", "-q", "--no-ff", "-m", "join the branch", own)
    git(root, "checkout", "-q", "work")
    _rows_and_test(root, monkeypatch, ROW)
    assert len(git(root, "merge-base", "--all", "develop", "HEAD").split()) == 2
    merge_base = set(_faults(root, git(root, "merge-base", "develop", "HEAD")))
    for point in (git(root, "rev-parse", "develop"), "develop"):
        assert set(_faults(root, point)) <= merge_base


def _rows(rows: int, tests: int, faulted: bool, tag: str) -> tuple[str, dict[str, str]]:
    cases = "ab"[:tests]
    lines = [
        f"- [x] Regression: row {tag}{r} skips tax; "
        + ("`total`" if faulted else f"`src/f{r}.py`")
        + " → "
        + " ".join(f"`tests/test_{tag}{r}.py::test_{c}`" for c in cases)
        for r in range(rows)
    ]
    body = "".join(f"def test_{c}():\n    assert True\n" for c in cases)
    return "\n".join(lines), {f"tests/test_{tag}{r}.py": body for r in range(rows)}


def _rows_case(
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    rows: int,
    tests: int,
    state: str,
    first: dict[str, str] | None = None,
) -> str:
    init(root)
    write(root, {"README.md": "x\n", **(first or {})})
    start = commit(root, "base")
    git(root, "branch", "-M", "work")
    lines, files = _rows(rows, tests, state == "faulted", "r")
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    write(root, {PLAN: fix_plan(lines)})
    commit(root, "plan")
    write(root, files)
    commit(root, "failing tests")
    fixes = {f"src/f{r}.py": "x = 1\n" for r in range(rows)}
    if state == "normal":
        write(root, fixes)
        commit(root, "fix")
    if state == "merge":
        git(root, "checkout", "-q", "-b", "side", start)
        write(root, {"docs/side.md": "x\n"})
        commit(root, "side")
        git(root, "checkout", "-q", "work")
        git(root, "merge", "-q", "--no-ff", "--no-commit", "side")
        write(root, fixes)
        commit(root, "merge side with the fix")
    return start


S_CELLS = [
    f"{rows}-{tests}-{state}-{path}"
    for rows in (1, 2, 3)
    for tests in (1, 2)
    for state in ("faulted", "merge", "normal")
    for path in ("local", "push")
]


def _starts(
    root: Path, monkeypatch: pytest.MonkeyPatch, cell: str
) -> tuple[list[str], int]:
    rows, tests, state, path = cell.split("-")
    start = _rows_case(root, monkeypatch, int(rows), int(tests), state)
    if path == "push":
        monkeypatch.setenv("HARD_ENG_PUSH_REF", "refs/heads/work")
    return _git_starts(root, start)


BASE_STARTS = {
    "1-1-faulted-local": 8,
    "1-1-faulted-push": 4,
    "1-1-merge-local": 8,
    "1-1-merge-push": 4,
    "1-1-normal-local": 8,
    "1-1-normal-push": 4,
    "1-2-faulted-local": 12,
    "1-2-faulted-push": 4,
    "1-2-merge-local": 12,
    "1-2-merge-push": 4,
    "1-2-normal-local": 12,
    "1-2-normal-push": 4,
    "2-1-faulted-local": 12,
    "2-1-faulted-push": 4,
    "2-1-merge-local": 12,
    "2-1-merge-push": 4,
    "2-1-normal-local": 12,
    "2-1-normal-push": 4,
    "2-2-faulted-local": 20,
    "2-2-faulted-push": 4,
    "2-2-merge-local": 20,
    "2-2-merge-push": 4,
    "2-2-normal-local": 20,
    "2-2-normal-push": 4,
    "3-1-faulted-local": 16,
    "3-1-faulted-push": 4,
    "3-1-merge-local": 16,
    "3-1-merge-push": 4,
    "3-1-normal-local": 16,
    "3-1-normal-push": 4,
    "3-2-faulted-local": 28,
    "3-2-faulted-push": 4,
    "3-2-merge-local": 28,
    "3-2-merge-push": 4,
    "3-2-normal-local": 28,
    "3-2-normal-push": 4,
}


def _allowed(cell: str) -> int:
    _, _, state, path = cell.split("-")
    return 0 if path == "push" or state == "normal" else 1


def test_the_row_rule_adds_at_most_one_git_start_in_a_run(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    added: dict[str, int] = {}
    for cell in S_CELLS:
        with monkeypatch.context() as patched:
            _, starts = _starts(tmp_path / cell, patched, cell)
        added[cell] = starts - BASE_STARTS[cell]
    wrong = {cell: extra for cell, extra in added.items() if extra > _allowed(cell)}
    assert wrong == {}
    assert sorted(Counter(added.values()).items()) == [(0, 24), (1, 12)]


CI_CELLS = [
    *(
        f"task-{rows}-{tests}-{state}"
        for rows in (1, 2, 3)
        for tests in (1, 2)
        for state in ("faulted", "merge", "normal")
    ),
    *(
        f"release-{rows}-{tests}-{state}"
        for rows, tests in ((1, 1), (3, 2))
        for state in ("passing", "faulted")
    ),
    "own_base-1-1-faulted",
    "no_gates-1-1-faulted",
    "gl_task-1-1-faulted",
    "gh_push_name-1-1-faulted",
    "gh_push_ref-1-1-faulted",
    "gh_push_tag-1-1-faulted",
    "gh_push_other-1-1-faulted",
    "gl_push-1-1-faulted",
]
GITHUB_PUSH = {"GITHUB_ACTIONS": "true", "GITHUB_EVENT_NAME": "push"}
GITHUB_PUSH |= {"GITHUB_REPOSITORY": "o/n"}
OTHER_RUNS = {
    "gl_task": {
        "GITLAB_CI": "true",
        "CI_MERGE_REQUEST_IID": "7",
        "CI_MERGE_REQUEST_TARGET_BRANCH_NAME": "develop",
        "CI_MERGE_REQUEST_PROJECT_PATH": "o/n",
    },
    "gh_push_name": GITHUB_PUSH
    | {"GITHUB_REF": "refs/heads/develop", "GITHUB_REF_NAME": "develop"},
    "gh_push_ref": GITHUB_PUSH | {"GITHUB_REF": "refs/heads/develop"},
    "gh_push_tag": GITHUB_PUSH
    | {"GITHUB_REF": "refs/tags/develop", "GITHUB_REF_NAME": "develop"},
    "gh_push_other": GITHUB_PUSH
    | {"GITHUB_REF": "refs/heads/feature", "GITHUB_REF_NAME": "feature"},
    "gl_push": {"GITLAB_CI": "true", "CI_COMMIT_BRANCH": "develop"},
}


def _ci_case(root: Path, monkeypatch: pytest.MonkeyPatch, cell: str) -> str:
    kind, rows, tests, state = cell.split("-")
    first = {} if kind == "no_gates" else {"hard-eng.gates.json": GATES}
    shipped = "faulted" if kind == "release" else state
    start = _rows_case(root, monkeypatch, int(rows), int(tests), shipped, first)
    for name in ("main", "develop"):
        git(root, "update-ref", f"refs/remotes/origin/{name}", start)
    if kind == "own_base":
        write(root, {"hard-eng.gates.json": GATES.replace("develop", "other")})
        commit(root, "the branch names its own shipping base")
    if kind == "release":
        git(root, "update-ref", "refs/remotes/origin/develop", "HEAD")
        lines, files = _rows(int(rows), int(tests), True, "u")
        if state == "passing":
            _, files = _rows(int(rows), int(tests), True, "r")
            files = {
                name: f"{body}def test_z():\n    pass\n" for name, body in files.items()
            }
        else:
            write(root, {"features/other/PLAN.md": fix_plan(lines)})
            commit(root, "an unshipped plan")
        write(root, files)
        commit(root, "unshipped tests")
    if kind in OTHER_RUNS:
        git(root, "remote", "add", "origin", "https://github.com/o/n.git")
        for name, value in OTHER_RUNS[kind].items():
            monkeypatch.setenv(name, value)
        return start
    _ci_request(root, monkeypatch, "main" if kind == "release" else "develop")
    return start


CI_BASE_STARTS = {
    "task-1-1-faulted": 8,
    "task-1-1-merge": 8,
    "task-1-1-normal": 8,
    "task-1-2-faulted": 12,
    "task-1-2-merge": 12,
    "task-1-2-normal": 12,
    "task-2-1-faulted": 12,
    "task-2-1-merge": 12,
    "task-2-1-normal": 12,
    "task-2-2-faulted": 20,
    "task-2-2-merge": 20,
    "task-2-2-normal": 20,
    "task-3-1-faulted": 16,
    "task-3-1-merge": 16,
    "task-3-1-normal": 16,
    "task-3-2-faulted": 28,
    "task-3-2-merge": 28,
    "task-3-2-normal": 28,
    "release-1-1-passing": 8,
    "release-1-1-faulted": 12,
    "release-3-2-passing": 28,
    "release-3-2-faulted": 52,
    "own_base-1-1-faulted": 8,
    "no_gates-1-1-faulted": 8,
    "gl_task-1-1-faulted": 8,
    "gh_push_name-1-1-faulted": 8,
    "gh_push_ref-1-1-faulted": 8,
    "gh_push_tag-1-1-faulted": 8,
    "gh_push_other-1-1-faulted": 8,
    "gl_push-1-1-faulted": 8,
}


def _ci_wanted(cell: str) -> tuple[int, int, bool]:
    kind, rows, tests, state = cell.split("-")
    if kind not in ("task", "gl_task") or state == "normal":
        return 0, 0, True
    return 1, (int(rows) * int(tests) if state == "faulted" else 0), True


def test_ci_judges_rows_only_in_a_task_request_at_one_git_start(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from project_files import keeping

    found: dict[str, tuple[int, int, bool]] = {}
    for cell in CI_CELLS:
        with monkeypatch.context() as patched, keeping("references"):
            start = _ci_case(tmp_path / cell, patched, cell)
            faults, starts = _git_starts(tmp_path / cell, start)
        rows = all("the ticked Regression row of" in fault for fault in faults)
        found[cell] = (starts - CI_BASE_STARTS[cell], len(faults), rows)
    assert found == {cell: _ci_wanted(cell) for cell in CI_CELLS}
