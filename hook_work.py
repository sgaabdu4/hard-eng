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
from collections.abc import Callable, Generator
from pathlib import Path
from types import FrameType
from typing import NamedTuple

OWNED = (".hooks", ".agents")
INSTALLED = (".hooks", ".agents/skills")
GITLINK = "160000"
SOURCE_MARKER = ".hooks/hard-eng-source.json"
UPDATE_NOT_MEASURED = (
    f"  the background update start was not measured: the copy has no {SOURCE_MARKER}, "
    "and with it the session would call api.github.com and clone from GitHub, "
    "which makes the count slow and different on each run"
)
CRASH = "Traceback (most recent call last):"
IDENTITY = ("-c", "user.name=hook-work", "-c", "user.email=hook-work@example.invalid")
PROXIES = (
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "ALL_PROXY",
    "https_proxy",
    "http_proxy",
    "all_proxy",
)
DEAD_PORT = "http://127.0.0.1:9"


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


def case_branch(case: Path, named: str | None) -> str:
    """The branch a clone's stop and pre-push read as the default branch: the one asked for, else the first that the case holds."""
    names = [named] if named else ["develop", "main", "master"]
    for name in names:
        if (
            subprocess.run(
                [
                    "git",
                    "-C",
                    str(case),
                    "show-ref",
                    "--verify",
                    "--quiet",
                    f"refs/heads/{name}",
                ],
                check=False,
            ).returncode
            == 0
        ):
            return name
    raise ValueError(
        f"{case.name} has no branch {' or '.join(names)}; name one with --case-base"
    )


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
        for suffix, _ in pads:
            shutil.copytree(
                scratch / f"{side}-tree",
                scratch / f"{side}-tree{suffix}",
                symlinks=True,
            )
    for suffix, folders in pads:
        equal_installed_paths(
            scratch / f"base-tree{suffix}", scratch / f"head-tree{suffix}", folders
        )


def equal_installed_paths(base: Path, head: Path, folders: tuple[str, ...]) -> None:
    """Each tree gets an empty file at each path in `folders` that only the other holds: Python's import cache and the listings cost a few calls for each file, whatever it holds, so the counts judge the code, not the number of files."""
    held = {tree: installed_paths(tree, folders) for tree in (base, head)}
    for tree, other in ((base, head), (head, base)):
        for name in sorted(held[other] - held[tree]):
            path = tree / name
            if blocked(tree, path):
                continue
            path.parent.mkdir(parents=True, exist_ok=True)
            path.touch()
            if name.startswith(".hooks/") and path.suffix == ".py":
                compileall.compile_file(path, quiet=2, force=True)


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


def install(clone: Path, tree: Path, keep_marker: bool = False) -> None:
    """Replace the install folders with the tree; with `keep_marker`, the case's source marker stays, as a real install holds one."""
    marker = clone / SOURCE_MARKER
    kept = marker.read_bytes() if keep_marker and marker.is_file() else None
    remove_owned_files(clone)
    for name in OWNED:
        if (tree / name).is_dir():
            shutil.copytree(
                tree / name, clone / name, symlinks=True, dirs_exist_ok=True
            )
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


def _reset():
    _names.clear()
    for key in _state:
        _state[key] = 0
    _live[0] = True


def _flush(last=True):
    _live[0] = False
    posix = sys.modules["posix"]
    path = posix.environ[b"HOOK_WORK_OUT"].decode() + "/" + str(posix.getpid())
    line = "%d %d %d %d %d %d\\n" % (
        _state["calls"], len(_names), _state["opens"], _state["starts"], _state["git"], _state["regex"],
    )
    with open(path, "a") as out:
        out.write(line)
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
    """The command line a hook setting runs, relative to the project folder, what the hook reads on standard input, and the output that says it found nothing to check."""

    words: tuple[str, ...]
    stdin: Callable[[Path], str]
    needs_session: bool
    idle: str
    keeps_marker: bool = True


def padded_tree(entry: Entry) -> tuple[str, tuple[str, ...]]:
    """The tree suffix of an entry and the folders padded in it; the session lists the skill folders itself, so only its hook files are padded."""
    return ("-equal", INSTALLED) if entry.keeps_marker else ("-hooks", (".hooks",))


class Once(NamedTuple):
    code: int
    outcome: str
    last_line: str
    idle: bool
    work: dict[str, int]
    cpu: float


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
        (".hooks/hard-eng.py", "session", "claude"),
        session_payload,
        False,
        "",
        keeps_marker=False,
    ),
    "guard": Entry((".hooks/polling.py",), guard_payload, False, ""),
    "guard-sibling": Entry((".hooks/polling.py",), sibling_payload, False, ""),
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
    temporary = clone.parent / f"{clone.name}-temp"
    temporary.mkdir(exist_ok=True)
    env["TMPDIR"] = str(temporary)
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


def read_counts(folder: Path) -> dict[str, int]:
    """The sum of the lines that every Python process of one run wrote."""
    total = dict.fromkeys(COUNTS, 0)
    for path in folder.iterdir():
        if path.suffix == ".live":
            continue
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
        if count:
            wait_for_processes(counts)
        work = read_counts(counts) if count else dict.fromkeys(COUNTS, 0)
        return Once(
            done.returncode,
            outcome_of(done.returncode, done.stdout, done.stderr),
            last_line(done.stdout, done.stderr),
            bool(self.entry.idle) and self.entry.idle in done.stdout,
            work,
            cpu * 1000,
        )


SIDES = ("base", "head", "control")
STRICT = ("imports", "file opens", "process starts", "regex compiles")
SOURCE = Path(__file__).resolve().parent
ENDED_RUN = re.compile(r"hook-work-(\d+)-[a-z0-9_]{8}")
Runs = list[dict[str, int | str | bool]]
Counted = dict[str, Runs]
Bests = list[dict[str, float]]


class Measured(NamedTuple):
    counted: Counted
    bests: Bests
    last_lines: dict[str, str]


def turn(turns: int) -> tuple[str, ...]:
    shift = turns % len(SIDES)
    return SIDES[shift:] + SIDES[:shift]


def inside_band(bases: list[float], heads: list[float], controls: list[float]) -> bool:
    """Head's CPU difference in each run is no more than what two copies of the base show: their largest gap in any run, or the spread of either across runs."""
    band = max(
        max(bases) - min(bases),
        max(controls) - min(controls),
        *(abs(control - base) for base, control in zip(bases, controls, strict=True)),
    )
    return all(head - base <= band for base, head in zip(bases, heads, strict=True))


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


def blocker(counted: Counted) -> str | None:
    """Why the counts cannot judge head, or None."""
    labels = {side: outcomes(counted, side) for side in SIDES}
    if len(set(labels.values())) != 1 or "/" in labels["base"]:
        return (
            "the outcomes differ (base exit "
            f"{labels['base']}, head exit {labels['head']}, control exit {labels['control']})"
        )
    if any(run.get("idle") for side in SIDES for run in counted[side]):
        return "the hook found nothing to check, so its work was not measured"
    for name in STRICT:
        low = lows(counted, name)
        if low["base"] != low["control"]:
            return f"two copies of the base disagree on {name} ({low['base']} and {low['control']})"
    return None


def verdict(name: str, counted: Counted, bests: Bests) -> str:
    if reason := blocker(counted):
        return f"{name}: no verdict, {reason}"
    low = lows(counted, "calls")
    fewer = low["head"] <= low["base"] + noise(counted, "calls") and all(
        lows(counted, strict)["head"] <= lows(counted, strict)["base"]
        for strict in STRICT
    )
    inside = inside_band(
        [best["base"] for best in bests],
        [best["head"] for best in bests],
        [best["control"] for best in bests],
    )
    return f"{name}: counts head <= base: {'yes' if fewer else 'no'}; CPU difference inside the control band: {'yes' if inside else 'no'}"


def measure(
    clones: dict[str, Clone], samples: int, repeats: int, count_runs: int
) -> Measured:
    for side in SIDES:
        clones[side].once(count=False)
    counted: Counted = {side: [] for side in SIDES}
    last_lines: dict[str, str] = {}
    for round_number in range(count_runs):
        for side in turn(round_number):
            done = clones[side].once(count=True)
            counted[side].append(
                {
                    **done.work,
                    "exit": done.code,
                    "outcome": done.outcome,
                    "idle": done.idle,
                }
            )
            if done.code or " " in done.outcome:
                last_lines[side] = done.last_line
    if blocker(counted):
        return Measured(counted, [], last_lines)
    bests: Bests = []
    for _ in range(repeats):
        best = dict.fromkeys(SIDES, float("inf"))
        for sample in range(samples):
            for side in turn(sample):
                best[side] = min(best[side], clones[side].once(count=False).cpu)
        bests.append(best)
    return Measured(counted, bests, last_lines)


def count_lines(name: str, measured: Measured) -> list[str]:
    counted = measured.counted
    codes = {
        side: "/".join(sorted({str(run["exit"]) for run in counted[side]}))
        for side in SIDES
    }
    lines = [
        f"{name}: exit codes base {codes['base']} head {codes['head']} control {codes['control']}",
        *(
            f"  {side} output ends: {line}"
            for side, line in measured.last_lines.items()
        ),
        f"  {'count':<16}{'base':>12}{'head':>12}{'control':>12}{'noise':>10}",
    ]
    for count in COUNTS:
        low = lows(counted, count)
        lines.append(
            f"  {count:<16}{low['base']:>12}{low['head']:>12}{low['control']:>12}{noise(counted, count):>10}"
        )
    return lines


def cpu_lines(name: str, bests: Bests) -> list[str]:
    return [
        f"  {name} run {number}: base {best['base']:.1f} head {best['head']:.1f} control {best['control']:.1f} (head - base {best['head'] - best['base']:+.1f}, control - base {best['control'] - best['base']:+.1f})"
        for number, best in enumerate(bests, 1)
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
        help="Repository the entries run on: its HEAD, over its --case-base branch (default: --source)",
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
        "--samples", type=int, default=40, help="Timed runs for each side in one pass"
    )
    command.add_argument("--runs", type=int, default=2, help="Passes of timed runs")
    command.add_argument(
        "--count-runs", type=int, default=5, help="Counted runs for each side"
    )
    return command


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
    stops = [getattr(signal, name) for name in ("SIGTERM", "SIGHUP", "SIGALRM")]
    held = {number: signal.signal(number, stop_with_cleanup) for number in stops}
    try:
        return measure_all(args)
    finally:
        for number, handler in held.items():
            signal.signal(number, handler)


def measure_all(args: argparse.Namespace) -> int:
    source = args.source.resolve()
    case = (args.case or args.source).resolve()
    names = args.entry or list(ENTRIES)
    try:
        commits = {
            "base": resolve(source, args.base),
            "head": resolve(source, args.head),
        }
        branch = case_branch(case, args.case_base)
        case_base, case_head = resolve(case, branch), resolve(case, "HEAD")
        measured: dict[str, Measured] = {}
        unmeasured: set[str] = set()
        with scratch_folder() as scratch:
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
                    clones, args.samples, args.runs, args.count_runs
                )
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        print(f"Hard Eng: {error}", file=sys.stderr)
        return 1
    print(
        f"hook-work: base {commits['base'][:7]} head {commits['head'][:7]}, case {case.name} ({case_base[:7]} to {case_head[:7]}); counts after one unmeasured run, CPU best of {args.samples} in {args.runs} runs, sides in turns"
    )
    for name in names:
        print("\n".join(count_lines(name, measured[name])))
        if name in unmeasured:
            print(UPDATE_NOT_MEASURED)
    print(
        "CPU ms, one line for each run (counts above judge the work; CPU judges the time)"
    )
    for name in names:
        print("\n".join(cpu_lines(name, measured[name].bests)))
    print()
    for name in names:
        print(verdict(name, measured[name].counted, measured[name].bests))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
