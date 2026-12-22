"""The ticked Regression row rule against a generated table of each invariant: the range it reads and the Git starts it adds."""

from collections import Counter
from pathlib import Path
from unittest.mock import Mock

import pytest
from conftest import commit, git, init
from test_independent_failures import NO_FILE, _faults, _git_starts, _rows_and_test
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


def _rows_case(
    root: Path, monkeypatch: pytest.MonkeyPatch, rows: int, tests: int, state: str
) -> str:
    init(root)
    write(root, {"README.md": "x\n"})
    start = commit(root, "base")
    git(root, "branch", "-M", "work")
    cases = "ab"[:tests]
    lines = [
        f"- [x] Regression: row {r} skips tax; "
        + ("`total`" if state == "faulted" else f"`src/f{r}.py`")
        + " → "
        + " ".join(f"`tests/test_r{r}.py::test_{c}`" for c in cases)
        for r in range(rows)
    ]
    monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    write(root, {PLAN: fix_plan("\n".join(lines))})
    commit(root, "plan")
    body = "".join(f"def test_{c}():\n    assert True\n" for c in cases)
    write(root, {f"tests/test_r{r}.py": body for r in range(rows)})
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
    for path in ("local", "push", "ci")
]


def _starts(
    root: Path, monkeypatch: pytest.MonkeyPatch, cell: str
) -> tuple[list[str], int]:
    import ship_record

    rows, tests, state, path = cell.split("-")
    start = _rows_case(root, monkeypatch, int(rows), int(tests), state)
    scope = ("main", start) if path == "ci" else None
    monkeypatch.setattr(ship_record, "shipped_scope", Mock(return_value=scope))
    if path == "push":
        monkeypatch.setenv("HARD_ENG_PUSH_REF", "refs/heads/work")
    return _git_starts(root, start)


BASE_STARTS = {
    "1-1-faulted-local": 8,
    "1-1-faulted-push": 4,
    "1-1-faulted-ci": 8,
    "1-1-merge-local": 8,
    "1-1-merge-push": 4,
    "1-1-merge-ci": 8,
    "1-1-normal-local": 8,
    "1-1-normal-push": 4,
    "1-1-normal-ci": 8,
    "1-2-faulted-local": 12,
    "1-2-faulted-push": 4,
    "1-2-faulted-ci": 12,
    "1-2-merge-local": 12,
    "1-2-merge-push": 4,
    "1-2-merge-ci": 12,
    "1-2-normal-local": 12,
    "1-2-normal-push": 4,
    "1-2-normal-ci": 12,
    "2-1-faulted-local": 12,
    "2-1-faulted-push": 4,
    "2-1-faulted-ci": 12,
    "2-1-merge-local": 12,
    "2-1-merge-push": 4,
    "2-1-merge-ci": 12,
    "2-1-normal-local": 12,
    "2-1-normal-push": 4,
    "2-1-normal-ci": 12,
    "2-2-faulted-local": 20,
    "2-2-faulted-push": 4,
    "2-2-faulted-ci": 20,
    "2-2-merge-local": 20,
    "2-2-merge-push": 4,
    "2-2-merge-ci": 20,
    "2-2-normal-local": 20,
    "2-2-normal-push": 4,
    "2-2-normal-ci": 20,
    "3-1-faulted-local": 16,
    "3-1-faulted-push": 4,
    "3-1-faulted-ci": 16,
    "3-1-merge-local": 16,
    "3-1-merge-push": 4,
    "3-1-merge-ci": 16,
    "3-1-normal-local": 16,
    "3-1-normal-push": 4,
    "3-1-normal-ci": 16,
    "3-2-faulted-local": 28,
    "3-2-faulted-push": 4,
    "3-2-faulted-ci": 28,
    "3-2-merge-local": 28,
    "3-2-merge-push": 4,
    "3-2-merge-ci": 28,
    "3-2-normal-local": 28,
    "3-2-normal-push": 4,
    "3-2-normal-ci": 28,
}
FAULTED_IN_SHIPPED_SCOPE = {
    f"{rows}-{tests}-faulted-ci" for rows in (1, 2, 3) for tests in (1, 2)
}


def _allowed(cell: str) -> int:
    _, _, state, path = cell.split("-")
    if cell in FAULTED_IN_SHIPPED_SCOPE:
        return 2
    return 0 if path == "push" or state == "normal" else 1


def test_the_row_rule_adds_at_most_one_git_start_in_a_run(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    added: dict[str, int] = {}
    for cell in S_CELLS:
        with monkeypatch.context() as patched:
            _, starts = _starts(tmp_path / cell, patched, cell)
        added[cell] = starts - BASE_STARTS[cell]
    wrong = {
        cell: extra
        for cell, extra in added.items()
        if extra > _allowed(cell) or (cell in FAULTED_IN_SHIPPED_SCOPE and extra != 2)
    }
    assert wrong == {}
    assert sorted(Counter(added.values()).items()) == [(0, 30), (1, 18), (2, 6)]
