"""The plans that a branch took unchanged from another branch. A Stop loads this module only after a check refused the turn and no gate failed."""

import subprocess
from collections.abc import Callable
from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path
from typing import NamedTuple, NoReturn

from dependency_graph import impact_inputs
from gate_config import (
    Group,
    JsonObject,
    affected_groups,
    changed_files,
    config_groups,
    parse_config,
)
from project_files import KEPT, LEFT_OUT, git_folder, kept_text

MADE_FROM = "branch: Created from "
REFUSED_AFTER_GATES, REFUSED_BEFORE_GATES = 3, 4
SECOND_LOOKS = {REFUSED_AFTER_GATES: "passed", REFUSED_BEFORE_GATES: "owed"}
NO_POLICY = ("origin/main", "main", "origin/HEAD", "master")


def moves(log: Path) -> list[tuple[str, int, str]]:
    """The commit, the time and the reason of each move that a reference log holds, the oldest first."""
    if not log.is_file():
        return []
    rows = [line.partition("\t") for line in log.read_text().splitlines()]
    return [
        (row.split()[1], int(row.split()[-2]), reason) for row, _, reason in rows if row
    ]


def branch_start(root: Path) -> tuple[str, str] | None:
    """The branch and the commit that it was made from; None when the logs do not tell it, and for a branch that was made again from its own pushed copy. It starts no process."""
    own = git_folder(root)
    shared = own / "commondir"
    logs = (own / shared.read_text().strip() if shared.is_file() else own) / "logs/refs"
    kind, _, branch = (own / "HEAD").read_text().strip().partition("ref: refs/heads/")
    made = [
        move for move in moves(logs / "heads" / branch) if move[2].startswith(MADE_FROM)
    ]
    if kind or not branch or not made:
        return None
    start, created, reason = made[-1]
    source = reason.removeprefix(MADE_FROM).partition("~")[0].partition("^")[0]
    source = source.partition("@{")[0]
    for prefix in ("refs/heads/", "refs/remotes/", "remotes/"):
        source = source.removeprefix(prefix)
    remotes = logs / "remotes"
    names = [each.name for each in remotes.iterdir()] if remotes.is_dir() else []
    pushed = [moves(remotes / name / branch)[:1] for name in names]
    again = any(first and first[0][1] <= created for first in pushed)
    if again or source in {branch, *(f"{name}/{branch}" for name in names)}:
        return None
    return branch, start


def held_texts(
    root: Path, commits: list[str], names: list[str]
) -> list[list[str | None] | None]:
    """For each commit the text of each named file, or None for a commit that does not exist; one Git process reads them all."""
    asked = [
        each
        for commit in commits
        for each in (f"{commit}^{{commit}}", *(f"{commit}:{name}" for name in names))
    ]
    shown = subprocess.run(
        ["git", "cat-file", "--batch"],
        cwd=root,
        input="\n".join([*asked, ""]).encode(),
        capture_output=True,
        check=True,
    ).stdout
    found: list[str | None] = []
    at = 0
    for _ in asked:
        end = shown.index(b"\n", at)
        size = shown[at:end].rpartition(b" ")[2]
        at = end + 1
        if not size.isdigit():
            found.append(None)
            continue
        text = shown[at : at + int(size)].decode(errors="replace")
        found.append(text.replace("\r\n", "\n").replace("\r", "\n"))
        at += int(size) + 1
    step = len(names) + 1
    held = [found[row : row + step] for row in range(0, len(found), step)]
    return [None if commit is None else texts for commit, *texts in held]


def base_names(root: Path) -> tuple[str, ...]:
    from shipping import load_policy

    policy = load_policy(root, required=False, nightly=False)
    return (f"origin/{policy['base']}", policy["base"]) if policy else NO_POLICY


def holders(
    root: Path, start: str, branch: str, bases: tuple[str, ...]
) -> tuple[bool, bool]:
    """Whether a branch other than this one and its own copies holds the start commit, and whether the base branch holds it."""
    listing = ["git", "for-each-ref", "--format=%(refname)", "--contains", start]
    listed = subprocess.run(
        [*listing, "refs/heads", "refs/remotes"],
        cwd=root,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.splitlines()
    heads = {name for name in listed if name.startswith("refs/heads/")}
    copies = {name for name in listed if name not in heads}
    others = heads - {f"refs/heads/{branch}"}
    others |= {name for name in copies if name.split("/", 3)[3] != branch}
    known = {f"refs/{kind}/{base}" for kind in ("heads", "remotes") for base in bases}
    return bool(others), bool(known.intersection(listed))


class Unchanged(NamedTuple):
    taken: set[str]
    """The Ready plans that this branch took, and the Complete ones that the tip of the base branch does not hold in the same words."""
    same: set[str]
    """Every Ready or Complete plan with the words of the commit where this branch started."""


def unchanged_plans(root: Path, texts: dict[str, str]) -> Unchanged:
    from plans import plan_status

    status = {name: plan_status(text) for name, text in texts.items()}
    names = [name for name in texts if status[name] in ("Ready", "Complete")]
    names = [name for name in names if "\n" not in name]
    nothing = Unchanged(set(), set())
    if not names or (made := branch_start(root)) is None:
        return nothing
    branch, start = made
    bases = base_names(root)
    then, *found = held_texts(root, [start, *bases], names)
    tips = [tip for tip in found if tip is not None]
    if then is None or not tips:
        return nothing
    same = {name for name, text in zip(names, then, strict=True) if text == texts[name]}
    at_tip = {
        name
        for tip in tips
        for name, text in zip(names, tip, strict=True)
        if text == texts[name]
    }
    ready = {name for name in same if status[name] == "Ready"}
    done = same - ready - at_tip
    if not ready | done:
        return nothing
    others, from_base = holders(root, start, branch, bases)
    if not others:
        return nothing
    return Unchanged(ready if from_base else ready | done, same)


def taken_plans(root: Path) -> set[str]:
    """The names of the plans that this branch took unchanged from another branch, without each one that an own step or a Draft step names as its parent; none when Git, a log or a plan cannot be read."""
    from plan_parent import parent_name
    from plans import plan_files

    try:
        texts = {
            path.relative_to(root).as_posix(): path.read_text()
            for path in plan_files(root)
        }
        taken, same = unchanged_plans(root, texts)
        own = [
            parent_name(root / name, text)
            for name, text in texts.items()
            if taken and name not in same
        ]
    except (OSError, ValueError, subprocess.SubprocessError):
        return set()
    parents = {Path(name).as_posix().lower() for name in own if name}
    return {name for name in taken if name.lower() not in parents}


def hide(root: Path) -> bool:
    """Hide the taken plans from each later listing of this process; whether there is one."""
    LEFT_OUT.update(taken_plans(root))
    return bool(LEFT_OUT)


class Again(NamedTuple):
    """The second look of a Stop, with the taken plans hidden: the word for its check, and what the first look saw."""

    word: str
    verified: JsonObject
    files: dict[str, str]

    def require_same(self, files: dict[str, str]) -> None:
        shown = {name: self.files[name] for name in self.files.keys() - LEFT_OUT}
        if files != shown:
            raise ValueError("a file changed after the first look")

    def stop(self) -> NoReturn:
        raise BlockingIOError("another check holds the lock of this checkout")

    def check(self, run: Callable[[str], tuple[int, str]]) -> tuple[int, str]:
        """The second check. After `passed` the first look ran the gates, so the closing words of the plan stage are true for the turn; the check itself cannot print them, and it names the stage."""
        from plans import PLANNING_PASS, QUICK_PASS

        returncode, output = run(self.word)
        if returncode == 0 and self.word == "passed":
            for stage, words in ("Ready", PLANNING_PASS), ("Complete", QUICK_PASS):
                if f"; plan stage: {stage}." in output:
                    return returncode, f"{output}\n{words}"
        return returncode, output


def unread_pictures(root: Path, base: str, groups: list[Group]) -> set[str]:
    """The changed pictures beside a hidden plan that no package reads: the first check left them out as part of a plan."""
    from plans import is_plan_capture

    folders = {Path(name).parent for name in LEFT_OUT} - {Path(".")}
    inputs = [prefix for group in groups for prefix in impact_inputs(group)]
    return {
        name
        for name in changed_files(root, base) or ()
        if is_plan_capture(name, folders)
        and not any(Path(name).is_relative_to(prefix) for prefix in inputs)
    }


def owed_gates(root: Path, base: str | None, groups: list[Group]) -> list[Group]:
    """The gates of `groups` that the first check of this Stop did not select. Only a picture beside a hidden plan selects more than it did, so one more selection without such pictures gives the gates that ran."""
    if base is None:
        return []
    every = config_groups(parse_config(kept_text(root / "hard-eng.gates.json")))
    pictures = unread_pictures(root, base, every)
    if not pictures:
        return []
    names = (changed_files(root, base) or set()) - pictures
    with redirect_stdout(StringIO()):
        first = affected_groups(root, every, base, prove_update=True, names=names)
    ran = {(group["path"], gate["name"]) for group in first for gate in group["checks"]}
    return [
        {
            **group,
            "checks": [
                gate
                for gate in group["checks"]
                if (group["path"], gate["name"]) not in ran
            ],
        }
        for group in groups
    ]


def second_look(
    root: Path,
    found: tuple[int, JsonObject, dict[str, str]],
    seen: list[tuple[str, list[str], str]],
    look: Callable[[Again], JsonObject],
) -> JsonObject | None:
    """The answer of the same Stop with the taken plans hidden. None, so that the first answer stays, when no plan is taken, and when the second look meets a changed file, an error of Git or a time limit."""
    returncode, verified, files = found
    if returncode not in SECOND_LOOKS or not hide(root):
        return None
    kept = KEPT.get("listings", {})
    kept.clear()
    try:
        return look(Again(SECOND_LOOKS[returncode], verified, files))
    except (OSError, ValueError, TypeError, subprocess.SubprocessError):
        del seen[1:]
        kept.clear()
        LEFT_OUT.clear()
        return None
