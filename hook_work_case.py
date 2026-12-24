"""The case that a `hook-work` run measures: the standard case it builds when none is named, and each clone of a case with the hooks under test installed."""

import argparse
import compileall
import contextlib
import hashlib
import json
import os
import platform
import re
import shutil
import signal
import stat
import subprocess
import sys
import tarfile
import tempfile
import time
from collections import Counter
from collections.abc import Callable, Generator
from pathlib import Path, PurePosixPath
from typing import NamedTuple

SOURCE = Path(__file__).resolve().parent
sys.path[:0] = [str(SOURCE / ".hooks")]
OWNED = (".hooks", ".agents")
SKILLS = ".agents/skills"
GITLINK = "160000"
SOURCE_MARKER = ".hooks/hard-eng-source.json"
PROXIES = (
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "ALL_PROXY",
    "https_proxy",
    "http_proxy",
    "all_proxy",
)
DEAD_PORT = "http://127.0.0.1:9"
FIXED_REVISION = "0" * 40
IDENTITY = ("-c", "user.name=hook-work", "-c", "user.email=hook-work@example.invalid")
CASE_BASE = "develop"
SHIPPING: dict[str, object] = {
    "base": CASE_BASE,
    "checks": ["hard-eng"],
    "ui_paths": [],
    "ui_library": [],
    "pre_push_mutation_seconds": 120.0,
    "pre_push_checks": "local",
    "delivery": [],
}
DOCS = {
    "README.md": "# Hook work case\n\nA small project that a real Stop and pre-push accept.\n",
    "PRODUCT.md": "# Product\n\n## Users\n\nDevelopers who measure hook work.\n\n## Problem\n\nA hook change needs a case that a real hook accepts.\n\n## Product Purpose\n\nA small project for hook work runs.\n\n## Boundaries\n\nNo app code and no outside service.\n",
    "DESIGN.md": "# Design\n\n## Overview\n\nNo screens.\n\n## Components\n\nNone.\n\n## Do's and Don'ts\n\nKeep the case small.\n",
}


OpenPath = tuple[str, str]
OpenCounts = Counter[OpenPath]
MAX_OPEN_LINES = 20
COUNTER = """import sys

_names = set()
_opened = []
_state = {
    "calls": 0, "opens": 0, "sampler_reads": 0, "sampler_scans": 0,
    "starts": 0, "git": 0, "regex": 0, "gates": 0,
}
_live = [True]
_sampler_name = "resident_by_session"
_sampler_file = "/gate_memory.py"


def _chain():
    here = __file__.rsplit("/", 1)[0]
    for entry in sys.path:
        if not entry or entry.rstrip("/") == here:
            continue
        path = entry + "/sitecustomize.py"
        try:
            with open(path) as handle:
                source = handle.read()
        except OSError:
            continue
        exec(compile(source, path, "exec"), {"__name__": "sitecustomize", "__file__": path})
        return


def _program(event, args):
    if event == "subprocess.Popen":
        command = args[1]
        return command if isinstance(command, str) else command[0]
    return args[0]


def _sampler_read(path):
    if isinstance(path, bytes):
        path = bytes.decode(path, "utf-8", "surrogateescape")
    if not isinstance(path, str) or not path.endswith("/stat"):
        return False
    root, _, pid = path[:-5].rpartition("/")
    if root != "/proc" or not pid.isascii() or not pid.isdecimal():
        return False
    frame = sys._getframe().f_back.f_back
    while frame is not None:
        code = frame.f_code
        if code.co_name == _sampler_name and code.co_filename.endswith(_sampler_file):
            return True
        frame = frame.f_back
    return False


def _audit(event, args):
    if not _live[0]:
        return
    if event == "import":
        _names.add(args[0])
    elif event == "open":
        if args and _sampler_read(args[0]):
            _state["sampler_reads"] += 1
            return
        _state["opens"] += 1
        if args and isinstance(args[0], (str, bytes)):
            writing = len(args) > 2 and bool(args[2] & (_posix.O_WRONLY | _posix.O_RDWR))
            name = args[0]
            if writing and args[1] is None and isinstance(name, str):
                frame = sys._getframe().f_back
                if frame and frame.f_code.co_name == "_get_default_tempdir" and frame.f_globals.get("__name__") == "tempfile":
                    name = name.rsplit("/", 1)[0] + "/<probe>"
            _opened.append((name, writing))
        else:
            _opened.append(None)
    elif event in ("subprocess.Popen", "os.system", "os.posix_spawn", "os.exec"):
        _state["starts"] += 1
        if str(_program(event, args)).split(" ")[0].rsplit("/", 1)[-1] == "git":
            _state["git"] += 1
        if event == "os.exec":
            _flush(False)
            _reset()
    elif event.startswith("_thread.start"):
        threading = sys.modules.get("threading")
        if threading is not None:
            threading.setprofile(_profile)


def _profile(frame, event, argument):
    if event != "call" and event != "c_call":
        return
    code = frame.f_code
    if code.co_filename.startswith("<frozen importlib"):
        return
    _state["calls"] += 1
    if code.co_name == "compile" and code.co_filename.endswith("_compiler.py"):
        _state["regex"] += 1
    elif event == "call":
        if code.co_name == "run_gate" and code.co_filename.endswith("/gate_runner.py"):
            _state["gates"] += 1
        elif code.co_name == _sampler_name and code.co_filename.endswith(_sampler_file):
            _state["sampler_scans"] += 1


def _reset():
    _names.clear()
    _opened.clear()
    for key in _state:
        _state[key] = 0
    _live[0] = True


def _flush(last=True):
    _live[0] = False
    posix = sys.modules["posix"]
    path = posix.environ[b"HOOK_WORK_OUT"].decode() + "/" + str(posix.getpid())
    line = "%d %d %d %d %d %d %d %d %d\\n" % (
        _state["calls"], len(_names), _state["opens"], _state["sampler_reads"], _state["sampler_scans"],
        _state["starts"], _state["git"], _state["regex"], _state["gates"],
    )
    with open(path, "a") as out:
        out.write(line)
        for opened in _opened:
            if opened is None:
                out.write("unnamed\\n")
            else:
                name, writing = opened
                if isinstance(name, bytes):
                    kind, raw = "b", bytes.hex(name)
                else:
                    kind, raw = "s", str.encode(name, "utf-8", "surrogatepass").hex()
                out.write(f"{kind} {int(writing)} {raw}\\n")
    if last:
        posix.unlink(path + ".live")


_chain()
_posix = sys.modules["posix"]
if b"HOOK_WORK_OUT" in _posix.environ:
    open(_posix.environ[b"HOOK_WORK_OUT"].decode() + "/" + str(_posix.getpid()) + ".live", "w").close()
    import atexit

    atexit.register(_flush)
    del sys.modules["atexit"]
    del atexit
    sys.addaudithook(_audit)
    sys.setprofile(_profile)
"""


PUSH_COPY = re.compile(r"^(/hard-eng-pushes-[0-9]+/hard-eng-push-)[a-z0-9_]{8}(?=/|$)")
SETTINGS_ID = re.compile(r"(?<=^/\.semgrep/settings)[a-z0-9_]{8}(?=\.yml$)")
GATE_TIMES = re.compile(
    r"^(/\.git/hard-eng/gate-cache/hard-eng-gate-times\.json\.)[0-9]+(?=\.tmp$)"
)
CACHE_WRITES = (
    (
        re.compile(
            r"((?:^|/)__pycache__/[^/]+\.cpython-[0-9]+(?:\.opt-[12])?\.pyc\.)[0-9]+$"
        ),
        r"\g<1><id>",
    ),
    (
        re.compile(
            r"((?:^|/)__pycache__/[^/]+\.cpython-[0-9]+-pytest-[0-9]+\.[0-9]+\.[0-9]+\.py[co]\.)[0-9]+$"
        ),
        r"\g<1><pid>",
    ),
    (
        re.compile(
            r"((?:^|/)pytest-cache-files-)[a-z0-9_]{8}(?=/(?:README\.md|\.gitignore|CACHEDIR\.TAG)$)"
        ),
        r"\g<1><id>",
    ),
)
TEMP_FOLDERS = (
    "hard-eng-entries-",
    "hard-eng-gitleaks-",
    "hard-eng-gate-",
    "hard-eng-jscpd-",
    "hard-eng-fallow-",
    "hard-eng-mutation-",
    "hard-eng-dart-parser-",
    "tmp",
)
OPEN_GROUPS = {
    "": ((re.compile(r"^(/proc/)[0-9]+(?=/)"), r"\g<1><pid>"),),
    "clone ": ((GATE_TIMES, r"\g<1><pid>"),),
    "~": ((SETTINGS_ID, "<id>"),),
    "temp ": (
        (re.compile(r"^(/pytest-of-[^/]+/pytest-)[0-9]+(?=/|$)"), r"\g<1><id>"),
        (
            re.compile(
                r"^(/pytest-of-[^/]+/garbage-)[a-f0-9]{8}-[a-f0-9]{4}-4[a-f0-9]{3}-[89ab][a-f0-9]{3}-[a-f0-9]{12}$"
            ),
            r"\g<1><id>",
        ),
        (re.compile(r"^(/hard-eng-gate-times\.json\.)[0-9]+(?=\.tmp$)"), r"\g<1><pid>"),
        (re.compile(r"^(/[^/]+\.pyc\.)[0-9]+$"), r"\g<1><id>"),
        (SETTINGS_ID, "<id>"),
        (re.compile(r"^(/tmp)[a-z0-9_]{8}(?=\.(?:json|yaml|txt)$)"), r"\g<1><id>"),
        (re.compile(r"^(/semgrep-)[a-z0-9_]{8}(?=\.(?:json|yaml)$)"), r"\g<1><id>"),
        (
            re.compile(r"^(/(?:" + "|".join(TEMP_FOLDERS) + r"))[a-z0-9_]{8}(?=/|$)"),
            r"\g<1><id>",
        ),
    ),
}


def grouped_open_name(scope: str, name: str, *, writing: bool = False) -> str:
    if writing:
        for pattern, replacement in CACHE_WRITES:
            name = pattern.sub(replacement, name)
    if scope == "temp " and (copy := PUSH_COPY.match(name)):
        rest = name[copy.end() :]
        if rest.startswith("/project/"):
            rest = "/project" + grouped_open_name(
                "clone ", rest.removeprefix("/project")
            )
        return copy[1] + "<id>" + rest
    for pattern, replacement in OPEN_GROUPS.get(scope, ()):
        name = pattern.sub(replacement, name)
    return name


def open_name(path: str, roots: tuple[OpenPath, ...]) -> OpenPath:
    for scope, root in roots:
        if path == root or path.startswith(root + "/"):
            return scope, path[len(root) :]
    return "", path


def open_roots(source: Path) -> tuple[OpenPath, ...]:
    home = Path.home()
    temporary = {Path("/tmp"), Path(tempfile.gettempdir())}
    if folder := os.environ.get("TMPDIR"):
        temporary.add(Path(folder).absolute())
    roots = [("~", str(home)), ("~", str(home.resolve()))]
    for path in temporary:
        roots.extend((("temp ", str(path)), ("temp ", str(path.resolve()))))
    roots.sort(key=lambda item: len(item[1]), reverse=True)
    return (("source ", str(source)), ("tool ", str(SOURCE)), *roots)


def open_groups(counts: OpenCounts, source: Path = SOURCE) -> OpenCounts:
    roots = open_roots(source)
    grouped: OpenCounts = Counter()
    for (scope, name), count in counts.items():
        if not scope:
            scope, name = open_name(name, roots)
        grouped[scope, grouped_open_name(scope, name)] += count
    return grouped


def display_open(path: OpenPath) -> str:
    scope, name = path
    if scope == "unnamed":
        return "opens without a path"
    return repr(f"~{name}") if scope == "~" else f"{scope}{name!r}"


def open_columns(grouped: dict[str, OpenCounts], paths: list[OpenPath]) -> str:
    return ", ".join(
        f"{side} {sum(counts[path] for path in paths)}"
        for side, counts in grouped.items()
    )


def open_lines(grouped: dict[str, OpenCounts], diffs: OpenCounts) -> list[str]:
    paths = sorted(diffs, key=lambda path: (-diffs[path], path))
    lines = [
        f"    {display_open(path)}: {open_columns(grouped, [path])}"
        for path in paths[:MAX_OPEN_LINES]
    ]
    if rest := paths[MAX_OPEN_LINES:]:
        lines.append(f"    ... {len(rest)} more paths: {open_columns(grouped, rest)}")
    return lines


# Long enough for the callback that dropped a stop to end.
ASK_AGAIN_SECONDS = 0.05


class Stopped(SystemExit):
    """The exit that a stop signal asks for."""


@contextlib.contextmanager
def stops_exit() -> Generator[None]:
    """A timeout, a hang-up or a kill that the process can catch ends the run through its exit path; the caller's handlers and deadline come back after. Python drops an exception that leaves a `__del__` or a callback, so such a stop is raised again until it gets through. After that one, a further stop changes nothing: the run is ending."""
    asked: list[int] = []
    dropped: list[BaseException] = []
    deadline: list[tuple[float, float, float]] = []
    report = sys.unraisablehook

    def stop(number: int, _frame: object) -> None:
        if dropped:
            raise dropped.pop()
        if asked:
            return
        asked.append(number)
        raise KeyboardInterrupt if number == signal.SIGINT else Stopped(128 + number)

    def keep(unraisable: "sys.UnraisableHookArgs") -> None:
        lost = unraisable.exc_value
        if not isinstance(lost, Stopped | KeyboardInterrupt):
            report(unraisable)
            return
        dropped[:] = dropped or [lost]
        outer = signal.setitimer(signal.ITIMER_REAL, ASK_AGAIN_SECONDS)
        if not deadline:
            deadline.append((*outer, time.monotonic()))

    numbers = [signal.SIGTERM, signal.SIGHUP, signal.SIGALRM]
    if signal.getsignal(signal.SIGINT) is signal.default_int_handler:
        numbers.append(signal.SIGINT)
    held = {number: signal.signal(number, stop) for number in numbers}
    sys.unraisablehook = keep
    try:
        yield
    finally:
        if deadline:
            left, again, armed = deadline[0]
            left = max(left - (time.monotonic() - armed), 0.001) if left else 0
            signal.setitimer(signal.ITIMER_REAL, left, again)
        sys.unraisablehook = report
        for number, handler in held.items():
            signal.signal(number, handler)
    if dropped:
        raise dropped.pop()


@contextlib.contextmanager
def stops_wait() -> Generator[None]:
    """A cleanup ends first; a stop that arrives meanwhile ends the run after it."""
    asked: list[int] = []
    held = {
        number: signal.signal(number, lambda number, _frame: asked.append(number))
        for number in (signal.SIGTERM, signal.SIGHUP, signal.SIGALRM, signal.SIGINT)
    }
    try:
        yield
    finally:
        for number, handler in held.items():
            signal.signal(number, handler)
        for number in asked:
            signal.raise_signal(number)


def parser(entries: list[str]) -> argparse.ArgumentParser:
    command = argparse.ArgumentParser(
        prog="hook_work.py",
        description="Run the real command line of a hook entry with the hook code of a base ref and a head ref, each installed in its own clone of the case. Count calls, imports, file opens, process starts and regex compiles in every Python process, then time both beside a control copy of the base.",
    )
    command.add_argument(
        "--base", required=True, help="Git ref of the hook code to compare against"
    )
    command.add_argument(
        "--head", default="HEAD", help="Git ref of the hook code under test"
    )
    command.add_argument(
        "--source",
        type=Path,
        default=SOURCE,
        help="Repository that holds the hook code (default: this one)",
    )
    command.add_argument(
        "--case",
        type=Path,
        help="Repository the entries run on: its HEAD, over its --case-base branch (default: a small project that this checkout's setup installs, with a one-line change that a real Stop and pre-push accept)",
    )
    command.add_argument(
        "--case-base",
        help="Branch of the case that the change is measured from (default: develop, main or master)",
    )
    command.add_argument(
        "--entry",
        action="append",
        choices=entries,
        help="Entry to run; repeat for more (default: all)",
    )
    command.add_argument(
        "--samples",
        type=int,
        help="Timed runs for each side in one pass (default: 3 for stop and pre-push, 40 for the others)",
    )
    command.add_argument("--runs", type=int, default=2, help="Passes of timed runs")
    command.add_argument(
        "--count-runs", type=int, default=5, help="Counted runs for each side"
    )
    return command


KEPT_RECORDS = 40
TOOLS = ("git", "uv", "uvx", "mise", "node", "npm", "npx", "bun", "gitleaks")
# The shell and the temp folder change these between two equal runs.
PASSING_NAMES = ("PWD", "OLDPWD", "SHLVL", "_", "TMPDIR", "TMP", "TEMP")


def tool_versions() -> list[str]:
    """The tools on the path, by file, and the entries of the folder that holds the installed ones."""
    from tool_setup import shared_tool_folder

    found: list[str] = []
    for name in TOOLS:
        if path := shutil.which(name):
            real = os.path.realpath(path)
            facts = os.stat(real)
            found.append(f"{name} {real} {facts.st_size} {facts.st_mtime_ns}")
    store = shared_tool_folder()
    return found + (sorted(os.listdir(store)) if store.is_dir() else [])


def case_history(clone: Path) -> dict[str, object]:
    return {
        "refs": git(clone, "for-each-ref", "--format=%(refname) %(tree) %(*tree)"),
        "history": git(clone, "log", "--format=%T%n%B", "HEAD"),
    }


def standard_history(clone: Path) -> dict[str, object]:
    """The trees of the install and the change, and every commit of the clone without the install folders, which the standard case takes from the checkout of the tool."""
    commits = git(
        clone,
        "log",
        "--all",
        "--full-history",
        "--sparse",
        "--raw",
        "--no-abbrev",
        "--format=%x00%D%n%B",
        "--",
        ".",
        *(f":(exclude){name}" for name in OWNED),
    )
    return {
        "newest": git(clone, "log", "-2", "--format=%T", "HEAD"),
        "history": sorted(commits.split("\0")),
    }


def record_path(
    source: Path,
    case_ids: list[str],
    settings: dict[str, str],
    clone: Path,
    run: list[str],
) -> Path:
    """Where the base counts of one entry are kept, under the common git folder of `source`; the name holds all that can change them."""
    parts = {
        "run": run,
        "case": case_ids,
        **(case_history(clone) if case_ids else standard_history(clone)),
        "python": [sys.version, sys.executable, platform.platform(), os.cpu_count()],
        "tool": [
            (SOURCE / name).read_text()
            for name in ("hook_work.py", "hook_work_case.py")
        ],
        "tools": tool_versions(),
        "environment": {
            name: "" if "SESSION" in name else value
            for name, value in settings.items()
            if name not in (*PASSING_NAMES, "CLAUDE_PROJECT_DIR")
        },
    }
    digest = hashlib.sha256(json.dumps(parts, sort_keys=True).encode()).hexdigest()
    common = git(source, "rev-parse", "--path-format=absolute", "--git-common-dir")
    return Path(common) / "hard-eng/hook-work" / f"{digest}.json"


class Record(NamedTuple):
    """The counted runs and the named opens of the base and the control, and the counts of the unmeasured base run before them."""

    counted: dict[str, list[dict[str, int | str | bool]]]
    opened: dict[str, OpenCounts]
    unmeasured: dict[str, int]


def load_record(path: Path, runs: int, fields: tuple[str, ...]) -> Record | None:
    """The stored record, or None when there is none or any part of it is not whole."""
    try:
        held = json.loads(path.read_text())
        counted = {side: held["counted"][side] for side in ("base", "control")}
        needed = set(fields)
        for side in counted.values():
            if len(side) != runs or any(needed - run.keys() for run in side):
                return None
        opened = {
            side: Counter(
                {(scope, name): count for scope, name, count in held["opened"][side]}
            )
            for side in counted
        }
        unmeasured = {name: int(count) for name, count in held["unmeasured"].items()}
        if needed - {"ending"} - unmeasured.keys():
            return None
    except (OSError, ValueError, KeyError, TypeError, AttributeError):
        return None
    return Record(counted, opened, unmeasured)


def save_record(path: Path, record: Record) -> None:
    """Write the record whole, and keep only the newest ones; a store that cannot be written costs a later run its saving only."""
    opened = {
        side: [[scope, name, count] for (scope, name), count in counts.items()]
        for side, counts in record.opened.items()
    }
    with contextlib.suppress(OSError):
        path.parent.mkdir(parents=True, exist_ok=True)
        write_record(path, {**record._asdict(), "opened": opened})
        held = sorted(path.parent.glob("*.json"), key=os.path.getmtime, reverse=True)
        for old in held[KEPT_RECORDS:]:
            old.unlink(missing_ok=True)


def write_record(path: Path, held: dict[str, object]) -> None:
    partial = path.with_suffix(f".{os.getpid()}")
    partial.write_text(json.dumps(held))
    partial.replace(path)


# A stored time above a year is damage.
LONGEST_SECONDS = 366 * 86_400


def stored_seconds(path: Path) -> float | None:
    """The seconds of the last run that got a timing with this record, or None."""
    with contextlib.suppress(OSError, ValueError, KeyError, TypeError):
        seconds = json.loads(path.read_text())["seconds"]
        if type(seconds) in (int, float) and 0 <= seconds < LONGEST_SECONDS:
            return float(seconds)
    return None


def note_seconds(path: Path, seconds: float) -> None:
    with contextlib.suppress(OSError, ValueError, TypeError):
        write_record(path, {**json.loads(path.read_text()), "seconds": seconds})


def outside_names(opened: OpenCounts, source: Path) -> set[OpenPath]:
    """The files a run opened outside its own clone and temp folders; they name the versions of what it loaded."""
    grouped = open_groups(opened, source)
    return {path for path in grouped if path[0] not in ("clone ", "temp ")}


def git(root: Path, *words: str, data: bytes | None = None) -> str:
    done = subprocess.run(
        ["git", "-C", str(root), *words],
        input=data,
        capture_output=True,
        check=False,
        env={
            key: value
            for key, value in os.environ.items()
            if not key.startswith("GIT_")
        },
    )
    if done.returncode:
        raise ValueError(
            f"git {words[0]} failed in {root.name}: {done.stderr.decode(errors='replace').strip()}"
        )
    return done.stdout.decode(errors="replace").strip()


def resolve(root: Path, ref: str) -> str:
    try:
        return git(root, "rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}")
    except ValueError as error:
        raise ValueError(f"{root.name} has no commit named {ref}") from error


def unpack(repository: Path, commit: str, paths: list[str], target: Path) -> None:
    archive = subprocess.Popen(
        ["git", "-C", str(repository), "archive", "--format=tar", commit, *paths],
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
    )
    try:
        with tarfile.open(fileobj=archive.stdout, mode="r|") as tar:
            tar.extractall(target, filter="data")
    except tarfile.ReadError:
        pass
    if archive.wait():
        found = commit.partition(":")[0]
        step = (
            f"get the commit with git -C {repository} fetch origin {found}"
            if (repository / ".git").exists()
            else "initialize it with git submodule update --init"
        )
        raise ValueError(f"git archive of {commit} failed in {repository}; {step}")


def fill_skills(source: Path, path: str, sha: str, tree: Path) -> None:
    """Each skill link into a submodule becomes the files of the folder it names, at the commit the tree pins, as setup installs them; the rest of the submodule stays out."""
    skills = tree / ".agents/skills"
    inside = f"{tree / path}/"
    for link in sorted(skills.iterdir()) if skills.is_dir() else []:
        if not link.is_symlink():
            continue
        target = os.path.normpath(f"{skills}/{os.readlink(link)}")
        if target.startswith(inside):
            link.unlink()
            unpack(source / path, f"{sha}:{target[len(inside) :]}", [], link)


def tree_digest(tree: Path) -> str:
    """One digest of every path in a tree, with its mode and its bytes or its link target."""
    held: list[tuple[str, int, str]] = []
    for current, folders, files in os.walk(tree):
        for path in (f"{current}/{name}" for name in folders + files):
            mode = os.lstat(path).st_mode
            data = b""
            if stat.S_ISLNK(mode):
                data = os.fsencode(os.readlink(path))
            elif stat.S_ISREG(mode):
                data = Path(path).read_bytes()
            digest = hashlib.sha256(data).hexdigest()
            held.append((os.path.relpath(path, tree), mode, digest))
    return hashlib.sha256(json.dumps(sorted(held)).encode()).hexdigest()


def extract_tree(source: Path, commit: str, tree: Path) -> str:
    """The hook code of one commit, as Git holds it, with each submodule skill filled from the source's own checkout, as setup installs it; compiled once, and each clone gets a copy that keeps the compiled files valid. Returns the digest of the tree without the compiled files."""
    paths = [
        name for name in OWNED if git(source, "ls-tree", "--name-only", commit, name)
    ]
    unpack(source, commit, paths, tree)
    for line in git(source, "ls-tree", "-r", commit, "--", *paths).splitlines():
        facts, _, path = line.partition("\t")
        mode, _, sha = facts.split(" ")
        if mode == GITLINK:
            fill_skills(source, path, sha, tree)
    digest = tree_digest(tree)
    if not compileall.compile_dir(tree / ".hooks", quiet=2, force=True):
        raise ValueError(f"the hook modules of {commit} do not compile")
    return digest


def installed_paths(tree: Path, folders: tuple[str, ...]) -> set[str]:
    found = set()
    for folder in folders:
        for current, children, files in os.walk(tree / folder):
            children[:] = [name for name in children if name != "__pycache__"]
            links = [name for name in children if os.path.islink(f"{current}/{name}")]
            found.update(
                os.path.relpath(f"{current}/{name}", tree) for name in files + links
            )
    return found


def blocked(tree: Path, path: Path) -> bool:
    """The path is taken, or a folder above it is a link or a file, so an empty file there would change the tree's own paths."""
    if os.path.lexists(path):
        return True
    return any(
        os.path.islink(folder) or (os.path.lexists(folder) and not folder.is_dir())
        for folder in path.parents
        if folder.is_relative_to(tree) and folder != tree
    )


def in_held_skill(tree: Path, name: str) -> bool:
    """The path is outside the skills folder, or inside a skill folder that the tree already holds."""
    parts = PurePosixPath(name).parts
    if PurePosixPath(*parts[:2]).as_posix() != SKILLS:
        return True
    return len(parts) > 3 and (tree / SKILLS / parts[2]).is_dir()


def equal_installed_paths(
    base: Path, head: Path, folders: tuple[str, ...], *, new_skills: bool = True
) -> None:
    """Each tree gets an empty file at each path in `folders` that only the other holds: Python's import cache and the listings cost a few calls for each file, whatever it holds, so the counts judge the code, not the number of files. Without `new_skills`, a tree gets no new skill folder, only files in the skill folders it holds."""
    held = {tree: installed_paths(tree, folders) for tree in (base, head)}
    for tree, other in ((base, head), (head, base)):
        for name in sorted(held[other] - held[tree]):
            path = tree / name
            if blocked(tree, path) or not (new_skills or in_held_skill(tree, name)):
                continue
            path.parent.mkdir(parents=True, exist_ok=True)
            path.touch()
            if name.startswith(".hooks/") and path.suffix == ".py":
                compileall.compile_file(path, quiet=2, force=True)


def case_branch(case: Path, named: str | None) -> str:
    """The branch a clone's stop and pre-push read as the default branch: the one asked for, else the first that the case holds."""
    names = [named] if named else ["develop", "main", "master"]
    for name in names:
        with contextlib.suppress(ValueError):
            git(case, "show-ref", "--verify", "--quiet", f"refs/heads/{name}")
            return name
    raise ValueError(
        f"{case.name} has no branch {' or '.join(names)}; name one with --case-base"
    )


def link_submodules(case: Path, clone: Path) -> None:
    """Start each submodule from the case's own copy, so a clone needs no network."""
    if not (clone / ".gitmodules").is_file():
        return
    listing = git(
        clone,
        "config",
        "--file",
        ".gitmodules",
        "--get-regexp",
        r"^submodule\..*\.path$",
    )
    for line in listing.splitlines():
        key, path = line.split(" ", 1)
        if (case / path / ".git").exists():
            name = key.removeprefix("submodule.").removesuffix(".path")
            git(clone, "config", f"submodule.{name}.url", str(case / path))
            git(
                clone,
                "-c",
                "protocol.file.allow=always",
                "submodule",
                "update",
                "--init",
                "--",
                path,
            )


def remove_owned_files(clone: Path) -> None:
    """Delete the tracked files of the install folders, and leave a submodule folder as it is."""
    shutil.rmtree(clone / ".hooks", ignore_errors=True)
    listing = git(clone, "ls-files", "-s", "-z", "--", ".agents")
    for entry in filter(None, listing.split("\0")):
        facts, _, path = entry.partition("\t")
        if facts.split(" ")[0] != GITLINK:
            (clone / path).unlink(missing_ok=True)


def keep_named_skills(clone: Path, marker: bytes) -> None:
    """Setup installs only the skills its source file names; an older file names none, and its install kept them all."""
    try:
        named = json.loads(marker).get("skills")
    except (ValueError, AttributeError):
        return
    folder = clone / ".agents/skills"
    if not isinstance(named, list) or not folder.is_dir():
        return
    for skill in folder.iterdir():
        if skill.name in named:
            continue
        if skill.is_symlink():
            skill.unlink()
        elif skill.is_dir():
            shutil.rmtree(skill)


def copy_tree(source: Path, target: Path) -> None:
    """Merge `source` into `target`, keeping links and times; a copy-on-write clone where the file system has one, as parallel runs write many small files, else a plain copy."""
    flag = {"darwin": "-c", "linux": "--reflink=auto"}.get(sys.platform)
    target.mkdir(parents=True, exist_ok=True)
    if flag:
        command = ["cp", flag, "-R", "-p", f"{source}/.", str(target)]
        if subprocess.run(command, capture_output=True, check=False).returncode == 0:
            return
    shutil.copytree(source, target, symlinks=True, dirs_exist_ok=True)


def install(clone: Path, tree: Path, keep_marker: bool = False) -> None:
    """Replace the install folders with the tree; with `keep_marker`, the case's source marker stays, as a real install holds one."""
    marker = clone / SOURCE_MARKER
    kept = marker.read_bytes() if keep_marker and marker.is_file() else None
    remove_owned_files(clone)
    for name in OWNED:
        if (tree / name).is_dir():
            copy_tree(tree / name, clone / name)
    if kept is not None:
        marker.parent.mkdir(exist_ok=True)
        marker.write_bytes(kept)
        keep_named_skills(clone, kept)
    git(clone, "add", "-A")
    git(
        clone,
        *IDENTITY,
        "commit",
        "-q",
        "--allow-empty",
        "-m",
        "install the hooks under test",
    )


def changes(case: Path, base: str, head: str) -> bytes:
    """What the case changes outside the install folders, as a patch."""
    done = subprocess.run(
        [
            "git",
            "-C",
            str(case),
            "diff",
            "--binary",
            base,
            head,
            "--",
            ".",
            *(f":(exclude){name}" for name in OWNED),
        ],
        capture_output=True,
        check=True,
    )
    return done.stdout


def share_tool_store(temporary: Path) -> None:
    """A clone's own temp folder links to the tool folder that a real run on this machine uses, so the hook finds its installed tools."""
    from tool_setup import shared_tool_folder

    store = shared_tool_folder()
    link = temporary / store.name
    if not link.is_symlink():
        store.mkdir(parents=True, exist_ok=True)
        link.symlink_to(store, target_is_directory=True)


def build_clone(
    case: Path,
    tree: Path,
    clone: Path,
    branch: str,
    base: str,
    head: str,
    before_change: Callable[[], None] | None,
    keep_marker: bool = False,
) -> None:
    """A clone whose `branch` holds the case's base with the hooks under test installed, and whose checked out branch holds the case's own change on top; `before_change` runs between the two."""
    done = subprocess.run(
        ["git", "clone", "--shared", "-q", str(case), str(clone)],
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode:
        raise ValueError(f"cloning {case.name} failed: {done.stderr.strip()}")
    with (clone / ".git/info/exclude").open("a") as exclude:
        exclude.write("__pycache__/\n.hard-eng/\ncoverage/\n")
    link_submodules(case, clone)
    git(clone, "checkout", "-q", "--detach", base)
    install(clone, tree, keep_marker)
    git(clone, "branch", "-f", branch, "HEAD")
    remote = clone.parent / f"{clone.name}-remote.git"
    git(clone.parent, "init", "-q", "--bare", "--template=", "-b", branch, str(remote))
    (remote / "objects/info/alternates").write_text(f"{clone / '.git/objects'}\n")
    git(remote, "update-ref", f"refs/heads/{branch}", git(clone, "rev-parse", "HEAD"))
    git(clone, "remote", "set-url", "origin", str(remote))
    git(clone, "fetch", "-q", "origin")
    git(clone, "remote", "set-head", "origin", branch)
    git(clone, "switch", "-q", "-c", "hook-work")
    if before_change:
        before_change()
    patch = changes(case, base, head)
    if patch:
        git(clone, "apply", "--index", "--whitespace=nowarn", data=patch)
        git(clone, *IDENTITY, "commit", "-q", "-m", "the change under test")


def offline_gates(case: Path) -> None:
    """The case's security scan reads the installed local rules with metrics off, so it needs no registry download behind the blocked network; its time budgets are this checkout's, so a busy machine does not stop a gate that passes."""
    path = case / "hard-eng.gates.json"
    config = json.loads(path.read_text())
    for gate in config["shared"]:
        if gate.get("role") == "security":
            words = gate["command"]
            at = words.index("--config")
            words[at + 1 : at + 2] = [
                ".agents/skills/he/semgrep/python.yaml",
                "--metrics",
                "off",
            ]
    own = json.loads((SOURCE / "hard-eng.gates.json").read_text())["shipping"]
    budgets = {key: own[key] for key in ("ci_seconds", "pre_push_seconds")}
    shipping = {**SHIPPING, **budgets}
    path.write_text(json.dumps({**config, "shipping": shipping}, indent=2) + "\n")


def standard_case(scratch: Path, sealed: dict[str, str]) -> Path:
    """A small project that this checkout's setup installs on `develop`, with a one-line change on a work branch: a real Stop and pre-push accept it with no plan, look record or review, and reach their gates with no network."""
    from tool_setup import yaml_python

    case = scratch / "case"
    case.mkdir()
    git(case, "init", "-q", "-b", CASE_BASE)
    for name, text in DOCS.items():
        (case / name).write_text(text)
    shutil.copyfile(SOURCE / ".agents/starters/python/main.py", case / "main.py")
    done = subprocess.run(
        yaml_python(str(SOURCE / "setup.py"), str(case)),
        cwd=case,
        capture_output=True,
        text=True,
        env={
            **sealed,
            "GIT_CONFIG_COUNT": "2",
            "GIT_CONFIG_KEY_0": "user.name",
            "GIT_CONFIG_VALUE_0": "hook-work",
            "GIT_CONFIG_KEY_1": "user.email",
            "GIT_CONFIG_VALUE_1": "hook-work@example.invalid",
        },
        check=False,
    )
    if done.returncode:
        raise ValueError(
            f"the standard case setup failed: {(done.stderr or done.stdout).strip()[-400:]}"
        )
    marker = case / SOURCE_MARKER
    installed = json.loads(marker.read_text())
    marker.write_text(json.dumps({**installed, "revision": FIXED_REVISION}) + "\n")
    git(case, "add", "-f", SOURCE_MARKER)
    git(case, *IDENTITY, "commit", "-q", "--amend", "--no-edit")
    offline_gates(case)
    git(case, "add", "-A")
    git(case, *IDENTITY, "commit", "-q", "-m", "the standard case")
    git(case, "switch", "-q", "-c", "work")
    with (case / "README.md").open("a") as readme:
        readme.write("One more line.\n")
    git(case, "add", "README.md")
    git(case, *IDENTITY, "commit", "-q", "-m", "a one-line change")
    return case


def lookups_too_long(_signal: int, _frame: object) -> None:
    raise TimeoutError("the lookups passed their time limit")


@contextlib.contextmanager
def time_limit(seconds: float) -> Generator[None]:
    """One total time limit for the lookups inside, below the limit of their CI job."""
    held = signal.signal(signal.SIGALRM, lookups_too_long)
    outer, again = signal.setitimer(signal.ITIMER_REAL, seconds)
    began = time.monotonic()
    try:
        yield
    finally:
        left = max(outer - (time.monotonic() - began), 0.001) if outer else 0
        signal.signal(signal.SIGALRM, held)
        signal.setitimer(signal.ITIMER_REAL, left, again)
