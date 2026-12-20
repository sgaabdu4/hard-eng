"""`hook-work`: run the real command line of a hook entry with the hook code of a base ref and a head ref, count the work it does, then time it beside a control."""

import argparse
import contextlib
import json
import os
import re
import resource
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from collections import Counter
from collections.abc import Callable, Generator
from fractions import Fraction
from pathlib import Path
from types import FrameType
from typing import NamedTuple

from hook_work_case import (
    SKILLS,
    SOURCE_MARKER,
    build_clone,
    case_branch,
    copy_tree,
    equal_installed_paths,
    extract_tree,
    git,
    grouped_open_name,
    resolve,
    share_tool_store,
    standard_case,
)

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


FILE_OPENS = "file opens"
COUNTS = (
    "calls",
    "imports",
    FILE_OPENS,
    "sampler reads",
    "sampler scans",
    "process starts",
    "git starts",
    "regex compiles",
    "gate runs",
)
SESSION_ID = "hook-work"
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
            if len(args) > 2 and isinstance(args[0], str) and args[2] & (_posix.O_WRONLY | _posix.O_RDWR):
                frame = sys._getframe().f_back
                while frame and frame.f_code.co_name in ("open", "write_bytes"):
                    frame = frame.f_back
                writer = (frame.f_globals.get("__name__"), frame.f_code.co_name) if frame else None
                if writer == ("tempfile", "_get_default_tempdir"):
                    _opened.append(args[0].rsplit("/", 1)[0] + "/<probe>")
                    return
                if (frame and frame.f_code is _atomic_write) or writer in (
                    ("_pytest.assertion.rewrite", "_write_pyc"),
                    ("_pytest.cacheprovider", "_make_cachedir"),
                ):
                    _opened.append((args[0],))
                    return
            _opened.append(args[0])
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
            elif isinstance(opened, bytes):
                out.write(f"b {bytes.hex(opened)}\\n")
            elif isinstance(opened, tuple):
                out.write(f"w {str.encode(opened[0], 'utf-8', 'surrogatepass').hex()}\\n")
            else:
                out.write(f"s {str.encode(opened, 'utf-8', 'surrogatepass').hex()}\\n")
    if last:
        posix.unlink(path + ".live")


_chain()
_posix = sys.modules["posix"]
_atomic_write = sys.modules["_frozen_importlib_external"]._write_atomic.__code__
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


OpenPath = tuple[str, str]
OpenCounts = Counter[OpenPath]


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
    env.pop("HARD_ENG_GATE_STORE", None)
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


def open_name(path: str, roots: tuple[OpenPath, ...]) -> OpenPath:
    for scope, root in roots:
        if path == root or path.startswith(root + "/"):
            return scope, path[len(root) :]
    return "", path


def read_counts(
    folder: Path, roots: tuple[OpenPath, ...]
) -> tuple[dict[str, int], OpenCounts]:
    """The total work and named opens from every Python process of one run."""
    total = dict.fromkeys(COUNTS, 0)
    opened: OpenCounts = Counter()
    for path in folder.iterdir():
        if path.suffix == ".live":
            continue
        for line in path.read_text().splitlines():
            if line == "unnamed":
                opened["unnamed", ""] += 1
                continue
            if line.startswith(("b ", "s ", "w ")):
                raw = bytes.fromhex(line[2:])
                name = (
                    os.fsdecode(raw)
                    if line[0] == "b"
                    else raw.decode("utf-8", "surrogatepass")
                )
                scope, name = open_name(name, roots)
                if line[0] == "w":
                    name = grouped_open_name(scope, name, writing=True)
                opened[scope, name] += 1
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
            read_counts(counts, (("clone ", str(self.path)), ("temp ", env["TMPDIR"])))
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
    opened: dict[str, OpenCounts]
    timed: str | None = None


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
            return f"two copies of the base disagree on {name} ({low['base']} and {low['control']})"
    return None


def sampler_excess(counted: Counted) -> bool:
    reads = lows(counted, "sampler reads")
    scans = lows(counted, "sampler scans")
    base, head, control = (Fraction(reads[side], scans[side] or 1) for side in SIDES)
    spread = Fraction(noise(counted, "sampler reads"), scans["base"] or 1)
    return head > base + max(abs(base - control), spread)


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
    excess = sampler_excess(counted)
    reason = "; sampler reads per scan above the allowed spread" if excess else ""
    inside = inside_band(timing)
    return f"{name}: counts head <= base: {'yes' if fewer and not excess else 'no'}; CPU difference inside the control band: {'yes' if inside else 'no'}{reason}"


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
        return Measured(counted, None, last_lines, opened)
    if unlike := unlike_ends(counted):
        side, why = unlike
        last_lines[side] = str(counted[side][-1]["last line"])
        return Measured(counted, None, last_lines, opened, why)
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
                    return Measured(counted, None, last_lines, opened, why)
                if side != "head":
                    control_readings.append(done.cpu)
                best[side] = min(best[side], done.cpu)
        bests.append(best)
    band = control_band(control_readings, samples)
    return Measured(counted, Timings(bests, band), last_lines, opened)


MAX_OPEN_LINES = 20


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


def count_lines(name: str, measured: Measured, source: Path) -> list[str]:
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
    opened = lows(counted, FILE_OPENS)
    if len(set(opened.values())) == 1:
        return lines
    grouped = {side: open_groups(measured.opened[side], source) for side in SIDES}
    base, control = grouped["base"], grouped["control"]
    paths: list[str] = []
    if opened["base"] != opened["control"]:
        gap = (control - base) + (base - control)
        paths.extend(open_lines({"base": base, "control": control}, gap))
    paths.extend(open_lines(grouped, grouped["head"] - (base | control)))
    if paths:
        lines.extend(["  file opens by path:", *paths])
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
        if args.runs < 1:
            raise ValueError("--runs must be at least 1")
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
        print("\n".join(count_lines(name, measured[name], source)))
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
