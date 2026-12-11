"""Real repositories with real worktrees for the worktree tidy tests; only lsof is answered at the command boundary."""

from __future__ import annotations

import json
import os
from pathlib import Path

import worktree_cleanup
from conftest import commit, git, init
from worktree_cleanup import Plan, Ran, plan_tidy

NOW = 2_000_000_000.0
OLD = NOW - 3 * 24 * 3600
REAL_RUN = worktree_cleanup.run_command
POLICY: dict[str, object] = {
    "checks": ["hard-eng"],
    "ui_paths": [],
    "ci_seconds": 180,
    "pre_push_seconds": 180,
    "delivery": [],
}


def project(
    tmp_path: Path,
    base: str | None = None,
    files: dict[str, str] | None = None,
    ignore: str = "",
) -> Path:
    """A main checkout on `main`; a `base` other than main writes the shipping policy that names it, before the branch is made; `files` are tracked and `ignore` is the .gitignore."""
    main = tmp_path / "main"
    init(main)
    git(main, "branch", "-M", "main")
    (main / "app.txt").write_text("app\n")
    for name, text in (files or {}).items():
        (main / name).write_text(text)
    if ignore:
        (main / ".gitignore").write_text(ignore)
    if base is not None:
        (main / "hard-eng.gates.json").write_text(
            json.dumps({"version": 1, "shipping": {"base": base, **POLICY}})
        )
    commit(main, "base")
    if base is not None and base != "main":
        git(main, "branch", base)
    return main


ALLOW = ("-c", "protocol.file.allow=always")


def add_part(tmp_path: Path, main: Path, name: str = "part") -> None:
    """A submodule `part` in the main checkout, cloned from a local repository that is its remote; `name` is the name that Git keeps its repository under."""
    module = tmp_path / "module"
    init(module)
    (module / "part.txt").write_text("part\n")
    commit(module, "part")
    git(main, *ALLOW, "submodule", "add", "-q", "--name", name, str(module), "part")
    commit(main, "add the part")


def start_part(task: Path) -> Path:
    git(task, *ALLOW, "submodule", "update", "--init", "-q")
    return task / "part"


def add_origin(main: Path) -> Path:
    """A bare origin that holds every local branch, with `main` as its default branch."""
    bare = main.parent / "origin.git"
    git(main.parent, "init", "-q", "--bare", str(bare))
    git(main, "remote", "add", "origin", str(bare))
    git(main, "push", "-q", "origin", "--all")
    git(main, "remote", "set-head", "origin", "main")
    return bare


def worktree(
    main: Path,
    name: str,
    *,
    change: str | None = "x",
    start: str = "main",
    detach: bool = False,
) -> Path:
    path = main.parent / name
    if detach:
        git(main, "worktree", "add", "-q", "--detach", str(path), start)
    else:
        git(main, "worktree", "add", "-qb", name, str(path), start)
    if change is not None:
        (path / f"{name}.txt").write_text(change)
        commit(path, f"work on {name}")
    return path


def idle(path: Path, when: float = OLD) -> None:
    git_dir = Path(git(path, "rev-parse", "--absolute-git-dir"))
    for mark in (git_dir / "index", git_dir / "logs/HEAD"):
        os.utime(mark, (when, when))


def land_by_rebase(main: Path, branch: str, into: str = "main") -> str:
    """The branch's patches reach the target as new commits."""
    git(main, "switch", "-q", into)
    git(main, "cherry-pick", "-x", f"{into}..{branch}")
    tip = git(main, "rev-parse", "HEAD")
    git(main, "switch", "-q", "main")
    return tip


def land_by_squash(main: Path, branch: str, into: str = "main") -> str:
    """One new commit holds all of the branch's changes."""
    git(main, "switch", "-q", into)
    git(main, "merge", "--squash", branch)
    tip = commit(main, f"squash {branch}")
    git(main, "switch", "-q", "main")
    return tip


def runner(busy: tuple[Path, ...] = ()) -> worktree_cleanup.Runner:
    """lsof reports the given folders, and one far folder so that an empty list still counts as an answer."""
    folders = [*busy, Path("/nowhere-in-use")]

    def run(command: list[str], cwd: Path) -> Ran:
        if command[0] == "lsof":
            return Ran(0, "".join(f"p1\nn{folder}\n" for folder in folders))
        return REAL_RUN(command, cwd)

    return run


def plan_for(main: Path, base: str, busy: tuple[Path, ...] = ()) -> Plan:
    return plan_tidy(main, base, runner(busy), NOW)


def removed(plan: Plan) -> list[str]:
    return [action.what for action in plan.actions]


def why_kept(plan: Plan, path: Path) -> str:
    return dict(line.split(": ", 1) for line in plan.kept)[str(path)]
