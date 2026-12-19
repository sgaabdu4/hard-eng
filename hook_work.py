"""`hook-work`: run the real command line of a hook entry with the hook code of a base ref and a head ref, count the work it does, then time it beside a control."""

import argparse
import compileall
import contextlib
import json
import os
import re
import resource
import shutil
import signal
import subprocess
import sys
import tarfile
import tempfile
import time
from collections import Counter
from collections.abc import Callable, Generator
from pathlib import Path, PurePosixPath
from types import FrameType
from typing import NamedTuple

from hook_work_case import (
    GITLINK,
    OWNED,
    SOURCE_MARKER,
    build_clone,
    case_branch,
    copy_tree,
    git,
    resolve,
    standard_case,
)

SKILLS = ".agents/skills"
INSTALLED = (".hooks", SKILLS)
UPDATE_NOT_MEASURED = (
    f"  the background update start was not measured: the copy has no {SOURCE_MARKER}, "
    "and with it the session would call api.github.com and clone from GitHub, "
    "which makes the count slow and different on each run"
)
CRASH = "Traceback (most recent call last):"
FAILED_GATE = re.compile(r"^Failed gates: (.+)$", re.MULTILINE)
FOOTER = re.compile(r"^(Pre-push verification: )\d+(?:\.\d+)?s$")
GATE_RESULT = re.compile(r"^(?:PASS|FAIL) ([^\s:(]+)(?:.* @ (\S+))?$", re.MULTILINE)
PROXIES = (
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "ALL_PROXY",
    "https_proxy",
    "http_proxy",
    "all_proxy",
)
DEAD_PORT = "http://127.0.0.1:9"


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


def extract_tree(source: Path, commit: str, tree: Path) -> None:
    """The hook code of one commit, as Git holds it, with each submodule skill filled from the source's own checkout, as setup installs it; compiled once, and each clone gets a copy that keeps the compiled files valid."""
    paths = [
        name for name in OWNED if git(source, "ls-tree", "--name-only", commit, name)
    ]
    unpack(source, commit, paths, tree)
    for line in git(source, "ls-tree", "-r", commit, "--", *paths).splitlines():
        facts, _, path = line.partition("\t")
        mode, _, sha = facts.split(" ")
        if mode == GITLINK:
            fill_skills(source, path, sha, tree)
    if not compileall.compile_dir(tree / ".hooks", quiet=2, force=True):
        raise ValueError(f"the hook modules of {commit} do not compile")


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


def prepare_trees(
    source: Path, commits: dict[str, str], scratch: Path, names: list[str]
) -> None:
    """The hook code of each side as Git holds it, and, for each padding the entries use, a copy of each with equal installed paths in the padded folders."""
    pads = {padded_tree(ENTRIES[name]) for name in names}
    for side in ("base", "head"):
        extract_tree(source, commits[side], scratch / f"{side}-tree")
        for suffix, _, _ in pads:
            copy_tree(scratch / f"{side}-tree", scratch / f"{side}-tree{suffix}")
    for suffix, folders, new_skills in pads:
        equal_installed_paths(
            scratch / f"base-tree{suffix}",
            scratch / f"head-tree{suffix}",
            folders,
            new_skills=new_skills,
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


FILE_OPENS = "file opens"
COUNTS = (
    "calls",
    "imports",
    FILE_OPENS,
    "process starts",
    "git starts",
    "regex compiles",
    "gate runs",
)
SESSION_ID = "hook-work"
COUNTER = """import sys

_names = set()
_opened = []
_state = {"calls": 0, "opens": 0, "starts": 0, "git": 0, "regex": 0, "gates": 0}
_live = [True]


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


def _audit(event, args):
    if not _live[0]:
        return
    if event == "import":
        _names.add(args[0])
    elif event == "open":
        _state["opens"] += 1
        if args and isinstance(args[0], (str, bytes)):
            _opened.append(args[0])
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
    elif event == "call" and code.co_name == "run_gate" and code.co_filename.endswith("/gate_runner.py"):
        _state["gates"] += 1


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
    line = "%d %d %d %d %d %d %d\\n" % (
        _state["calls"], len(_names), _state["opens"], _state["starts"], _state["git"], _state["regex"], _state["gates"],
    )
    with open(path, "a") as out:
        out.write(line)
        for opened in _opened:
            if isinstance(opened, bytes):
                out.write(f"b {bytes.hex(opened)}\\n")
            else:
                out.write(f"s {str.encode(opened, 'utf-8', 'surrogatepass').hex()}\\n")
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


class Entry(NamedTuple):
    """The command line a hook setting runs, relative to the project folder, what the hook reads on standard input, and whether its work is the check's gates, so each run must reach them."""

    words: tuple[str, ...]
    stdin: Callable[[Path], str]
    needs_session: bool
    gates: bool
    keeps_marker: bool = True


def padded_tree(entry: Entry) -> tuple[str, tuple[str, ...], bool]:
    """The tree suffix of an entry, the folders padded in it, and whether padding may add a skill folder; the session lists the skill folders itself, so its trees get no new skill folder, only the files that differ in the skill folders both sides hold."""
    return (
        ("-equal", INSTALLED, True)
        if entry.keeps_marker
        else ("-hooks", INSTALLED, False)
    )


OpenCounts = Counter[tuple[str, str]]


class Once(NamedTuple):
    code: int
    outcome: str
    last_line: str
    work: dict[str, int]
    cpu: float
    failed: str
    ending: str
    opened: OpenCounts | None = None


def session_payload(clone: Path) -> str:
    return json.dumps(
        {
            "session_id": SESSION_ID,
            "cwd": str(clone),
            "hook_event_name": "SessionStart",
            "source": "startup",
        }
    )


def stop_payload(_clone: Path) -> str:
    return json.dumps({"session_id": SESSION_ID, "stop_hook_active": False})


def guard_payload(clone: Path) -> str:
    return json.dumps(
        {
            "tool_name": "Bash",
            "tool_input": {"command": "git push origin HEAD"},
            "cwd": str(clone),
        }
    )


def sibling_payload(clone: Path) -> str:
    """The guard payload of a command in another worktree of the clone, which holds the same hooks."""
    sibling = clone.parent / f"{clone.name}-sibling"
    if not sibling.exists():
        git(clone, "worktree", "add", "-q", "--detach", str(sibling), "HEAD")
    return guard_payload(sibling)


def push_lines(clone: Path) -> str:
    head = git(clone, "rev-parse", "HEAD")
    return f"refs/heads/hook-work {head} refs/heads/hook-work {'0' * 40}\n"


ENTRIES = {
    "stop": Entry((".hooks/hard-eng.py", "stop", "claude"), stop_payload, True, True),
    "pre-push": Entry((".hooks/hard-eng.py", "pre-push"), push_lines, False, True),
    "session": Entry(
        (".hooks/hard-eng.py", "session", "claude"),
        session_payload,
        False,
        False,
        keeps_marker=False,
    ),
    "guard": Entry((".hooks/polling.py",), guard_payload, False, False),
    "guard-sibling": Entry((".hooks/polling.py",), sibling_payload, False, False),
}


def environment(clone: Path, counter: Path | None, counts: Path) -> dict[str, str]:
    env = {
        key: value for key, value in os.environ.items() if not key.startswith("GIT_")
    }
    env["PYTHONHASHSEED"] = "0"
    env["CLAUDE_PROJECT_DIR"] = str(clone)
    for name in PROXIES:
        env[name] = DEAD_PORT
    for name in ("NO_PROXY", "no_proxy"):
        env.pop(name, None)
    env["UV_OFFLINE"] = "1"
    temporary = clone.parent / f"{clone.name}-temp"
    temporary.mkdir(exist_ok=True)
    env["TMPDIR"] = str(temporary)
    share_tool_store(temporary)
    if counter is not None:
        path = [str(counter), *filter(None, [env.get("PYTHONPATH")])]
        env["PYTHONPATH"] = os.pathsep.join(path)
        env["HOOK_WORK_OUT"] = str(counts)
    return env


def share_tool_store(temporary: Path) -> None:
    """A clone's own temp folder links to the tool folder that a real run on this machine uses, so the hook finds its installed tools."""
    from tool_setup import shared_tool_folder

    store = shared_tool_folder()
    link = temporary / store.name
    if not link.is_symlink():
        store.mkdir(parents=True, exist_ok=True)
        link.symlink_to(store, target_is_directory=True)


def alive(process: int) -> bool:
    try:
        os.kill(process, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    return True


def wait_for_processes(folder: Path, seconds: float = 120.0) -> None:
    """A hook may leave a process running after it ends; its work is the hook's work, so wait for it."""
    deadline = time.monotonic() + seconds
    while any(alive(int(marker.stem)) for marker in folder.glob("*.live")):
        if time.monotonic() > deadline:
            raise ValueError(
                f"a process that the hook started did not end in {seconds:.0f} s"
            )
        time.sleep(0.02)


def open_name(path: str, roots: dict[str, str]) -> tuple[str, str]:
    for scope, root in roots.items():
        if path == root or path.startswith(root + "/"):
            return scope, path[len(root) :]
    return "", path


def read_counts(
    folder: Path, roots: dict[str, str]
) -> tuple[dict[str, int], OpenCounts]:
    """The total work and named opens from every Python process of one run."""
    total = dict.fromkeys(COUNTS, 0)
    opened: OpenCounts = Counter()
    for path in folder.iterdir():
        if path.suffix == ".live":
            continue
        for line in path.read_text().splitlines():
            if line.startswith(("b ", "s ")):
                raw = bytes.fromhex(line[2:])
                name = (
                    os.fsdecode(raw)
                    if line[0] == "b"
                    else raw.decode("utf-8", "surrogatepass")
                )
                opened[open_name(name, roots)] += 1
                continue
            for name, number in zip(COUNTS, line.split(), strict=True):
                total[name] += int(number)
    return total, opened


def last_line(stdout: str, stderr: str) -> str:
    """The last line of what the hook said: the reason of a block, else standard output, else standard error."""
    text = stdout
    try:
        said = json.loads(stdout)
    except ValueError:
        said = None
    if isinstance(said, dict) and isinstance(said.get("reason"), str):
        text = said["reason"]
    elif CRASH in stderr:
        text = ""
    lines = [line.strip() for line in (text or stderr).splitlines() if line.strip()]
    return lines[-1][:240] if lines else ""


def outcome_of(code: int, stdout: str, stderr: str) -> str:
    try:
        said = json.loads(stdout)
    except ValueError:
        said = None
    blocked = isinstance(said, dict) and said.get("decision") == "block"
    hook = said.get("hookSpecificOutput") if isinstance(said, dict) else None
    denied = isinstance(hook, dict) and hook.get("permissionDecision") == "deny"
    if CRASH in stderr or CRASH in stdout:
        return f"{code} crash"
    return f"{code} block" if blocked else f"{code} deny" if denied else str(code)


def ending_of(code: int, stdout: str, stderr: str) -> str:
    """What every run of a side must share: its exit and block, its last line with only the pre-push run time masked, and the gates that printed a result."""
    ending = FOOTER.sub(r"\g<1>Ns", last_line(stdout, stderr))
    gates = ",".join(
        sorted({f"{path or '.'}/{name}" for name, path in GATE_RESULT.findall(stdout)})
    )
    return f"{outcome_of(code, stdout, stderr)} | {ending} | gates {gates or 'none'}"


def failed_gates(stdout: str) -> str:
    """The gates that a check named as failed, in a pre-push's output or a Stop's block reason."""
    try:
        said = json.loads(stdout)
    except ValueError:
        said = None
    from failed_gates import DEBT_FAILED, FAILED_COMMAND_LINE

    text = str(said.get("reason", "")) if isinstance(said, dict) else stdout
    found = [n for m in FAILED_GATE.finditer(text) for n in m[1].split(", ")] or [
        m[1] for m in (*FAILED_COMMAND_LINE.finditer(text), *DEBT_FAILED.finditer(text))
    ]
    return ", ".join(dict.fromkeys(found))


class Clone(NamedTuple):
    entry: Entry
    path: Path
    scratch: Path
    counter: Path

    @property
    def state(self) -> Path:
        return self.scratch / f"{self.path.name}-state"

    def command(self) -> list[str]:
        first, *rest = self.entry.words
        return [sys.executable, str(self.path / first), *rest]

    def restore_state(self) -> None:
        shutil.rmtree(self.path / ".hard-eng", ignore_errors=True)
        if self.state.is_dir():
            shutil.copytree(self.state, self.path / ".hard-eng")

    def start_session(self) -> None:
        """A real session start in the clone, at the base commit, before the change is applied; its folder is the state every run starts from."""
        words = (".hooks/hard-eng.py", "session", "claude")
        done = subprocess.run(
            [sys.executable, str(self.path / words[0]), *words[1:]],
            cwd=self.path,
            input=session_payload(self.path),
            text=True,
            capture_output=True,
            env=environment(self.path, None, self.scratch),
            check=False,
        )
        if done.returncode:
            raise ValueError(
                f"the session start failed: {last_line(done.stdout, done.stderr)}"
            )
        if (self.path / ".hard-eng").is_dir():
            shutil.copytree(self.path / ".hard-eng", self.state)

    def once(self, count: bool) -> Once:
        counts = self.scratch / f"{self.path.name}-counts"
        if count:
            shutil.rmtree(counts, ignore_errors=True)
            counts.mkdir()
        self.restore_state()
        before = resource.getrusage(resource.RUSAGE_CHILDREN)
        env = environment(self.path, self.counter if count else None, counts)
        done = subprocess.run(
            self.command(),
            cwd=self.path,
            input=self.entry.stdin(self.path),
            text=True,
            capture_output=True,
            env=env,
            check=False,
        )
        after = resource.getrusage(resource.RUSAGE_CHILDREN)
        cpu = after.ru_utime - before.ru_utime + after.ru_stime - before.ru_stime
        if count:
            wait_for_processes(counts)
        work, opened = (
            read_counts(counts, {"clone ": str(self.path), "temp ": env["TMPDIR"]})
            if count
            else (dict.fromkeys(COUNTS, 0), None)
        )
        return Once(
            done.returncode,
            outcome_of(done.returncode, done.stdout, done.stderr),
            last_line(done.stdout, done.stderr),
            work,
            cpu * 1000,
            failed_gates(done.stdout),
            ending_of(done.returncode, done.stdout, done.stderr),
            opened,
        )


SIDES = ("base", "head", "control")
STRICT = ("imports", FILE_OPENS, "process starts", "regex compiles")
BASE_DISAGREES = "two copies of the base disagree on "
SOURCE = Path(__file__).resolve().parent
ENDED_RUN = re.compile(r"hook-work-(\d+)-[a-z0-9_]{8}")
Runs = list[dict[str, int | str | bool]]
Counted = dict[str, Runs]
Bests = list[dict[str, float]]


class Timings(NamedTuple):
    bests: Bests
    band: float


class Measured(NamedTuple):
    counted: Counted
    timing: Timings | None
    last_lines: dict[str, str]
    timed: str | None = None
    opened: dict[str, OpenCounts] | None = None


def turn(turns: int) -> tuple[str, ...]:
    shift = turns % len(SIDES)
    return SIDES[shift:] + SIDES[:shift]


def control_band(readings: list[float], samples: int) -> float:
    ordered = sorted(readings)
    return ordered[-samples] - ordered[0]


def inside_band(timing: Timings) -> bool:
    return all(best["head"] - best["base"] <= timing.band for best in timing.bests)


def values(counted: Counted, side: str, name: str) -> list[int]:
    return [int(run[name]) for run in counted[side]]


def lows(counted: Counted, name: str) -> dict[str, int]:
    return {side: min(values(counted, side, name)) for side in SIDES}


def noise(counted: Counted, name: str) -> int:
    """What two copies of the base do not agree on: the spread of each and the gap between them."""
    spreads = [
        max(values(counted, side, name)) - min(values(counted, side, name))
        for side in ("base", "control")
    ]
    low = lows(counted, name)
    return max(*spreads, abs(low["control"] - low["base"]))


def outcomes(counted: Counted, side: str) -> str:
    return "/".join(sorted({str(run["outcome"]) for run in counted[side]}))


def blocker(counted: Counted, gates: bool) -> str | None:
    """Why the counts cannot judge head, or None; an entry whose work is the gates needs a gate run in every run."""
    labels = {side: outcomes(counted, side) for side in SIDES}
    failed = {str(run["failed gates"]) for side in SIDES for run in counted[side]}
    named = "; ".join(sorted(failed - {""}))
    if len(set(labels.values())) != 1 or "/" in labels["base"]:
        return (
            "the outcomes differ (base exit "
            f"{labels['base']}, head exit {labels['head']}, control exit {labels['control']})"
        ) + (f"; failed gates: {named}" if named else "")
    if gates and 0 in (low := lows(counted, "gate runs")).values():
        return f"the runs did not reach the gates (gate runs base {low['base']}, head {low['head']}, control {low['control']}); use a case that the real hook accepts: a valid gates file and a change that passes the size and plan steps"
    if gates and labels["base"] != "0":
        named = named or "none named, see the last lines"
        return f"the hook did not pass (exit {labels['base']}), so its runs took a failure path that a passing run does not; failed gates: {named}"
    if labels["base"] != "0":
        return f"the hook did not end normally (exit {labels['base']}); a refusal on every side is not the work of a normal run"
    for name in STRICT:
        low = lows(counted, name)
        if low["base"] != low["control"]:
            return f"{BASE_DISAGREES}{name} ({low['base']} and {low['control']})"
    return None


def verdict(
    name: str, counted: Counted, timing: Timings | None, timed: str | None
) -> str:
    if reason := timed or blocker(counted, ENTRIES[name].gates):
        return f"{name}: no verdict, {reason}"
    assert timing is not None
    low = lows(counted, "calls")
    fewer = low["head"] <= low["base"] + noise(counted, "calls") and all(
        lows(counted, strict)["head"] <= lows(counted, strict)["base"]
        for strict in STRICT
    )
    inside = inside_band(timing)
    return f"{name}: counts head <= base: {'yes' if fewer else 'no'}; CPU difference inside the control band: {'yes' if inside else 'no'}"


def counted_runs(
    clones: dict[str, Clone], count_runs: int
) -> tuple[Counted, dict[str, str], dict[str, OpenCounts]]:
    """The counts in turn order, last lines of unusual outcomes and named opens from each lowest file-open count."""
    counted: Counted = {side: [] for side in SIDES}
    last_lines: dict[str, str] = {}
    opened: dict[str, OpenCounts] = {}
    for round_number in range(count_runs):
        for side in turn(round_number):
            done = clones[side].once(count=True)
            if not counted[side] or done.work[FILE_OPENS] < min(
                values(counted, side, FILE_OPENS)
            ):
                opened[side] = done.opened or Counter()
            counted[side].append(
                {
                    **done.work,
                    "exit": done.code,
                    "outcome": done.outcome,
                    "last line": done.last_line,
                    "failed gates": done.failed,
                    "ending": done.ending,
                }
            )
            reached = done.work["gate runs"] or not clones[side].entry.gates
            if done.code or " " in done.outcome or not reached:
                last_lines[side] = done.last_line
    return counted, last_lines, opened


def unlike_ends(counted: Counted) -> tuple[str, str] | None:
    """A side whose counted runs did not all end alike, and why."""
    for side in SIDES:
        if len(endings := {str(run["ending"]) for run in counted[side]}) > 1:
            return (
                side,
                f"the counted runs of {side} did not all end alike: {'; '.join(sorted(endings))}",
            )
    return None


def measure(
    clones: dict[str, Clone], samples: int, repeats: int, count_runs: int
) -> Measured:
    for side in SIDES:
        clones[side].once(count=False)
    counted, last_lines, opened = counted_runs(clones, count_runs)
    if blocker(counted, clones["base"].entry.gates):
        return Measured(counted, None, last_lines, opened=opened)
    if unlike := unlike_ends(counted):
        side, why = unlike
        last_lines[side] = str(counted[side][-1]["last line"])
        return Measured(counted, None, last_lines, why)
    bests: Bests = []
    control_readings: list[float] = []
    for _ in range(repeats):
        best = dict.fromkeys(SIDES, float("inf"))
        for sample in range(samples):
            for side in turn(sample):
                done = clones[side].once(count=False)
                held = counted[side][0]
                if done.ending != held["ending"]:
                    last_lines[side] = done.last_line
                    why = f'a timed run of {side} ended as "{done.ending}", its counted runs as "{held["ending"]}"'
                    why += f"; failed gates: {done.failed}" if done.failed else ""
                    return Measured(counted, None, last_lines, why)
                if side != "head":
                    control_readings.append(done.cpu)
                best[side] = min(best[side], done.cpu)
        bests.append(best)
    band = control_band(control_readings, samples)
    return Measured(counted, Timings(bests, band), last_lines, opened=opened)


def open_lines(opened: dict[str, OpenCounts], side: str) -> list[str]:
    base, other = opened["base"], opened[side]
    diffs = other - base
    if side == "control":
        diffs += base - other
    paths = sorted(diffs, key=lambda path: (-diffs[path], path))
    lines = [
        f"    {scope}{name!r}: base {base[scope, name]}, {side} {other[scope, name]}"
        for scope, name in paths[:20]
    ]
    if len(paths) > 20:
        lines.append(f"    ... {len(paths) - 20} more paths")
    return ["  file opens by path:", *lines] if lines else []


def count_lines(name: str, measured: Measured) -> list[str]:
    counted = measured.counted
    codes = {
        side: "/".join(sorted({str(run["exit"]) for run in counted[side]}))
        for side in SIDES
    }
    lines = [
        f"{name}: exit codes base {codes['base']} head {codes['head']} control {codes['control']}",
        *(
            f"  {side} output ends: {line or '(nothing on standard output or standard error)'}"
            for side, line in measured.last_lines.items()
        ),
        f"  {'count':<16}{'base':>12}{'head':>12}{'control':>12}{'noise':>10}",
    ]
    for count in COUNTS:
        low = lows(counted, count)
        lines.append(
            f"  {count:<16}{low['base']:>12}{low['head']:>12}{low['control']:>12}{noise(counted, count):>10}"
        )
    if measured.opened is not None:
        opened = lows(counted, FILE_OPENS)
        if measured.timing is not None and opened["head"] > opened["base"]:
            lines.extend(open_lines(measured.opened, "head"))
        elif opened["base"] != opened["control"] and (
            blocker(counted, ENTRIES[name].gates) or ""
        ).startswith(f"{BASE_DISAGREES}{FILE_OPENS} "):
            lines.extend(open_lines(measured.opened, "control"))
    return lines


def cpu_lines(name: str, timing: Timings | None) -> list[str]:
    if timing is None:
        return []
    return [
        *(
            f"  {name} run {number}: base {best['base']:.1f} head {best['head']:.1f} control {best['control']:.1f} (head - base {best['head'] - best['base']:+.1f}, control - base {best['control'] - best['base']:+.1f})"
            for number, best in enumerate(timing.bests, 1)
        ),
        f"  {name} CPU band: {timing.band:.3f} ms",
    ]


def parser() -> argparse.ArgumentParser:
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
        choices=sorted(ENTRIES),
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


def timed_samples(chosen: int | None, name: str) -> int:
    """Each Stop and pre-push run runs real gates for seconds, so these entries take fewer timed runs than the ones that end in milliseconds."""
    if chosen is not None:
        return chosen
    return 3 if ENTRIES[name].gates else 40


def changed_files(clone: Path, branch: str) -> list[str]:
    return git(clone, "diff", "--name-only", f"{branch}..HEAD").splitlines()


def prepare(
    name: str,
    case: Path,
    scratch: Path,
    branch: str,
    base: str,
    head: str,
    built: dict[tuple[bool, bool], dict[str, Path]],
) -> dict[str, Clone]:
    """Entries with the same install and session start share one clone for each side; each run restores the clone's state first."""
    entry = ENTRIES[name]
    paths = built.setdefault((entry.keeps_marker, entry.needs_session), {})
    clones: dict[str, Clone] = {}
    for side in SIDES:
        path = paths.get(side, scratch / f"{name}-{side}-case")
        clone = Clone(entry, path, scratch, scratch / "counter")
        if side not in paths:
            suffix = padded_tree(entry)[0]
            tree = scratch / f"{'head' if side == 'head' else 'base'}-tree{suffix}"
            session = clone.start_session if entry.needs_session else None
            build_clone(
                case, tree, path, branch, base, head, session, entry.keeps_marker
            )
            paths[side] = path
        clones[side] = clone
    listed = {tuple(changed_files(clone.path, branch)) for clone in clones.values()}
    if len(listed) != 1:
        raise ValueError(f"the clones of {name} see different changed files: {listed}")
    return clones


@contextlib.contextmanager
def scratch_folder() -> Generator[Path]:
    """The folder of one run, named for its process; it is removed on every exit, and removed again if a hook that was killed wrote into it meanwhile. A kill that no exit path sees leaves it, so each run first removes the folders whose owner has ended."""
    temporary = Path(tempfile.gettempdir())
    for path in temporary.glob("hook-work-*"):
        owner = ENDED_RUN.fullmatch(path.name)
        if (
            owner
            and path.is_dir()
            and not path.is_symlink()
            and not alive(int(owner[1]))
        ):
            shutil.rmtree(path, ignore_errors=True)
    folder = Path(tempfile.mkdtemp(prefix=f"hook-work-{os.getpid()}-")).resolve()
    try:
        yield folder
    finally:
        for _ in range(40):
            shutil.rmtree(folder, ignore_errors=True)
            if not folder.exists():
                break
            time.sleep(0.25)


def stop_with_cleanup(number: int, _frame: FrameType | None) -> None:
    """A timeout, a hang-up or a kill that the process can catch ends the run through the exit path that removes its folder."""
    raise SystemExit(128 + number)


def main(argv: list[str]) -> int:
    args = parser().parse_args(argv)
    for name in ("SIGTERM", "SIGHUP", "SIGALRM"):
        signal.signal(getattr(signal, name), stop_with_cleanup)
    source = args.source.resolve()
    names = args.entry or list(ENTRIES)
    try:
        commits = {
            "base": resolve(source, args.base),
            "head": resolve(source, args.head),
        }
        measured: dict[str, Measured] = {}
        unmeasured: set[str] = set()
        with scratch_folder() as scratch:
            case = (
                args.case.resolve()
                if args.case
                else standard_case(
                    scratch, environment(scratch / "case", None, scratch)
                )
            )
            branch = case_branch(case, args.case_base)
            case_base, case_head = resolve(case, branch), resolve(case, "HEAD")
            (scratch / "counter").mkdir()
            (scratch / "counter/sitecustomize.py").write_text(COUNTER)
            prepare_trees(source, commits, scratch, names)
            built: dict[tuple[bool, bool], dict[str, Path]] = {}
            for name in names:
                clones = prepare(
                    name, case, scratch, branch, case_base, case_head, built
                )
                if (
                    name == "session"
                    and not (clones["base"].path / SOURCE_MARKER).exists()
                ):
                    unmeasured.add(name)
                measured[name] = measure(
                    clones,
                    timed_samples(args.samples, name),
                    args.runs,
                    args.count_runs,
                )
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        print(f"Hard Eng: {error}", file=sys.stderr)
        return 1
    print(
        f"hook-work: base {commits['base'][:7]} head {commits['head'][:7]}, case {case.name} ({case_base[:7]} to {case_head[:7]}); counts after one unmeasured run, CPU best of {', '.join(f'{timed_samples(args.samples, name)} for {name}' for name in names)} in {args.runs} runs, sides in turns"
    )
    for name in names:
        print("\n".join(count_lines(name, measured[name])))
        if name in unmeasured:
            print(UPDATE_NOT_MEASURED)
    print(
        "CPU ms, one line for each run (counts above judge the work; CPU judges the time)"
    )
    for name in names:
        print("\n".join(cpu_lines(name, measured[name].timing)))
    print()
    for name in names:
        print(verdict(name, *measured[name][:2], measured[name].timed))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
