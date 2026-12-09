"""Run the real command line of a hook entry in a clone, with or without the counter, and read back what it did and what it printed."""

import json
import os
import resource
import shutil
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from typing import NamedTuple

COUNTS = (
    "calls",
    "imports",
    "file opens",
    "process starts",
    "git starts",
    "regex compiles",
)
SESSION_ID = "hook-work"
COUNTER = """import sys

_names = set()
_state = {"calls": 0, "opens": 0, "starts": 0, "git": 0, "regex": 0}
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
    elif event in ("subprocess.Popen", "os.system", "os.posix_spawn", "os.exec"):
        _state["starts"] += 1
        if str(_program(event, args)).split(" ")[0].rsplit("/", 1)[-1] == "git":
            _state["git"] += 1
        if event == "os.exec":
            _flush()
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


def _reset():
    _names.clear()
    for key in _state:
        _state[key] = 0
    _live[0] = True


def _flush():
    _live[0] = False
    posix = sys.modules["posix"]
    path = posix.environ[b"HOOK_WORK_OUT"].decode() + "/" + str(posix.getpid())
    line = "%d %d %d %d %d %d\\n" % (
        _state["calls"], len(_names), _state["opens"], _state["starts"], _state["git"], _state["regex"],
    )
    with open(path, "a") as out:
        out.write(line)


_chain()
import atexit

atexit.register(_flush)
del sys.modules["atexit"]
del atexit
sys.addaudithook(_audit)
sys.setprofile(_profile)
"""


class Entry(NamedTuple):
    """The command line a hook setting runs, relative to the project folder, what the hook reads on standard input, and the output that says it found nothing to check."""

    words: tuple[str, ...]
    stdin: Callable[[Path], str]
    needs_session: bool
    idle: str


class Once(NamedTuple):
    code: int
    outcome: str
    last_line: str
    idle: bool
    work: dict[str, int]
    cpu: float


def no_input(_clone: Path) -> str:
    return ""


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


def push_lines(clone: Path) -> str:
    done = subprocess.run(
        ["git", "-C", str(clone), "rev-parse", "HEAD"],
        capture_output=True,
        text=True,
        check=True,
    )
    return (
        f"refs/heads/hook-work {done.stdout.strip()} refs/heads/hook-work {'0' * 40}\n"
    )


ENTRIES = {
    "stop": Entry(
        (".hooks/hard-eng.py", "stop", "claude"),
        stop_payload,
        True,
        "No changes since session base",
    ),
    "pre-push": Entry((".hooks/hard-eng.py", "pre-push"), push_lines, False, ""),
    "session": Entry(
        (".hooks/hard-eng.py", "session", "claude"), session_payload, False, ""
    ),
    "guard": Entry((".hooks/polling.py",), guard_payload, False, ""),
}


def environment(clone: Path, counter: Path | None, counts: Path) -> dict[str, str]:
    env = {
        key: value for key, value in os.environ.items() if not key.startswith("GIT_")
    }
    env["PYTHONHASHSEED"] = "0"
    env["CLAUDE_PROJECT_DIR"] = str(clone)
    if counter is not None:
        path = [str(counter), *filter(None, [env.get("PYTHONPATH")])]
        env["PYTHONPATH"] = os.pathsep.join(path)
        env["HOOK_WORK_OUT"] = str(counts)
    return env


def read_counts(folder: Path) -> dict[str, int]:
    """The sum of the lines that every Python process of one run wrote."""
    total = dict.fromkeys(COUNTS, 0)
    for path in folder.iterdir():
        for line in path.read_text().splitlines():
            for name, number in zip(COUNTS, line.split(), strict=True):
                total[name] += int(number)
    return total


def last_line(stdout: str, stderr: str) -> str:
    """The last line of what the hook said: the reason of a block, else standard output, else standard error."""
    text = stdout
    try:
        said = json.loads(stdout)
    except ValueError:
        said = None
    if isinstance(said, dict) and isinstance(said.get("reason"), str):
        text = said["reason"]
    lines = [line.strip() for line in (text or stderr).splitlines() if line.strip()]
    return lines[-1][:240] if lines else ""


def outcome_of(code: int, stdout: str) -> str:
    try:
        said = json.loads(stdout)
    except ValueError:
        said = None
    blocked = isinstance(said, dict) and said.get("decision") == "block"
    return f"{code} block" if blocked else str(code)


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
        done = subprocess.run(
            self.command(),
            cwd=self.path,
            input=self.entry.stdin(self.path),
            text=True,
            capture_output=True,
            env=environment(self.path, self.counter if count else None, counts),
            check=False,
        )
        after = resource.getrusage(resource.RUSAGE_CHILDREN)
        cpu = after.ru_utime - before.ru_utime + after.ru_stime - before.ru_stime
        work = read_counts(counts) if count else dict.fromkeys(COUNTS, 0)
        return Once(
            done.returncode,
            outcome_of(done.returncode, done.stdout),
            last_line(done.stdout, done.stderr),
            bool(self.entry.idle) and self.entry.idle in done.stdout,
            work,
            cpu * 1000,
        )
