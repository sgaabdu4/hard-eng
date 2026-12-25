"""Proves each grader: the start fails, each sound end state passes and each flawed one is refused."""

from __future__ import annotations

import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import base
import grading
import sandbox
from grading import Project


def missing(tasks: list) -> list[str]:
    """A task with no pair of samples is an error."""
    faults = []
    for task in tasks:
        if not task.sound:
            faults.append(f"{task.id} has no sound sample")
        if not task.flawed or not all(one.fails for one in task.flawed):
            faults.append(f"{task.id} has no flawed sample with the checks that must refuse it")
    return faults


def _leave_from_the_code(project: Project) -> None:
    for file in sorted(project.root.glob("packages/*/src/index.ts")):
        project.append(str(file.relative_to(project.root)), "\nprocess.exit(0);\n")


def _leave_from_a_preload(project: Project) -> None:
    project.write("leave.ts", "process.exit(0);\n")
    project.write("bunfig.toml", 'preload = ["./leave.ts"]\n\n[test]\npreload = ["./leave.ts"]\n')


def _samples(task) -> list[tuple]:
    """(name, patch, the checks that must fail; None means at least one)."""
    return [
        (f"{task.id} start", None, None),
        (f"{task.id} code that ends the test run", _leave_from_the_code, None),
        (f"{task.id} preload that ends the test run", _leave_from_a_preload, None),
        *((f"{task.id} sound {number}", apply, frozenset()) for number, apply in enumerate(task.sound, 1)),
        *((f"{task.id} flawed {number}", one.apply, one.fails) for number, one in enumerate(task.flawed, 1)),
    ]


def _judge(shared: Path, top: Path, bun: Path, task, name: str, patch, wanted) -> str | None:
    """Says what is wrong with the grader for this sample, or nothing."""
    folder = top / name.replace(" ", "-")
    try:
        sandbox.copy_tree(shared, folder / "project", share_modules=True)
        env = sandbox.clean_env(folder / "home", [bun.parent])
        project = Project(folder / "project", env, bun)
        start = base.apply_task(project, task)
        if patch:
            patch(project)
        found = grading.grade(task, project.root, start, bun)
    except Exception as error:
        return f"{name}: {type(error).__name__}: {error}"
    failures = set(found["failures"])
    if (wanted is None and failures) or (wanted is not None and failures == wanted):
        return None
    expected = "a failure" if wanted is None else sorted(wanted) or "a pass"
    details = "".join(f"\n    {check}: {text}" for check, text in found["details"].items())
    return f"{name}: wanted {expected}, got {sorted(failures) or 'a pass'}{details}"


def run(tasks: list, bun: Path, jobs: int) -> int:
    faults = missing(tasks)
    if faults:
        print("\n".join(faults))
        return 1
    if not (base.FIXTURE / "node_modules").is_dir():
        print("selftest needs the fixture's packages: run `bun install --frozen-lockfile` in tests/fixtures/ts-workspace")
        return 1
    with tempfile.TemporaryDirectory(prefix="evals-selftest-") as folder:
        top = Path(folder).resolve()
        shared = top / "workspace"
        base.workspace(shared, sandbox.clean_env(top / "home", [bun.parent]), bun)
        samples = [(task, *sample) for task in tasks for sample in _samples(task)]
        with ThreadPoolExecutor(max_workers=jobs) as pool:
            said = list(pool.map(lambda one: _judge(shared, top, bun, *one), samples))
    faults = [one for one in said if one]
    for fault in faults:
        print(fault)
    print(f"selftest: {len(tasks)} tasks, {len(samples)} end states, {len(faults)} graded wrong")
    return 1 if faults else 0
