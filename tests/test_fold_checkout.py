import shutil
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

import fold as fold_module
import pytest
from conftest import commit, git
from fold import fold
from test_fold import planned_steps, regression_plan, subjects
from test_fold_heads import step_branch
from test_plan_hotfix import hotfix_branch
from test_plan_order import PLAN, TEST, plan, write

ZERO = "def test_0():\n    assert True\n"
CAPTURE = "features/effort/shot.png"
DRAFT = "features/draft/PLAN.md"
ROWS = regression_plan((f"{TEST}::test_0", "src/fix0.py"))
LOADS = """
import sys
sys.path.insert(0, sys.argv[1])
from pathlib import Path
from plan_parent import history_jobs
from plans import plan_folders
for rule in history_jobs(Path.cwd(), sys.argv[2]):
    try:
        rule()
    except ValueError:
        pass
plan_folders(Path.cwd())
print("plan_texts" in sys.modules)
"""
type Change = Callable[[Path], None]


def fixed_branch(root: Path, text: str) -> str:
    steps = (TEST, ZERO), ("src/fix0.py", "x = 1\n")
    others = ("src/a.py", "a = 1\n"), ("src/b.py", "b = 1\n")
    return planned_steps(root, text, *steps, *others)


def unrowed_branch(root: Path) -> str:
    return fixed_branch(root, plan())


def rowed_branch(root: Path) -> str:
    return fixed_branch(root, ROWS)


def base_plan_branch(root: Path) -> str:
    write(root, PLAN, ROWS)
    commit(root, "plan on the base")
    base = git(root, "rev-parse", "HEAD")
    for name, text in (
        (TEST, ZERO),
        ("src/fix0.py", "x = 1\n"),
        (TEST, ZERO + "\n"),
        ("src/fix0.py", "x = 2\n"),
    ):
        write(root, name, text)
        commit(root, name)
    return base


def captured_branch(root: Path) -> str:
    steps = ("src/a.py", "a = 1\n"), (CAPTURE, "one"), ("src/b.py", "b = 1\n")
    return planned_steps(root, plan(), *steps)


def loose_capture_branch(root: Path) -> str:
    base = git(root, "rev-parse", "HEAD")
    for name in ("src/a.py", "features/draft/shot.png", "src/b.py"):
        write(root, name, "one\n")
        commit(root, name)
    return base


def writes(name: str, text: str) -> Change:
    return lambda root: write(root, name, text)


def removes(name: str) -> Change:
    return lambda root: (root / name).unlink()


CASES: dict[str, tuple[Callable[[Path], str], int, Change]] = {
    "a draft row": (unrowed_branch, 2, writes(PLAN, ROWS)),
    "a draft plan": (unrowed_branch, 2, writes(DRAFT, ROWS)),
    "a removed row": (rowed_branch, 4, writes(PLAN, plan())),
    "a broken status": (rowed_branch, 4, writes(PLAN, "Status: ?\n")),
    "a removed plan": (rowed_branch, 4, removes(PLAN)),
    "a removed plan folder": (captured_branch, 3, removes(PLAN)),
    "a removed plan of the base": (base_plan_branch, 3, removes(PLAN)),
    "a new plan folder": (loose_capture_branch, 1, writes(DRAFT, plan())),
}


def verdict(root: Path, base: str, limit: int) -> tuple[object, list[str]]:
    try:
        result: object = fold(root, base, limit)
    except ValueError as error:
        result = str(error).split(":", 1)[0]
    return result, subjects(root, base)


@pytest.mark.parametrize("case", CASES)
def test_the_checkout_changes_no_fold_verdict(
    repository: Path, tmp_path: Path, case: str
) -> None:
    build, limit, change = CASES[case]
    base = build(repository)
    clean = tmp_path / "clean"
    shutil.copytree(repository, clean, symlinks=True)
    change(repository)
    assert verdict(repository, base, limit) == verdict(clean, base, limit)


@pytest.mark.parametrize("build", [hotfix_branch, step_branch])
def test_a_check_of_the_checkout_loads_no_reader_of_another_commit(
    repository: Path, build: Callable[[Path], str]
) -> None:
    point = build(repository)
    hooks = str(Path(fold_module.__file__).parent)
    done = subprocess.run(
        [sys.executable, "-c", LOADS, hooks, point],
        cwd=repository,
        capture_output=True,
        text=True,
        timeout=300,
        check=True,
    )
    assert done.stdout.splitlines()[-1] == "False"
