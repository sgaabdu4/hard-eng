import os
import shutil
import signal
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from types import SimpleNamespace

import fold as fold_module
import plan_parent
import pytest
import regression_red
from conftest import commit, git
from fold import fold
from test_fold import cite, code
from test_plan_order import PLAN, TEST, plan, write

DRIVER = """
import os, sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
from fold import fold_command
code = fold_command(Path.cwd(), sys.argv[3:])
if sys.argv[2] != "0":
    os.kill(os.getpid(), int(sys.argv[2]))
sys.exit(code)
"""
STAGES = (
    "before the checks",
    "in the checks",
    "at the start of the landing",
    "in the landing",
    "after it",
)
LANDING = STAGES[2:4]
SHIM = """#!/bin/sh
fire() {{
    [ -f "$MARK" ] || {{ : > "$MARK"; kill -s "$SIGNAL" 0; }}
}}
case "$STAGE:$*" in
    "before the checks:symbolic-ref -q HEAD") fire ;;
    "in the checks:commit-tree "*) : > "$MARK.built" ;;
    "in the checks:"*" log "*"-U0"*) [ -f "$MARK.built" ] && fire ;;
    "at the start of the landing:update-ref "*) fire ;;
    "in the landing:update-ref "*)
        {git} "$@"
        trap "" INT TERM
        fire
        exit 0
        ;;
esac
exec {git} "$@"
"""


def shimmed(folder: Path) -> str:
    """A PATH whose `git` sends a signal at a named command."""
    folder.mkdir()
    shim = folder / "git"
    shim.write_text(SHIM.format(git=shutil.which("git")))
    shim.chmod(0o755)
    return f"{folder}{os.pathsep}{os.environ['PATH']}"


def work_branch(root: Path, monkeypatch: pytest.MonkeyPatch) -> str:
    monkeypatch.setenv("GIT_COMMITTER_DATE", "2026-01-01T00:00:00+00:00")
    base = git(root, "rev-parse", "HEAD")
    write(root, PLAN, plan())
    commit(root, "plan first")
    write(root, TEST, "def test_works():\n    assert True\n")
    commit(root, "test")
    one = code(root, "one", "one")
    code(root, "two", "two")
    code(root, "three", "three")
    cite(root, one[:9])
    commit(root, "plan cites")
    monkeypatch.delenv("GIT_COMMITTER_DATE")
    return base


def state(root: Path) -> tuple[str, str, str, bytes]:
    return (
        git(root, "rev-parse", "HEAD"),
        git(root, "reflog", "--format=%H %gs"),
        git(root, "ls-files", "-s"),
        (root / PLAN).read_bytes(),
    )


@pytest.mark.parametrize("limit", [5, 2], ids=["passing", "refused"])
@pytest.mark.parametrize("stage", STAGES)
@pytest.mark.parametrize("number", [signal.SIGINT, signal.SIGTERM])
def test_a_signal_leaves_the_branch_as_it_was_or_folded(
    repository: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    number: signal.Signals,
    stage: str,
    limit: int,
) -> None:
    base = work_branch(repository, monkeypatch)
    before = state(repository)
    mark = tmp_path / "fired"
    environment = dict(
        os.environ,
        PATH=shimmed(tmp_path / "bin"),
        STAGE=stage,
        SIGNAL=number.name.removeprefix("SIG"),
        MARK=str(mark),
    )
    hooks = str(Path(fold_module.__file__).parent)
    after = str(int(number)) if stage == "after it" else "0"
    words = ["--base", base, "--max", str(limit)]
    done = subprocess.run(
        [sys.executable, "-c", DRIVER, hooks, after, *words],
        cwd=repository,
        env=environment,
        start_new_session=True,
        capture_output=True,
        timeout=300,
        check=False,
    )
    lands = limit == 5 and stage in (*LANDING, "after it")
    if stage != "after it":
        assert mark.exists() == (limit == 5 or stage not in LANDING)
    assert done.returncode != 0
    if not lands:
        assert state(repository) == before
        return
    head, reflog, _, _ = state(repository)
    assert head != before[0]
    assert git(repository, "rev-parse", f"{head}^{{tree}}") == git(
        repository, "rev-parse", f"{before[0]}^{{tree}}"
    )
    assert git(repository, "rev-list", "--count", f"{base}..{head}") == "5"
    assert git(repository, "status", "--porcelain") == ""
    assert reflog.split("\n")[1:] == before[1].split("\n")
    assert b"Hard Eng: folded 6 commits into 5; the tree is the same." in done.stdout


def test_a_branch_that_another_command_moved_stays_moved(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = work_branch(repository, monkeypatch)
    real = fold_module._checked
    moved: list[str] = []

    def checked_then_moved(
        root: Path,
        point: str,
        old: str,
        groups: list[fold_module.Group],
    ) -> str:
        built = real(root, point, old, groups)
        git(repository, "commit", "-qm", "meanwhile", "--allow-empty")
        moved.append(git(repository, "rev-parse", "HEAD"))
        return built

    monkeypatch.setattr(fold_module, "_checked", checked_then_moved)
    with pytest.raises(subprocess.CalledProcessError):
        fold(repository, base, 5)
    assert git(repository, "rev-parse", "HEAD") == moved[0]
    assert git(repository, "status", "--porcelain") == ""


@pytest.mark.parametrize("check", ["history rule", "replay tree"])
def test_a_failed_check_says_that_the_branch_did_not_move(
    repository: Path, monkeypatch: pytest.MonkeyPatch, check: str
) -> None:
    base = work_branch(repository, monkeypatch)
    before = state(repository)
    calls: list[object] = []

    def jobs(root: Path, point: str, *judged: str) -> list[Callable[[], object]]:
        def rule() -> None:
            if (judged or (git(repository, "rev-parse", "HEAD"),))[0] != before[0]:
                raise ValueError("a history rule broke")

        return [rule]

    def candidates(root: Path, point: str) -> list[SimpleNamespace]:
        calls.append(point)
        moved = SimpleNamespace(
            path="t", leaf="l", node="n", files=frozenset(), fix_sha=before[0]
        )
        return [moved] if len(calls) == 2 else []

    if check == "history rule":
        monkeypatch.setattr(plan_parent, "history_jobs", jobs)
        said = "fold added a history problem: a history rule broke"
    else:
        monkeypatch.setattr(regression_red, "regression_candidates", candidates)
        said = "fold changed a Regression replay tree"
    with pytest.raises(ValueError) as refused:
        fold(repository, base, 5)
    assert str(refused.value) == f"{said}; the branch did not move."
    assert state(repository) == before


def files_of(root: Path) -> dict[str, bytes]:
    """Every file of the checkout and of its Git folder, without the object store."""
    return {
        name.as_posix(): path.read_bytes()
        for path in root.rglob("*")
        if path.is_file()
        and (name := path.relative_to(root)).parts[:2] != (".git", "objects")
    }


def test_a_fold_writes_the_branch_ref_and_no_other_file(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = work_branch(repository, monkeypatch)
    write(repository, "src/one.txt", "staged\n")
    git(repository, "add", "src/one.txt")
    write(repository, "src/two.txt", "unstaged\n")
    write(repository, "notes.txt", "untracked\n")
    status = git(repository, "status", "--porcelain")
    os.utime(repository / "src/three.txt", (1_000_000_000, 1_000_000_000))
    before = files_of(repository)
    assert fold(repository, base, 5) == 0
    after = files_of(repository)
    branch = git(repository, "symbolic-ref", "HEAD")
    changed = {name for name in before | after if before.get(name) != after.get(name)}
    assert changed == {f".git/{branch}", f".git/logs/{branch}", ".git/logs/HEAD"}
    assert git(repository, "status", "--porcelain") == status
