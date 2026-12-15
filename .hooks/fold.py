"""`fold`: join a branch's commits under the commit limit, with the same tree and the same history rule results at the end."""

from __future__ import annotations

import os
import subprocess
import tempfile
from collections.abc import Callable
from contextlib import suppress
from dataclasses import dataclass
from pathlib import Path
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from plan_order_full import OrderedRow


@dataclass
class Change:
    sha: str
    subject: str
    author: tuple[str, str, str]
    message: str
    entries: list[str]
    files: set[str]


@dataclass
class Group:
    changes: list[Change]
    plan_only: bool
    alone: bool


@dataclass
class Rules:
    plan: Callable[[str], bool]
    barriers: set[str]


type Replay = tuple[str, str, str, frozenset[str], str]


def _git(root: Path, *words: str, env: dict[str, str] | None = None) -> str:
    return subprocess.run(
        ["git", *words], cwd=root, capture_output=True, text=True, check=True, env=env
    ).stdout


def _changes(root: Path, point: str) -> list[Change]:
    if _git(root, "rev-list", "--min-parents=2", f"{point}..HEAD").strip():
        raise ValueError("fold refuses a branch with a merge commit; rebase it first.")
    text = _git(
        root,
        "-c",
        "core.quotePath=false",
        "log",
        "--reverse",
        "--raw",
        "--no-renames",
        "--no-abbrev",
        "--format=%x1e%H%x1f%s%x1f%an%x1f%ae%x1f%aI%x1f%B%x1f",
        f"{point}..HEAD",
    )
    found = []
    for record in text.split("\x1e")[1:]:
        sha, subject, name, email, date, message, raw = record.split("\x1f")
        entries: list[str] = []
        files: set[str] = set()
        for line in raw.splitlines():
            if line.startswith(":"):
                fields, path = line[1:].split("\t", 1)
                words = fields.split()
                entries.append(f"{words[1]} {words[3]}\t{path}")
                files.add(path)
        found.append(
            Change(sha, subject, (name, email, date), message.strip(), entries, files)
        )
    return found


def _row_barriers(
    root: Path, point: str, plans: list[list[OrderedRow]], cause_plans: set[str]
) -> set[str]:
    from plan_order import Branch, changed_cause, read_history
    from plan_order_full import row_first_change
    from test_boundaries import first_test_commit

    paths = {
        name for rows in plans for path, _, _, files in rows for name in (path, *files)
    } | cause_plans
    if not paths:
        return set()
    branch = Branch(root, point, read_history(root, point, paths))
    barriers = {
        c.sha
        for c in branch.commits
        if any(
            changed_cause(c.files[plan]) is not None
            for plan in c.files.keys() & cause_plans
        )
    }
    for rows in plans:
        tests = {
            (path, node): first_test_commit(branch, path, name, node)
            for path, name, node, _ in rows
        }
        barriers.update(branch.commits[i].sha for i in tests.values() if i is not None)
        for path, _, _, files in rows:
            if (index := row_first_change(branch, path, files, tests)) is not None:
                barriers.add(branch.commits[index].sha)
    return barriers


def _rules(root: Path, point: str, changes: list[Change]) -> Rules:
    from plan_order_full import _full_judged
    from plans import is_plan_capture, is_plan_path, plan_files, plan_folders
    from project_files import keeping

    with keeping("listings"):
        folders = plan_folders(root)
        plans = {path.relative_to(root).as_posix() for path in plan_files(root)}
        touched = {path for change in changes for path in change.files}
        judged = _full_judged(root, plans | touched)
    rows = [rows for group in (judged.fixes, judged.pins) for rows, _ in group.values()]
    cause_plans = {p for p, (rows, bad) in judged.fixes.items() if bad or not rows}
    return Rules(
        lambda name: is_plan_path(Path(name)) or is_plan_capture(name, folders),
        _row_barriers(root, point, rows, cause_plans),
    )


def _join(changes: list[Change], limit: int, rules: Rules) -> list[Group]:
    from update_pr import RECORD_SUBJECT, generated
    from update_runner import UPDATE_SUBJECT

    groups: list[Group] = []
    for index, change in enumerate(changes):
        plans = sum(rules.plan(name) for name in change.files)
        plan_only = 0 < plans == len(change.files)
        update = (
            generated(change.subject, change.files)
            or change.subject.startswith(UPDATE_SUBJECT)
            or change.subject == RECORD_SUBJECT
        )
        alone = change.sha in rules.barriers or 0 < plans < len(change.files) or update
        if (
            groups
            and len(groups) + len(changes) - index > limit
            and not alone
            and not groups[-1].alone
            and groups[-1].plan_only == plan_only
        ):
            groups[-1].changes.append(change)
        else:
            groups.append(Group([change], plan_only, alone))
    return groups


def _build(root: Path, point: str, groups: list[Group]) -> str:
    parent = point
    with tempfile.TemporaryDirectory() as folder:
        env = {**os.environ, "GIT_INDEX_FILE": str(Path(folder) / "index")}
        _git(root, "read-tree", point, env=env)
        for group in groups:
            entries = [entry for change in group.changes for entry in change.entries]
            subprocess.run(
                ["git", "update-index", "--index-info"],
                cwd=root,
                input="".join(entry + "\n" for entry in entries),
                text=True,
                check=True,
                env=env,
            )
            tree = _git(root, "write-tree", env=env).strip()
            name, email, date = group.changes[0].author
            parent = _git(
                root,
                "commit-tree",
                tree,
                "-p",
                parent,
                "-m",
                "\n\n".join(change.message for change in group.changes),
                env={
                    **env,
                    "GIT_AUTHOR_NAME": name,
                    "GIT_AUTHOR_EMAIL": email,
                    "GIT_AUTHOR_DATE": date,
                },
            ).strip()
    return parent


def _broken(root: Path, point: str) -> dict[int, str]:
    """The history rules of the full check that fail now, by their place in the list."""
    import change_size

    failed = {}
    for index, rule in enumerate(change_size._history(root, point)):
        try:
            rule()
        except ValueError as error:
            failed[index] = str(error)
    return failed


def _history_state(root: Path, point: str) -> tuple[set[str], set[Replay]]:
    from plan_order_full import full_order_problem
    from project_files import keeping
    from regression_red import regression_candidates

    with keeping("references"):
        problems = set(_broken(root, point).values())
        if os.environ.get("HARD_ENG_PUSH_REF"):
            with suppress(ValueError):
                full_order_problem(root, point)
        candidates = regression_candidates(root, point)
    trees = {
        sha: _git(root, "rev-parse", f"{sha}^{{tree}}", f"{sha}^^{{tree}}")
        for sha in {candidate.fix_sha for candidate in candidates}
    }
    return problems, {
        (c.path, c.leaf, c.node, c.files, trees[c.fix_sha]) for c in candidates
    }


def fold_command(root: Path, words: list[str]) -> int:
    from argparse import ArgumentParser

    parser = ArgumentParser(
        prog="hard-eng.py fold",
        description="Join the branch's commits under the commit limit; the tree and the history checks stay the same.",
    )
    parser.add_argument("--base", help="Base ref; defaults to the branch point")
    parser.add_argument("--max", type=int, help="Most commits to keep; defaults to 79")
    args = parser.parse_args(words)
    return fold(root, args.base, args.max)


def fold(root: Path, base: str | None, limit: int | None) -> int:
    """Join the branch's commits over its merge base with `base` until at most `limit` remain; 1, with the branch unmoved, when the join rule cannot reach it."""
    from change_size import WARN_PR_COMMITS
    from plans import default_branch_point

    limit = WARN_PR_COMMITS - 1 if limit is None else limit
    if (base := base or default_branch_point(root)) is None:
        raise ValueError("fold found no base branch; name one with --base.")
    try:
        branch = _git(root, "symbolic-ref", "-q", "HEAD").strip()
    except subprocess.CalledProcessError as error:
        raise ValueError(
            "fold needs a checked-out branch, not a detached HEAD."
        ) from error
    point = _git(root, "merge-base", base, "HEAD").strip()
    old = _git(root, "rev-parse", "HEAD").strip()
    changes = _changes(root, point)
    if len(changes) <= limit:
        print(f"Hard Eng: the branch has {len(changes)} commits; nothing to fold.")
        return 0
    groups = _join(changes, limit, _rules(root, point, changes))
    if len(groups) > limit:
        print(
            f"Hard Eng: fold can bring the {len(changes)} commits only to {len(groups)}, "
            f"more than --max {limit}: plan order, regression and pin rows, or update subjects "
            "keep the remaining commits apart. Move the oldest finished commits to a "
            "PR of their own. The branch did not move."
        )
        return 1
    before, replay_before = _history_state(root, point)
    new = _build(root, point, groups)
    if _git(root, "rev-parse", f"{new}^{{tree}}") != _git(
        root, "rev-parse", f"{old}^{{tree}}"
    ):
        raise ValueError(
            f"fold built a different tree from {old}; the branch did not move."
        )
    _git(
        root,
        "update-ref",
        "-m",
        f"fold: {len(changes)} commits into {len(groups)}",
        branch,
        new,
        old,
    )
    try:
        after, replay_after = _history_state(root, point)
        if broken := sorted(after - before):
            raise ValueError("fold added a history problem: " + "; ".join(broken))
        if replay_before != replay_after:
            raise ValueError("fold changed a Regression replay tree")
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        _git(
            root,
            "update-ref",
            "-m",
            "fold: undone, history verification failed",
            branch,
            old,
            new,
        )
        raise ValueError(f"{error}. The branch is back at {old}.") from error
    print(
        f"Hard Eng: folded {len(changes)} commits into {len(groups)}; the tree is the same. "
        f"Old head {old}, new head {new}. Push with `--force-with-lease`."
    )
    return 0
