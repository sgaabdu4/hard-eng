"""HE-TEST-SETUP-ONCE: the pytest tests gate keeps its temporary folders in one folder it owns and measures it once, and task cleanup removes old test folders that no run holds."""

import getpass
import os
import shutil
import stat
import tempfile
from collections.abc import Callable
from contextlib import suppress
from functools import partial
from pathlib import Path
from typing import IO, TYPE_CHECKING

if TYPE_CHECKING:
    from gate_config import Gate

MIB = 1024**2
BUDGET_MB = 2048
FOLDER = "pytest-temp"
SHOWN = 5
CAP_ROLES = frozenset({"tests", "tests-behind-utc"})
AUTOMATIC = ("auto", "logical")
OWN_LAUNCHERS = (
    ("uv", "run", "--no-sync"),
    ("poetry", "run", "uv", "run", "--active", "--no-sync"),
)
OWN_PACKAGES = frozenset({"pytest", "pytest-cov", "pytest-xdist"})


def budget_bytes(gate: "Gate") -> int:
    return gate.get("temp_budget_mb", BUDGET_MB) * MIB


def validate_budget(gate: "Gate") -> None:
    value = gate.get("temp_budget_mb", BUDGET_MB)
    if "temp_budget_mb" in gate and not (
        gate.get("role") == "tests" and type(value) is int and 1 <= value <= BUDGET_MB
    ):
        raise ValueError(
            f"{gate['name']}: temp_budget_mb must be 1 to {BUDGET_MB} on a tests gate"
        )


def owned_command(command: list[str], temporary: Path) -> tuple[list[str], Path | None]:
    """A pytest command gets the gate's folder as its base; a command that names its own base keeps it, unmeasured."""
    if "pytest" not in command or any(
        word == "--basetemp" or word.startswith("--basetemp=") for word in command
    ):
        return command, None
    folder = temporary / FOLDER
    return [*command, f"--basetemp={folder}"], folder


def automatic_count(arguments: list[str]) -> bool:
    """The last pytest-xdist count of `arguments`, in each spelling that pytest takes, is `auto` or `logical`."""
    count = None
    for index, word in enumerate(arguments):
        if word in ("-n", "--numprocesses"):
            count = "".join(arguments[index + 1 : index + 2])
        elif word.startswith(("-n", "--numprocesses=")):
            count = word.removeprefix("--numprocesses=").removeprefix("-n")
            count = count.removeprefix("=")
    return count in AUTOMATIC


def own_launcher(words: list[str]) -> bool:
    """The words before `pytest` are none, or a launcher that Hard Eng's setup writes with only its own pytest packages added."""
    if not words:
        return True
    for launcher in OWN_LAUNCHERS:
        if tuple(words[: len(launcher)]) == launcher:
            added = words[len(launcher) :]
            pairs = list(zip(added[::2], added[1::2], strict=False))
            return len(added) == 2 * len(pairs) and all(
                flag in ("--with", "--upgrade-package") and package in OWN_PACKAGES
                for flag, package in pairs
            )
    return False


def read_in_full(
    launcher: list[str],
    arguments: list[str],
    environment: dict[str, str],
    directory: Path,
) -> bool:
    """Hard Eng reads every place where this pytest run can take a worker limit: its own launcher, no settings move or override, and no limit in its words, its environment or its settings file."""
    if not own_launcher(launcher) or not automatic_count(arguments):
        return False
    if (
        environment.get("PYTEST_ADDOPTS")
        or "PYTEST_XDIST_AUTO_NUM_WORKERS" in environment
    ):
        return False
    from shard_discovery import (
        _addopts_from_table,
        override_given,
        pytest_config_for_paths,
    )
    from zone_rerun import _moves_pytest_config, pytest_word_indexes

    found, rejected = pytest_word_indexes(arguments, directory)
    if (
        rejected
        or _moves_pytest_config(arguments)
        or any(word.startswith("--maxprocesses") for word in arguments)
        or any(override_given(arguments, index) for index in range(len(arguments)))
    ):
        return False
    paths = [directory / arguments[index].split("::")[0] for index in sorted(found)]
    _, name, table = pytest_config_for_paths(directory, paths)
    if not name and len(paths) > 1:
        # pytest then takes the first settings file that each named path finds.
        return False
    try:
        settings = _addopts_from_table(table)
    except ValueError:
        return False
    return not any(word.startswith("--maxprocesses") for word in settings)


def capped_command(
    role: object, command: list[str], environment: dict[str, str], directory: Path
) -> list[str]:
    """A tests gate's pytest run with an automatic worker count, on a machine whose memory books fewer workers than its CPUs, gets that cap when Hard Eng reads the run in full; the cap waits on `process_group.TRACKING` for the signal note."""
    import process_group

    process_group.TRACKING.cap = None
    if role not in CAP_ROLES or "pytest" not in command or not automatic_count(command):
        return command
    from gate_memory import worker_cap
    from gate_schedule import available_memory_bytes

    memory = available_memory_bytes()
    cpus = os.cpu_count()
    if memory is None or cpus is None:
        return command
    cap = worker_cap(memory)
    if cap >= cpus:
        return command
    from shard_discovery import runner_arguments

    arguments = runner_arguments(command)
    start = len(command) - len(arguments)
    if not read_in_full(command[: start - 1], arguments, environment, directory):
        return command
    process_group.TRACKING.cap = cap
    return [*command[:start], f"--maxprocesses={cap}", *arguments]


def run_measured(
    command: list[str],
    temporary: Path,
    space: int | None,
    run: Callable[[list[str]], int],
    stderr: IO[str],
) -> int:
    """Run the gate; a tests gate with a `space` budget runs pytest in a folder below `temporary` and fails when the passed tests left more than the budget there."""
    folder = None
    if space is not None:
        command, folder = owned_command(command, temporary)
    code = run(command)
    problem = None
    if code == 0 and folder is not None and space is not None:
        problem = space_problem(folder, space)
    if problem is None:
        return code
    stderr.write(problem + "\n")
    return 1


def folder_sizes(top: Path) -> tuple[dict[Path, int], dict[Path, int]]:
    """Each folder's total size and the size of its largest child folder, from one walk that follows no link."""
    sizes: dict[Path, int] = {}
    biggest: dict[Path, int] = {}
    for folder, children, files in os.walk(top, topdown=False):
        here = Path(folder)
        total = 0
        for name in files:
            try:
                total += (here / name).lstat().st_size
            except OSError:
                continue
        inner = [sizes.get(here / name, 0) for name in children]
        sizes[here] = total + sum(inner)
        biggest[here] = max(inner, default=0)
    return sizes, biggest


def largest(sizes: dict[Path, int], biggest: dict[Path, int], top: Path) -> list[Path]:
    """The biggest folders, each named where its size still sits, so a copied install is named and not only its parents."""
    held = [
        folder
        for folder, size in sizes.items()
        if folder != top and biggest[folder] * 10 < size * 9
    ]
    return sorted(held, key=lambda folder: -sizes[folder])[:SHOWN]


def space_problem(folder: Path, budget: int) -> str | None:
    sizes, biggest = folder_sizes(folder)
    total = sizes.get(folder, 0)
    if total <= budget:
        return None
    shown = ", ".join(
        f"{path.relative_to(folder)} ({sizes[path] / MIB:.1f} MB)"
        for path in largest(sizes, biggest, folder)
    )
    return (
        f"HE-TEST-SETUP-ONCE: the tests left {total / MIB:.1f} MB in their temporary "
        f"folders, over the {budget // MIB} MB budget. Largest: {shown}. Set up a "
        "tool install, browser download, build, container or seeded database once "
        "for the session (a session-scoped fixture) and share it."
    )


def live(lock: Path) -> bool:
    try:
        pid = int(lock.read_text().strip())
        os.kill(pid, 0)
    except FileNotFoundError:
        return False
    except ProcessLookupError:
        return False
    except (OSError, ValueError):
        return True
    return True


def pytest_account() -> str:
    """The account name pytest puts in its folder name: getpass.getuser(), or `unknown` when that fails."""
    try:
        return getpass.getuser() or "unknown"
    except (OSError, KeyError):
        return "unknown"


def old_test_folders(temporary: Path | None = None) -> list[Path]:
    """pytest's numbered run folders whose lock is gone or names a finished process; a folder with a live run stays. pytest falls back to `pytest-of-unknown` when it cannot make its own folder, so that folder is read too."""
    top = temporary or Path(tempfile.gettempdir())
    return sorted(
        run
        for account in {pytest_account(), "unknown"}
        for run in (top / f"pytest-of-{account}").glob("pytest-*")
        if not run.is_symlink() and run.is_dir() and not live(run / ".lock")
    )


def _allow_removal(
    run: Path, function: Callable[[str], object], path: str, _error: BaseException
) -> None:
    """Give the owner the rights to remove a read-only part of the run folder, as pytest's own cleanup does, and try again; nothing outside the run folder changes."""
    target = Path(path)
    for part in (target.parent, target):
        if run in (part, *part.parents) and not part.is_symlink():
            mode = part.lstat().st_mode
            wanted = stat.S_IRWXU if stat.S_ISDIR(mode) else stat.S_IRUSR | stat.S_IWUSR
            part.chmod(stat.S_IMODE(mode) | wanted)
    if function in (os.open, os.scandir):
        shutil.rmtree(target, onexc=partial(_allow_removal, run))
    else:
        function(path)


def remove_old_test_folders(temporary: Path | None = None) -> str | None:
    removed, freed = 0, 0
    for run in old_test_folders(temporary):
        size = folder_sizes(run)[0].get(run, 0)
        with suppress(OSError):
            shutil.rmtree(run, onexc=partial(_allow_removal, run))
        if not run.exists():
            removed, freed = removed + 1, freed + size
    if not removed:
        return None
    return f"Removed {removed} old test folders ({freed / MIB:.1f} MB)."
