"""A clean environment, Git, and subprocess helpers for the runner and the graders."""

from __future__ import annotations

import os
import shlex
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import threading
import time
import uuid
from collections.abc import Iterable, Mapping
from dataclasses import dataclass
from pathlib import Path

# HARD_ENG_TEST_RUN marks every process of a test run, so the tests can find what a run left behind.
ALWAYS_PASSED = ("PATH", "LANG", "LC_ALL", "LC_CTYPE", "TERM", "TZ", "HARD_ENG_TEST_RUN")
MODEL_COMMANDS = ("claude", "codex", "agy", "gemini")
GIT_CONFIG = (
    "[user]\n\tname = developer\n\temail = developer@example.invalid\n"
    "[init]\n\tdefaultBranch = main\n[gc]\n\tauto = 0\n[commit]\n\tgpgsign = false\n"
)


# Every process of one command has it, also a process that opened a session of its own.
MARK = "RUN_MARK"
PROCESSES = Path("/proc")
_running: dict[str, subprocess.Popen] = {}
_guard = threading.RLock()
_stopping = threading.Event()


class Stopped(BaseException):
    """The runner was told to end, so nothing new starts."""


def end_marked(mark: str) -> None:
    """Ends each process that still carries the mark, also one in a session of its own."""
    for _ in range(100):
        left = marked(f"{MARK}={mark}")
        if not left:
            return
        for one in left:
            try:
                os.kill(one, signal.SIGKILL)
            except (ProcessLookupError, PermissionError):
                pass
        time.sleep(0.02)


def marked(setting: str) -> list[int]:
    """The processes whose environment holds this setting. Linux shows it in /proc; a Mac has no /proc, so `ps` tells it
    there, behind the arguments of each process."""
    if PROCESSES.is_dir():
        wanted = setting.encode()
        return [int(one.name) for one in PROCESSES.iterdir() if one.name.isdigit() and wanted in _environment(one)]
    words = ["/bin/ps", "-A", "-E"] if sys.platform == "darwin" else ["ps", "-A", "e"]
    # `ps` shows its own environment too, so it gets none of the marks.
    quiet = {name: value for name, value in os.environ.items() if name not in (MARK, "HARD_ENG_TEST_RUN")}
    said = subprocess.run([*words, "-ww", "-o", "pid=,command="], capture_output=True, text=True, errors="replace", check=False, env=quiet)
    if said.returncode:
        # A list that could not be read would let every leftover live on unseen.
        raise RuntimeError(f"{' '.join(words)} could not list the processes: {said.stderr.strip()}")
    own = os.getpid()
    found = []
    for line in said.stdout.splitlines():
        first, _, rest = line.strip().partition(" ")
        if first.isdigit() and int(first) != own and setting in rest.split():
            found.append(int(first))
    return found


def _environment(process: Path) -> list[bytes]:
    try:
        return (process / "environ").read_bytes().split(b"\0")
    except OSError:
        return []


def _end(mark: str, group: int) -> None:
    try:
        os.killpg(group, signal.SIGKILL)
    except (ProcessLookupError, PermissionError):
        pass
    end_marked(mark)


def stop_all() -> None:
    """Ends every command that runs, with its children, and lets no other start."""
    _stopping.set()
    with _guard:
        for mark, child in list(_running.items()):
            _end(mark, child.pid)


def clean_env(
    home: Path,
    path_first: Iterable[Path] = (),
    passed: Iterable[str] = (),
    fixed: Mapping[str, str] | None = None,
) -> dict[str, str]:
    """Only the named variables of the caller, with a private home and private folders."""
    env = {name: os.environ[name] for name in (*ALWAYS_PASSED, *passed) if name in os.environ}
    folders = {
        "HOME": home,
        "XDG_DATA_HOME": home / ".local/share",
        "XDG_CONFIG_HOME": home / ".config",
        "XDG_CACHE_HOME": home / ".cache",
        "XDG_STATE_HOME": home / ".local/state",
        "TMPDIR": home / "tmp",
    }
    for name, folder in folders.items():
        folder.mkdir(parents=True, exist_ok=True)
        env[name] = str(folder)
    config = home / ".gitconfig"
    if not config.exists():
        config.write_text(GIT_CONFIG, encoding="utf-8")
    env["PATH"] = os.pathsep.join([*(str(one) for one in path_first), env.get("PATH", os.defpath)])
    env.update(fixed or {})
    return env


@dataclass(frozen=True)
class Done:
    code: int
    out: str
    err: str
    seconds: float
    timed_out: bool


def run(
    argv: list[str], cwd: Path, env: Mapping[str, str], timeout: float, stdin: str | None = None, mark: str | None = None
) -> Done:
    """Runs one command in its own process group and ends what it left behind."""
    started = time.monotonic()
    mark = mark or uuid.uuid4().hex
    out_file, err_file = (Path(env.get("TMPDIR") or tempfile.gettempdir()) / f"{name}-{os.getpid()}-{time.monotonic_ns()}" for name in ("out", "err"))
    with out_file.open("w+b") as out, err_file.open("w+b") as err:
        with _guard:
            if _stopping.is_set():
                raise Stopped
            child = subprocess.Popen(
                argv,
                cwd=cwd,
                env={**env, MARK: mark},
                stdin=subprocess.PIPE if stdin is not None else subprocess.DEVNULL,
                stdout=out,
                stderr=err,
                start_new_session=True,
            )
            _running[mark] = child
        timed_out = False
        try:
            child.communicate(None if stdin is None else stdin.encode(), timeout=timeout)
        except subprocess.TimeoutExpired:
            timed_out = True
        finally:
            _end(mark, child.pid)
            child.wait()
            _running.pop(mark, None)
        seconds = time.monotonic() - started
        out.seek(0)
        err.seek(0)
        texts = [stream.read().decode("utf-8", errors="replace") for stream in (out, err)]
    out_file.unlink()
    err_file.unlink()
    return Done(child.returncode, texts[0], texts[1], seconds, timed_out)


def checked(argv: list[str], cwd: Path, env: Mapping[str, str], timeout: float = 600) -> str:
    done = run(argv, cwd, env, timeout)
    if done.code or done.timed_out:
        raise RuntimeError(f"{' '.join(argv)} failed in {cwd}:\n{(done.out + done.err)[-3000:]}")
    return done.out


def refusing(folder: Path, log: Path) -> Path:
    """Programs that stand in front of every model command, so none starts where the runner cannot count it."""
    folder.mkdir(parents=True, exist_ok=True)
    for name in MODEL_COMMANDS:
        script = f'#!/bin/sh\necho {name} >> {shlex.quote(str(log))}\necho "no second model runs during an eval" >&2\nexit 97\n'
        (folder / name).write_text(script, encoding="utf-8")
        (folder / name).chmod(0o755)
    return folder


def login_shells_keep(home: Path, folders: list[Path]) -> None:
    """A login shell may set PATH again, so the private home puts these folders first once more."""
    line = f'export PATH={shlex.quote(os.pathsep.join(str(one) for one in folders))}:"$PATH"\n'
    for name in (".profile", ".bashrc"):
        (home / name).write_text(line, encoding="utf-8")


def _is_special(path: Path) -> bool:
    kind = path.lstat().st_mode
    return not (stat.S_ISREG(kind) or stat.S_ISDIR(kind) or stat.S_ISLNK(kind))


def git(root: Path, env: Mapping[str, str], *words: str) -> str:
    return checked(["git", *words], root, env)


def copy_tree(source: Path, target: Path, *, share_modules: bool = False) -> None:
    """`share_modules` links the installed packages, for a copy that only runs tests. A pipe or a socket stays behind."""
    top = source / "node_modules"

    def skip(folder: str, names: list[str]) -> list[str]:
        left = ["node_modules"] if share_modules and Path(folder) == source else []
        return left + [name for name in names if _is_special(Path(folder, name))]

    shutil.copytree(source, target, symlinks=True, ignore=skip)
    if share_modules and top.is_dir():
        (target / "node_modules").symlink_to(top.resolve())
