"""What `ship cleanup` removes beside the task worktree: each removed worktree's local stack, merged worktrees that no session uses, old backend image tags of this project that nothing uses, and old browser copies."""

from __future__ import annotations

import re
import subprocess
import sys
import time
from collections.abc import Callable
from pathlib import Path
from typing import NamedTuple

from tidy_guards import ITEM_ERRORS, RESCUE, rescue_stamp
from worktree_merged import (
    LongLived,
    PullMerged,
    Ran,
    Runner,
    Scratch,
    log_work,
    long_lived,
    merged_by,
    unfinished,
)

NAME_FILE = ".local-stack/name"
NAME_SHAPE = re.compile(r"ls(?:[0-9a-f]{8}|-[1-9][0-9]*-[1-9][0-9]*)")
FOLDER_LABELS = {
    "com.supabase.cli.project": "com.supabase.cli.workdir",
    "com.docker.compose.project": "com.docker.compose.project.working_dir",
}
STACK_STATE = frozenset(
    {
        "!! .local-stack/",
        "!! .local-stack.appwrite.json",
        "!! supabase/.branches/",
        "!! supabase/.temp/",
    }
)
IDLE_SECONDS = 24 * 3600
TIMEOUT = 120
DIFF_MARK = re.compile(r"(?m)^[+ -]")
SUPABASE_LIMIT = "Supabase images: not checked, because no command lists the images that a Supabase CLI version uses"


class Action(NamedTuple):
    what: str
    commands: list[list[str]]
    recheck: Callable[[], str] | None = None


class Plan(NamedTuple):
    actions: list[Action]
    kept: list[str]


def run_command(command: list[str], cwd: Path) -> Ran:
    try:
        done = subprocess.run(
            command,
            cwd=cwd,
            capture_output=True,
            text=True,
            timeout=TIMEOUT,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        return Ran(127, str(error))
    return Ran(done.returncode, done.stdout if done.returncode == 0 else done.stderr)


def _name(worktree: Path) -> str | None:
    try:
        return (worktree / NAME_FILE).read_text().strip()
    except OSError:
        return None


def stack_commands(worktree: Path, others: list[Path], run: Runner) -> list[list[str]]:
    """The commands that remove the worktree's own stack, found by exact label; a ValueError names why the worktree must stay."""
    from local_stack_layout import SCRIPT

    name = _name(worktree)
    if name is None or not (worktree / SCRIPT).is_file():
        return []
    if not NAME_SHAPE.fullmatch(name):
        raise ValueError(
            f"its stack name `{name[:40]}` is not one the start script makes"
        )
    if any(_name(other) == name for other in others):
        raise ValueError(f"another checkout uses the stack name `{name}`")
    found: dict[str, list[str]] = {"container": [], "volume": [], "network": []}
    home = worktree.resolve()
    for label, folder_label in FOLDER_LABELS.items():
        listed = _docker(
            run,
            worktree,
            "ps",
            "-a",
            "--filter",
            f"label={label}={name}",
            "--format",
            f'{{{{.ID}}}}\t{{{{.Label "{folder_label}"}}}}',
        )
        for line in listed.splitlines():
            ident, _, folder = line.partition("\t")
            if folder and not Path(folder).resolve().is_relative_to(home):
                raise ValueError(f"its stack `{name}` runs from {folder}")
            found["container"].append(ident)
        for kind in ("volume", "network"):
            found[kind] += _docker(
                run, worktree, kind, "ls", "-q", "--filter", f"label={label}={name}"
            ).split()
    removal = {
        "container": ["docker", "rm", "-f", "-v"],
        "volume": ["docker", "volume", "rm"],
        "network": ["docker", "network", "rm"],
    }
    return [
        [*removal[kind], *dict.fromkeys(items)]
        for kind, items in found.items()
        if items
    ]


def _docker(run: Runner, cwd: Path, *args: str) -> str:
    done = run(["docker", *args], cwd)
    if done.code:
        raise ValueError(
            f"Docker did not answer `docker {args[0]}` ({done.out.strip()[:120]}); start Docker and run cleanup again"
        )
    return done.out


def stop_stack(
    worktree: Path, coordinator: Path, run: Runner | None = None
) -> set[str]:
    """Stop and remove the task worktree's own local stack before its worktree goes; any doubt keeps the worktree. Returns the images its compose files pin."""
    from ship_actions import worktrees

    run = run or run_command
    others = [
        Path(record["worktree"])
        for record in worktrees(coordinator)
        if Path(record["worktree"]).resolve() != worktree.resolve()
    ]
    try:
        commands = stack_commands(worktree, others, run)
    except ValueError as error:
        raise ValueError(f"Cleanup keeps {worktree}: {error}") from error
    for command in commands:
        done = run(command, worktree)
        if done.code:
            raise ValueError(
                f"Cleanup keeps {worktree}: `{' '.join(command[:3])}` failed: {done.out.strip()[:200]}"
            )
    if commands:
        print(f"Removed the local stack `{_name(worktree)}` of {worktree}", flush=True)
    return pins(worktree)


def busy_folders(run: Runner) -> list[Path] | None:
    """The working folder or open file of each running process this user can see, or None when `lsof` gives no answer."""
    done = run(["lsof", "-n", "-P", "-w", "-F", "n"], Path.cwd())
    folders = [Path(line[1:]) for line in done.out.splitlines() if line[:2] == "n/"]
    return folders or None


def _recent(worktree: Path, git_dir: Path, now: float) -> bool:
    marks = [
        git_dir / "index",
        git_dir / "logs/HEAD",
        *(worktree / ".hard-eng/sessions").glob("*.json"),
    ]
    return any(
        mark.is_file() and now - mark.stat().st_mtime < IDLE_SECONDS for mark in marks
    )


class Judge(NamedTuple):
    root: Path
    longs: LongLived
    busy: list[Path]
    run: Runner
    now: float
    scratch: Scratch
    pull_merged: PullMerged | None


def _keep_reason(record: dict[str, str], judge: Judge) -> str:
    from checkout_work import checkout_work, kept_groups, submodule_work

    path = Path(record["worktree"])
    branch = record.get("branch", "").removeprefix("refs/heads/")
    run, root = judge.run, judge.root
    git_dir = Path(run(["git", "rev-parse", "--absolute-git-dir"], path).out.strip())
    head = run(["git", "rev-parse", "HEAD"], path).out.strip()

    def when(failed: bool, why: str) -> str:
        return why if failed else ""

    def pending() -> str:
        name = unfinished(git_dir)
        return when(
            bool(name), f"a rebase, merge, pick or bisect is not finished ({name})"
        )

    def work() -> str:
        found = checkout_work(path)
        return when(
            bool(found),
            "it holds uncommitted or ignored work: "
            + ", ".join(kept_groups(found)[:5]),
        )

    checks: list[Callable[[], str]] = [
        lambda: when(
            "locked" in record or "prunable" in record, "it is locked or gone"
        ),
        lambda: when(
            branch in judge.longs.names, f"it is on the long-lived branch {branch}"
        ),
        pending,
        lambda: when(not _merged(judge, head, branch), "its branch is not merged"),
        lambda: when(
            any(folder.is_relative_to(path.resolve()) for folder in judge.busy),
            "a running process works in it",
        ),
        lambda: when(
            (git_dir / "index.lock").exists() or _recent(path, git_dir, judge.now),
            "a session used it in the last 24 hours",
        ),
        work,
        lambda: when(bool(submodule_work(path)), "a submodule holds work"),
        lambda: when(
            bool(log_work(root, git_dir, judge.longs, run, judge.scratch)),
            "its HEAD log names commits that no branch holds",
        ),
    ]
    return next((why for check in checks if (why := check())), "")


def _merged(judge: Judge, head: str, branch: str) -> bool:
    if merged_by(judge.root, judge.longs, head, judge.run, judge.scratch):
        return True
    return judge.pull_merged is not None and judge.pull_merged(head, branch or None)


def removal_command(path: Path, run: Runner = run_command) -> list[str]:
    """Git refuses to remove a worktree that holds submodules; the plan forces only that case, after it has found no work in them."""
    git_dir = Path(run(["git", "rev-parse", "--absolute-git-dir"], path).out.strip())
    force = ["--force"] * _holds_submodules(path, git_dir, run)
    return ["git", "worktree", "remove", *force, str(path)]


def _fresh(path: Path, run: Runner) -> Callable[[], str]:
    """The last read before the removal: a worktree whose commit moved, or that holds work now, stays."""
    from checkout_work import checkout_work, kept_groups, submodule_work

    head = run(["git", "rev-parse", "HEAD"], path).out.strip()

    def check() -> str:
        git_dir = Path(
            run(["git", "rev-parse", "--absolute-git-dir"], path).out.strip()
        )
        if run(["git", "rev-parse", "HEAD"], path).out.strip() != head:
            return "its commit moved after the plan"
        if (git_dir / "index.lock").exists():
            return "a Git command runs in it"
        if found := checkout_work(path):
            return "it holds uncommitted or ignored work: " + ", ".join(
                kept_groups(found)[:5]
            )
        return "a submodule holds work" if submodule_work(path) else ""

    return check


def _holds_submodules(path: Path, git_dir: Path, run: Runner) -> bool:
    if (git_dir / "modules").is_dir():
        return True
    listed = run(["git", "ls-files", "--stage", "-z"], path).out.split("\0")
    return any(
        (path / entry.split("\t", 1)[1] / ".git").exists()
        for entry in listed
        if entry.startswith("160000 ")
    )


def plan_tidy(
    coordinator: Path,
    base: str,
    run: Runner = run_command,
    now: float | None = None,
    used: frozenset[str] = frozenset(),
    pull_merged: PullMerged | None = None,
    images: bool = True,
) -> Plan:
    """Read-only: which merged worktrees and old backend images go, and what stays with its reason; `used` holds the images the removed task worktree pinned, `pull_merged` tells whether the forge merged a pull request with that head, and the sweep that runs with no ship step plans no images."""
    from ship_actions import worktrees

    records = worktrees(coordinator)
    main = Path(records[0]["worktree"])
    here = Path.cwd().resolve()
    others = records[1:]
    actions: list[Action] = []
    kept: list[str] = []
    stays = [Path(record["worktree"]) for record in records]
    pinned = set(used)
    busy = busy_folders(run) if others else []
    plain = not others or run(
        ["git", "config", "--get", "extensions.refstorage"], coordinator
    ).out.strip() in {"", "files"}
    scratch = Scratch(coordinator)
    moment = now or time.time()
    judge = Judge(
        coordinator,
        long_lived(coordinator, base, run),
        busy or [],
        run,
        moment,
        scratch,
        pull_merged,
    )
    for record in others:
        path = Path(record["worktree"])
        if not plain:
            kept.append(f"{path}: its reflog is not a plain file (reftable storage)")
            continue
        if busy is None:
            kept.append(f"{path}: `lsof` gave no answer, so its use is unknown")
            continue
        try:
            why = (
                "cleanup runs inside it"
                if here.is_relative_to(path.resolve())
                or path.resolve() == coordinator.resolve()
                else _keep_reason(record, judge)
            )
        except ITEM_ERRORS as error:
            why = f"it could not be checked: {error}"
        stack: list[list[str]] = []
        if not why:
            rest = [Path(other["worktree"]) for other in records if other is not record]
            try:
                stack = stack_commands(path, rest, run)
            except ValueError as error:
                why = str(error)
        if why:
            kept.append(f"{path}: {why}")
            continue
        stays.remove(path)
        pinned |= pins(path)
        head = run(["git", "rev-parse", "HEAD"], path).out.strip()
        rescue = ["git", "update-ref", f"{RESCUE}/{rescue_stamp(moment)}/{head}", head]
        actions.append(
            Action(
                f"merged worktree {path}",
                [*stack, rescue, removal_command(path, run)],
                _fresh(path, run),
            )
        )
    scratch.close()
    if not images:
        return Plan(actions, kept)
    try:
        image_actions, limits = image_plan(main, stays, pinned, base, run)
    except ValueError as error:
        image_actions: list[Action] = []
        limits = [f"images: not checked, because {error}"]
    return Plan(actions + image_actions, kept + limits)


def pins(root: Path) -> set[str]:
    """The images that the compose files of the root's start script pin."""
    found: set[str] = set()
    for compose in _compose_files(root):
        found |= _images(compose.read_text())
    return found


def _compose_files(root: Path) -> list[Path]:
    from local_stack import COMPOSE_FILE
    from local_stack_layout import SCRIPT

    script = root / SCRIPT
    text = script.read_text() if script.is_file() else ""
    return [
        root / name for name in COMPOSE_FILE.findall(text) if (root / name).is_file()
    ]


def _images(text: str) -> set[str]:
    from local_stack import IMAGE, code_lines

    return {_plain(image) for image in IMAGE.findall(code_lines(text))}


def _forms(reference: str) -> set[str]:
    """`repo:tag` and `repo@digest` of a pin, so a pin by either form matches a listed image."""
    name, _, digest = reference.partition("@")
    repository = _repository(name)
    return {
        name if name != repository else "",
        f"{repository}@{digest}" if digest else "",
    } - {""}


def _repository(name: str) -> str:
    head, _, last = name.rpartition("/")
    return f"{head}/{last.split(':')[0]}" if head else last.split(":")[0]


def image_plan(
    main: Path, roots: list[Path], used: set[str], base: str, run: Runner
) -> tuple[list[Action], list[str]]:
    """Image tags in a repository that the removed worktrees used, which this project once pinned, which no staying checkout pins and no container uses; another project's tag stays."""
    from local_stack_layout import SCRIPT

    script = (main / SCRIPT).read_text() if (main / SCRIPT).is_file() else ""
    limits = [SUPABASE_LIMIT] if "supabase" in script else []
    repositories = {_repository(ref.partition("@")[0]) for ref in used}
    if not repositories:
        return [], limits
    files = [str(path.relative_to(main)) for path in _compose_files(main)]
    if not files:
        return [], limits
    history = run(["git", "log", "-p", "--format=", base, "--", *files], main)
    if history.code:
        raise ValueError(f"`git log` of the compose files failed: {history.out[:120]}")
    once = set().union(*map(_forms, _images(DIFF_MARK.sub("", history.out))))
    staying = set().union(*(_forms(ref) for root in roots for ref in pins(root)))
    containers = set(
        map(_plain, _docker(run, main, "ps", "-a", "--format", "{{.Image}}").split())
    )
    listed = _docker(
        run,
        main,
        "image",
        "ls",
        "--digests",
        "--format",
        "{{.Repository}}\t{{.Tag}}\t{{.Digest}}\t{{.ID}}\t{{.Size}}",
    )
    actions = []
    for line in listed.splitlines():
        repository, tag, digest, ident, size = (line.split("\t") + [""] * 5)[:5]
        repository = _plain(repository)
        forms = {f"{repository}:{tag}", f"{repository}@{digest}", ident}
        if repository not in repositories or not forms & once:
            continue
        if forms & (staying | containers):
            continue
        reference = ident if tag == "<none>" else f"{repository}:{tag}"
        actions.append(
            Action(
                f"image {reference} ({size})", [["docker", "image", "rm", reference]]
            )
        )
    return actions, limits


def _plain(reference: str) -> str:
    for prefix in ("docker.io/library/", "docker.io/", "library/"):
        if reference.startswith(prefix):
            return reference[len(prefix) :]
    return reference


def apply_plan(plan: Plan, cwd: Path, run: Runner = run_command) -> list[str]:
    """Run each action's commands in order; a failed command stops that action, which is then reported as kept."""
    removed: list[str] = []
    kept = list(plan.kept)
    for action in plan.actions:
        if action.recheck is not None and (why := action.recheck()):
            kept.append(f"{action.what}: {why}")
            continue
        failed = next(
            (done for command in action.commands if (done := run(command, cwd)).code),
            None,
        )
        if failed is None:
            removed.append(action.what)
        else:
            kept.append(f"{action.what}: {failed.out.strip()[:200]}")
    return [
        *(f"Cleanup removed {what}" for what in removed),
        *(f"Cleanup kept {why}" for why in kept),
    ]


def tidy_worktrees(
    coordinator: Path, base: str, pull_merged: PullMerged | None = None
) -> int:
    """Remove the merged worktrees and print each removal and each kept item; returns how many went."""
    plan = plan_tidy(coordinator, base, pull_merged=pull_merged, images=False)
    lines = apply_plan(plan, coordinator)
    for line in lines:
        print(line, file=sys.stderr, flush=True)
    return sum(line.startswith("Cleanup removed merged worktree ") for line in lines)


def tidy(
    coordinator: Path,
    base: str,
    used: set[str] | None = None,
    run: Runner | None = None,
) -> None:
    run = run or run_command
    plan = plan_tidy(coordinator, base, run, used=frozenset(used or ()))
    for line in [*apply_plan(plan, coordinator, run), *old_browser_lines()]:
        print(line, flush=True)


def old_browser_lines() -> list[str]:
    """Remove the browser copies that the pinned shell replaced; with no list of running processes, keep them all."""
    from browser_engine import agent_browser, remove_old_browsers, running_commands
    from tool_setup import shared_tool_folder

    commands = running_commands()
    if commands is None:
        return [
            "Cleanup kept old browser copies: the running processes could not be listed"
        ]
    tool = agent_browser() or ""
    gone = remove_old_browsers(tool, shared_tool_folder(), commands)
    return [f"Cleanup removed old browser copy {path}" for path in gone]
