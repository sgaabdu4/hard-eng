"""The ticked Regression row rule against a generated table of each invariant: the range it reads and the Git starts it adds."""

from pathlib import Path

import pytest
from conftest import commit, git, init
from test_independent_failures import NO_FILE, _faults, _rows_and_test
from test_plan_order import FIX, TEST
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
