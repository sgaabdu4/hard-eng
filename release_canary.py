"""Try a Hard Eng release on new and installed projects under Claude and Codex; results stay on this machine.

With --ci it only sets up and checks the public new projects, for hard-eng's own CI."""

import argparse
import fcntl
import importlib.util
import io
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import threading
import time
import tokenize
from collections.abc import Generator
from concurrent.futures import FIRST_COMPLETED, Future, ThreadPoolExecutor, wait
from contextlib import contextmanager
from dataclasses import dataclass, field
from functools import partial
from pathlib import Path
from typing import IO, Protocol


class Unit(Protocol):
    """One preparation or agent session; it returns the units that follow it."""

    def __call__(self) -> list["Unit"]: ...


SOURCE = Path(__file__).resolve().parent
sys.path[:0] = [str(SOURCE / ".hooks")]
UPSTREAM = "sgaabdu4/hard-eng"
DICTIONARY = Path("/usr/share/dict/words")
WORDS = frozenset(
    DICTIONARY.read_text().lower().split() if DICTIONARY.is_file() else ()
)
CACHE = Path.home() / "Library/Caches/hard-eng-canary"
LOCK = CACHE.with_name("hard-eng-canary.lock")
SOURCE_ONLY = ("tests/", "features/", "docs/", "assets/")
SOURCE_ONLY_FILES = {
    "README.md",
    "PLAN.md",
    "DECISION.md",
    "AGENTS.override.md",
    "release_canary.py",
    ".github/workflows/canary.yml",
    ".github/workflows/hard-eng.yml",
}
# Runs the project's own installed updater, told that this release is the newest verified one.
UPDATE = (
    'import sys\nfrom pathlib import Path\nsys.path.insert(0, ".hooks")\n'
    "import update\nupdate.latest_verified = lambda previous: sys.argv[1]\n"
    'from update_runner import locked_update\nprint(locked_update(Path(".").resolve()))\n'
)
RECORD = (
    'import sys\nfrom pathlib import Path\nsys.path.insert(0, ".hooks")\n'
    'from update_pr import record_waiting\nsys.exit(not record_waiting(Path(".").resolve()))\n'
)
# Runs the full check, told that this release is verified, so no step asks a Hard Eng host.
CHECK = (
    'import runpy\nimport sys\nsys.path.insert(0, ".hooks")\nimport update\n'
    "verified = sys.argv[1]\nupdate.verified_revision = lambda revision: revision == verified\n"
    'sys.argv = [".hooks/hard-eng.py", "check"]\n'
    'runpy.run_path(".hooks/hard-eng.py", run_name="__main__")\n'
)
STACKS = ("flutter", "nextjs", "opennext", "vite")
# A public project keeps the brownfield target reproducible and free of private names.
BROWNFIELD = (
    "https://github.com/pallets/itsdangerous.git",
    "672971d66a2ef9f85151e53283113f33d642dabd",
)
# `adopt` refuses a project with no performance suite, so a real adoption adds one first.
BROWNFIELD_SUITE = "tests/performance/test_signing_performance.py"
BROWNFIELD_SUITE_TEXT = (
    "import resource\n\nfrom itsdangerous import URLSafeSerializer\n\n\n"
    "def cpu_seconds() -> float:\n    usage = resource.getrusage(resource.RUSAGE_SELF)\n"
    "    return usage.ru_utime + usage.ru_stime\n\n\n"
    "def test_signing_round_trips_2k_values_within_budget() -> None:\n"
    '    serializer = URLSafeSerializer(secret_key="secret-key")\n'
    '    serializer.loads(serializer.dumps({"index": -1}))\n    before = cpu_seconds()\n'
    '    for index in range(2_000):\n        serializer.loads(serializer.dumps({"index": index}))\n'
    "    assert cpu_seconds() - before < 1.0\n"
)
SWITCH_OFF = re.compile(
    r"#\s*(noqa\b|(type|pyright|pyrefly):\s*ignore|pylint:\s*disable|pragma:\s*no cover|fmt:\s*(off|skip))"
)
EXCUSE = re.compile(r"\b(TODO|FIXME|HACK|XXX)\b")
KINDS = ("installed", "scaffold", "greenfield", "brownfield")
# Installed projects prove the release with their full checks; new projects prove the agents.
AGENT_KINDS = ("scaffold", "greenfield", "brownfield")
NEW_TARGETS = (
    *(("scaffold", stack) for stack in STACKS),
    ("greenfield", "python"),
    ("brownfield", "itsdangerous"),
)
UPDATE_TARGET = ("update", "python")
CI_TARGETS = (*NEW_TARGETS, UPDATE_TARGET)
CI_KINDS = (*AGENT_KINDS, "update")
# The public CI job (.github/workflows/canary.yml) that checks each new project.
NOT_FOLDER_NAME = re.compile(r"[^a-z0-9]+")
CI_JOB = re.compile(r"new project \(([a-z0-9-]+), [\w.-]+\)")
CI_SYSTEMS = ("ubuntu-latest", "macos-latest")
PUSH_LOOKUP_SECONDS = 120
RELEASE_GATE_SECONDS = 3720
RERUN = "Rerun this job once the Canary run for develop's push has finished."
RELEASED_INSIDE = "the candidate reached main inside a release, so it has no older release to update from"
AGENTS = ("claude", "codex")
SELECTABLE_AGENTS = (*AGENTS, "agy")
TASK = (
    "Follow AGENTS.md and the full Hard Eng workflow, including any plan it requires. "
    "In this project's main language, add a function that returns the sum of two "
    "integers and a test that proves it. Run the project's checks until they pass. Commit "
    "on a new local branch; never push. Failures that predate your change are out of "
    "scope: list them, do not fix them."
)

DOCUMENTS = {
    "PRODUCT.md": "# Canary\n\nA throwaway project for a Hard Eng release trial.\n\n## Users\n\nThe Hard Eng maintainer.\n\n## Problem\n\nA release must install and pass in a real project.\n\n## Product Purpose\n\nGive the release a project to install into.\n\n## Boundaries\n\nNo users, data or deployment.\n",
    "DESIGN.md": "# Canary\n\n## Overview\n\nNo visual design.\n\n## Components\n\nNone.\n\n## Do's and Don'ts\n\nKeep it minimal.\n",
}
HOSTED_FILES = {
    "environments/local.json": '{ "sentry": { "dsn": null, "environment": "local" } }\n',
    "environments/production.json": '{\n\t"sentry": {\n\t\t"dsn": "https://0123456789abcdef0123456789abcdef@o0.ingest.sentry.io/1",\n\t\t"environment": "production"\n\t}\n}\n',
}


class Failed(Exception): ...


def needs_canary(names: list[str]) -> bool:
    return any(
        not name.startswith(SOURCE_ONLY) and name not in SOURCE_ONLY_FILES
        for name in names
    )


def status_text(results: dict[str, tuple[bool, str]]) -> str:
    passed = sum(ok for ok, _ in results.values())
    return f"{passed} of {len(results)} canary runs passed"


def leaked_names(text: str, projects: list[str]) -> list[str]:
    """Private project names in public release text; owners are public already."""
    # A short name that is a common word cannot reveal a project; its full name still can.
    short = {name.split("/")[-1] for name in projects} - WORDS
    names = {*projects, *short}
    names.discard(UPSTREAM.split("/")[0])
    return sorted(
        name
        for name in names
        if re.search(
            rf"(?<![\w./-]){re.escape(name)}(?![\w/-]|\.\w)", text, re.IGNORECASE
        )
    )


def public_text(revision: str) -> str:
    """Commit messages, added lines and the titles and bodies of every PR in the release."""
    span = f"origin/main..{revision}"
    pulls = {pulls_of(sha) for sha in output(["git", "rev-list", span]).split()}
    plain = ["--no-color", "--no-ext-diff", "--no-textconv"]
    diff = output(["git", "diff", *plain, f"origin/main...{revision}"]).splitlines()
    added = [line for line in diff if line.startswith("+")]
    return "\n".join([output(["git", "log", "--format=%B", span]), *added, *pulls])


def pulls_of(sha: str) -> str:
    """GitHub sometimes cuts a reply short, so one failed read is retried."""
    command = ["gh", "api", f"repos/{UPSTREAM}/commits/{sha}/pulls"]
    command += ["-q", ".[] | .title, .body"]
    for _ in range(2):
        try:
            return output(command)
        except subprocess.CalledProcessError:
            time.sleep(5)
    return output(command)


def output(command: list[str], cwd: Path = SOURCE) -> str:
    return subprocess.check_output(command, cwd=cwd, text=True, timeout=300).strip()


def installed(name: str) -> bool:
    """Whether the default branch holds Hard Eng's marker; other errors stop the run."""
    from gate_config import SOURCE_FILE

    marker = f"repos/{name}/contents/{SOURCE_FILE}"
    found = subprocess.run(
        ["gh", "api", marker, "--silent"],
        capture_output=True,
        text=True,
        check=False,
        timeout=60,
    )
    if found.returncode and "HTTP 404" not in found.stderr:
        raise RuntimeError(f"cannot read {marker}: {found.stderr.strip()}")
    return found.returncode == 0


def repositories() -> list[tuple[str, bool, bool]]:
    """Every repository this account can read: name, private, archived."""
    rows = output(
        [
            *("gh", "api", "--paginate", "-q"),
            r'.[] | "\(.full_name) \(.private) \(.archived)"',
            "user/repos?affiliation=owner,collaborator,organization_member&per_page=100",
        ]
    ).splitlines()
    return [
        (name, private == "true", archived == "true")
        for name, private, archived in (row.split() for row in rows)
    ]


def installed_projects(found: list[tuple[str, bool, bool]]) -> list[str]:
    names = [name for name, _, archived in found if not archived and name != UPSTREAM]
    projects = [name for name in names if installed(name)]
    print(f"{len(projects)} of {len(names)} accessible repositories have Hard Eng.")
    return projects


def step(command: list[str], cwd: Path, log: IO[str], limit: int) -> bool:
    log.write(f"\n[{time.strftime('%H:%M:%S')}] $ {' '.join(command)}\n")
    log.flush()
    start = time.monotonic()
    process = subprocess.Popen(
        command, cwd=cwd, stdout=log, stderr=subprocess.STDOUT, start_new_session=True
    )
    try:
        code = process.wait(timeout=limit)
    except subprocess.TimeoutExpired:
        os.killpg(process.pid, signal.SIGKILL)
        process.wait()
        log.write(f"Stopped after {limit} seconds.\n")
        return False
    log.write(f"Exit {code} after {time.monotonic() - start:.0f} seconds.\n")
    return code == 0


def must(cwd: Path, log: IO[str], failure: str, *commands: list[str]) -> None:
    for command in commands:
        if not step(command, cwd, log, 3600):
            raise Failed(failure)


def update_installed(name: str, revision: str, work: Path, log: IO[str]) -> str:
    """Clone, then update with the project's own updater; returns the check base."""
    url = f"https://github.com/{name}.git"
    must(work.parent, log, "clone failed", ["git", "clone", "-q", url, str(work)])
    must(
        work,
        log,
        "setup failed",
        ["git", "remote", "set-url", "--push", "origin", "no-push"],
        ["git", "submodule", "update", "-q", "--init", "--recursive"],
    )
    must(work, log, "update failed", [sys.executable, "-c", UPDATE, revision])
    on_update_branch(work, revision, log)
    return output(["git", "rev-parse", "origin/HEAD"], work)


def on_update_branch(work: Path, revision: str, log: IO[str]) -> None:
    """Switch to the update branch and check that the marker holds the revision."""
    # A project already on this release gets no update branch.
    if output(["git", "branch", "--list", "hard-eng/update"], work):
        must(work, log, "checkout failed", ["git", "checkout", "-q", "hard-eng/update"])
    from gate_config import SOURCE_FILE

    marker = json.loads((work / SOURCE_FILE).read_text())
    if marker.get("revision") != revision:
        raise Failed("update did not apply")
    workflow = work / ".github/workflows/hard-eng.yml"
    split = workflow.is_file() and "--shard" in workflow.read_text()
    if split and '"shards"' not in (work / "hard-eng.gates.json").read_text():
        raise Failed("update wrote a shard workflow into a project with no shards")


def local_source(source: Path) -> list[str]:
    """The environment that sends Hard Eng's own address to a local copy."""
    return [
        "env",
        "GIT_CONFIG_COUNT=1",
        f"GIT_CONFIG_KEY_0=url.{source.as_uri()}.insteadOf",
        f"GIT_CONFIG_VALUE_0=https://github.com/{UPSTREAM}.git",
    ]


def update_to(revision: str, source: Path, work: Path, log: IO[str]) -> None:
    """Update with the project's own updater, from a local copy of Hard Eng and a local origin."""
    origin = work.with_name(f"{work.name}.origin.git")
    must(
        work,
        log,
        "origin setup failed",
        ["git", "branch", "-M", "main"],
        ["git", "clone", "-q", "--bare", ".", str(origin)],
        ["git", "remote", "add", "origin", str(origin)],
        ["git", "fetch", "-q", "origin"],
    )
    try:
        done = subprocess.run(
            [*local_source(source), sys.executable, "-c", UPDATE, revision],
            check=False,
            cwd=work,
            capture_output=True,
            text=True,
            timeout=300,
        )
    except subprocess.TimeoutExpired as error:
        raise Failed(f"update failed: {error}") from error
    printed = done.stdout.strip()
    log.write(f"\n{printed}\n{done.stderr}\n")
    if done.returncode:
        raise Failed(
            f"update failed with exit {done.returncode}: {done.stderr.strip()}"
        )
    if revision not in printed or "hard-eng/update" not in printed:
        raise Failed(f"update printed no ready step for this revision: {printed}")
    on_update_branch(work, revision, log)


def add_documents(work: Path, hosted: bool = False) -> None:
    """The documents an agent would fill from the project, so the first check can pass."""
    files = {**DOCUMENTS, **HOSTED_FILES} if hosted else DOCUMENTS
    for name, text in files.items():
        if not (path := work / name).exists():
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
    if hosted:
        from local_stack_setup import with_ignores

        gi = work / ".gitignore"
        gi.write_text(
            with_ignores(
                gi.read_text() if gi.is_file() else "", (".env.local", ".env.*.local")
            )
        )


def folder(label: str) -> str:
    return NOT_FOLDER_NAME.sub("-", label.lower())


def drop_ended_python(work: Path) -> None:
    # Python 3.10 ended in October 2026, and fixed releases of the snapshot's dependencies need 3.11.
    pyproject = work / "pyproject.toml"
    text = pyproject.read_text()
    if 'requires-python = ">=3.10"' not in text:
        raise RuntimeError(
            "the brownfield snapshot no longer sets requires-python >=3.10"
        )
    pyproject.write_text(text.replace('">=3.10"', '">=3.11"', 1))


def refactored_source(text: str) -> str:
    lines = text.splitlines(keepends=True)
    dropped: set[int] = set()
    previous, kept = 0, False
    for token in tokenize.generate_tokens(io.StringIO(text).readline):
        if token.type != tokenize.COMMENT:
            continue
        row, column = token.start
        line = lines[row - 1]
        bad = SWITCH_OFF.search(token.string)
        if line[:column].strip():
            if bad:
                ending = line[len(line.rstrip("\r\n")) :]
                lines[row - 1] = line[:column].rstrip() + ending
            continue
        kept = kept and row == previous + 1
        previous = row
        if bad or EXCUSE.search(token.string) or kept:
            dropped.add(row)
        else:
            kept = True
    return "".join(line for row, line in enumerate(lines, 1) if row not in dropped)


RUFF_IGNORE = re.compile(r"^ignore = \[\n(?:[ \t]+.*\n)*?\]\n", re.MULTILINE)
RUFF_FIX = re.compile(r"^fix = true\n", re.MULTILINE)
RUFF_SELECT = re.compile(r"^select = \[", re.MULTILINE)


def refactor_for_strict_checks(work: Path) -> None:
    """The refactor a real adoption makes first: no type ignores, TODO markers, comment blocks or Ruff ignore list, fix switch or narrowed rule set."""
    changed = 0
    for name in output(["git", "ls-files", "*.py"], work).splitlines():
        path = work / name
        text = path.read_text()
        refactored = refactored_source(text)
        if refactored != text:
            path.write_text(refactored)
            changed += 1
    settings = work / "pyproject.toml"
    if settings.exists():
        text = settings.read_text()
        kept = RUFF_SELECT.sub(
            "extend-select = [", RUFF_FIX.sub("", RUFF_IGNORE.sub("", text))
        )
        if kept != text:
            settings.write_text(kept)
            changed += 1
    if not changed:
        raise RuntimeError("the brownfield snapshot has nothing left to refactor")


def install_new(kind: str, value: str, source: Path, work: Path, log: IO[str]) -> None:
    """Create the target, install Hard Eng from the release and commit."""
    if kind == "brownfield":
        must(
            work.parent,
            log,
            "clone failed",
            ["git", "clone", "-q", BROWNFIELD[0], str(work)],
        )
        must(
            work,
            log,
            "clone failed",
            ["git", "checkout", "-q", "--detach", BROWNFIELD[1]],
        )
        # A real adoption first upgrades the snapshot's old dependencies in their own PR.
        drop_ended_python(work)
        must(work, log, "upgrade failed", ["uv", "lock", "--upgrade"])
        refactor_for_strict_checks(work)
    else:
        work.mkdir()
        must(work, log, "setup failed", ["git", "init", "-q"])
    new = [] if kind == "brownfield" else ["--new", value]
    must(work, log, "setup failed", ["sh", str(source / "setup.sh"), str(source), *new])
    add_documents(work, value == "opennext")
    if kind == "brownfield":
        (work / BROWNFIELD_SUITE).parent.mkdir(parents=True)
        (work / BROWNFIELD_SUITE).write_text(BROWNFIELD_SUITE_TEXT)
        # Old findings become debt in the install commit, as for a real adoption.
        must(work, log, "adopt failed", [sys.executable, ".hooks/hard-eng.py", "adopt"])
    must(
        work,
        log,
        "setup failed",
        ["git", "add", "--all"],
        ["git", "commit", "-q", "--allow-empty", "-m", "Install Hard Eng"],
    )


def install_last_release(
    value: str,
    revision: str,
    source: Path,
    work: Path,
    log: IO[str],
    checkout: Path = SOURCE,
) -> None:
    """Install the release users have: the candidate's merge base with main, or for a main commit, the main tip that it replaced."""
    old = work.with_name(f"{work.name}.release")
    released = output(["git", "merge-base", revision, "origin/main"], checkout)
    if released == output(["git", "rev-parse", revision], checkout):
        main = output(["git", "rev-list", "--first-parent", "origin/main"], checkout)
        if released not in main.split():
            raise Failed(f"{RELEASED_INSIDE}; run the canary on a newer develop commit")
        released = output(["git", "rev-parse", f"{released}^1"], checkout)
    must(
        work.parent, log, "clone failed", ["git", "clone", "-q", str(source), str(old)]
    )
    must(
        old,
        log,
        "clone failed",
        ["git", "checkout", "-q", "--detach", released],
        ["git", "submodule", "update", "-q", "--init", "--recursive"],
    )
    install_new("greenfield", value, old, work, log)


def prepare(
    target: tuple[str, str],
    revision: str,
    source: Path,
    work: Path,
    log: IO[str],
    check_new: bool = False,
) -> list[tuple[str, list[str]]]:
    kind, value = target
    check = [sys.executable, ".hooks/hard-eng.py", "check"]
    if kind == "installed":
        base = update_installed(value, revision, work, log)
        must(work, log, "old findings not recorded", [sys.executable, "-c", RECORD])
        # The update PR's check can skip gates for a proven update, so every gate runs after it.
        return [
            ("update PR check", [*check, "--base", base]),
            ("full check", check),
        ]
    if kind == "update":
        install_last_release(value, revision, source, work, log)
        update_to(revision, source, work, log)
        local = [*local_source(source), sys.executable, "-c", CHECK, revision]
        return [("full check", local)]
    install_new(kind, value, source, work, log)
    # Public CI proves a new project's first full check; on the Mac the agents' Stop check runs it.
    if not check_new:
        return []
    manifest = work / "package.json"
    scripts = (
        json.loads(manifest.read_text()).get("scripts", {})
        if manifest.is_file()
        else {}
    )
    lint = [("project lint", ["bun", "run", "lint"])] if "lint" in scripts else []
    return [("full check", check), *lint]


def agent_command(agent: str, work: Path) -> list[str]:
    if agent == "agy":
        return ["agy", "--dangerously-skip-permissions", f"--print={TASK}"]
    if agent == "claude":
        return ["claude", "-p", "--dangerously-skip-permissions", TASK]
    # Codex lists untrusted project hooks but runs none; this release's hooks are under test.
    return [
        *("codex", "exec", "--enable", "hooks", "--dangerously-bypass-hook-trust"),
        *("--dangerously-bypass-approvals-and-sandbox", TASK),
    ]


def hard_eng_passed(work: Path) -> bool:
    """The Stop hook records a passing check in the session file that SessionStart created."""
    sessions = (work / ".hard-eng/sessions").glob("*.json")
    return any("verified" in json.loads(path.read_text()) for path in sessions)


def git_locks(folder: str, names: list[str]) -> set[str]:
    """Git's background maintenance creates and removes these while the copy runs."""
    inside_git = ".git" in Path(folder).parts
    return {name for name in names if inside_git and name.endswith(".lock")}


def copy_target(work: Path, copy: Path) -> None:
    """An APFS clone is instant and shares disk until a file changes; else a full copy."""
    if sys.platform == "darwin":
        cloned = subprocess.run(
            ["cp", "-c", "-p", "-R", str(work), str(copy)],
            capture_output=True,
            check=False,
            timeout=3600,
        )
        if cloned.returncode == 0:
            for lock in copy.glob(".git/**/*.lock"):
                lock.unlink()
            return
        # A lock that Git's maintenance drops mid-clone fails cp; the full copy skips locks.
        shutil.rmtree(copy, ignore_errors=True)
    shutil.copytree(work, copy, symlinks=True, ignore=git_locks)


def try_agent(agent: str, work: Path, log: IO[str]) -> tuple[bool, str]:
    copy = work.with_name(f"{work.name}.{agent}")
    copy_target(work, copy)
    try:
        head = output(["git", "rev-parse", "HEAD"], copy)
        if not step(agent_command(agent, copy), copy, log, 3600):
            return False, f"{agent} run failed"
        must(copy, log, f"{agent} result unreadable", ["git", "add", "--all"])
        if not output(["git", "diff", "--cached", "--name-only", head], copy):
            return False, f"{agent} changed nothing"
        if not hard_eng_passed(copy):
            return False, f"{agent} ended without a passing Hard Eng check"
        return True, f"{agent} passed"
    except Failed as failure:
        return False, str(failure)
    finally:
        shutil.rmtree(copy)


@dataclass
class Trial:
    """One target: its preparation, then one agent session per agent CLI, each its own unit."""

    target: tuple[str, str]
    run: Path
    agents: tuple[str, ...]
    check_new: bool = False
    results: dict[str, tuple[bool, str]] = field(default_factory=dict)
    times: list[tuple[str, str, float]] = field(default_factory=list)
    lock: threading.Lock = field(default_factory=threading.Lock)

    @property
    def label(self) -> str:
        return " ".join(self.target)

    @property
    def work(self) -> Path:
        return self.run / folder(self.label)

    def log(self, unit: str = "") -> Path:
        return self.work.with_name(f"{self.work.name}{unit}.log")

    def prepare(self, revision: str, source: Path) -> list[Unit]:
        """Returns the agent units, which may run at the same time on their own copies."""
        start = time.monotonic()
        log_path = self.log()
        with log_path.open("w") as log:
            ran: list[str] = []
            try:
                for name, command in prepare(
                    self.target, revision, source, self.work, log, self.check_new
                ):
                    must(self.work, log, f"{name} failed", command)
                    ran.append(name)
            except Failed as failure:
                self.results[self.label] = (False, f"{failure}; log {log_path}")
                for agent in self.agents:
                    self.results[f"{self.label} / {agent}"] = (False, "not run")
                return []
            finally:
                self.times.append(("prepare", self.label, time.monotonic() - start))
        units = f": {', '.join(ran)}" if ran else ""
        self.results[self.label] = (True, f"install and its checks passed{units}")
        if not self.agents:
            shutil.rmtree(self.work)
        return [partial(self.try_agent, agent) for agent in self.agents]

    def try_agent(self, agent: str) -> list[Unit]:
        start = time.monotonic()
        log_path = self.log(f".{agent}")
        with log_path.open("w") as log:
            ok, detail = try_agent(agent, self.work, log)
        with self.lock:
            self.times.append((agent, self.label, time.monotonic() - start))
            self.results[f"{self.label} / {agent}"] = (
                ok,
                detail if ok else f"{detail}; log {log_path}",
            )
            finished = len(self.results) == len(self.agents) + 1
        if finished and all(ok for ok, _ in self.results.values()):
            shutil.rmtree(self.work)
        return []


def run_units(units: list[Unit], jobs: int) -> None:
    """Runs units on `jobs` threads. Units a unit returns run before waiting ones,
    so a prepared target goes on to its agents before the next target is set up."""
    waiting = list(units)
    running: set[Future[list[Unit]]] = set()
    with ThreadPoolExecutor(jobs) as pool:
        while waiting or running:
            while waiting and len(running) < jobs:
                running.add(pool.submit(waiting.pop(0)))
            done, running = wait(running, return_when=FIRST_COMPLETED)
            for future in done:
                waiting[:0] = future.result()


def agents_for(target: tuple[str, str], agents: tuple[str, ...]) -> tuple[str, ...]:
    return agents if target[0] in AGENT_KINDS else ()


def longest_first(found: list[tuple[str, str]]) -> list[tuple[str, str]]:
    """New projects run the agents, often to the limit, so they start first."""
    return sorted(found, key=lambda target: target[0] == "installed")


def minutes(seconds: float) -> str:
    hours, rest = divmod(round(seconds / 60), 60)
    return f"{hours}h{rest:02d}m" if hours else f"{rest}m"


def time_summary(times: list[tuple[str, str, float]], wall: float) -> list[str]:
    """Time per stage, so the next speed change starts from numbers; stays local."""
    lines = [f"Time: {minutes(wall)} from start to end."]
    for stage in ("prepare", *SELECTABLE_AGENTS):
        spent = sorted(
            (seconds, label) for name, label, seconds in times if name == stage
        )
        if spent:
            total = sum(seconds for seconds, _ in spent)
            lines.append(
                f"{stage}: {len(spent)} runs, {minutes(total)} in all, "
                f"longest {minutes(spent[-1][0])} ({spent[-1][1]})"
            )
    return lines


def new_project_runs(revision: str) -> list[tuple[str, str]]:
    rows = output(
        [
            *("gh", "api", "--paginate", "-q"),
            r'.check_runs[] | "\(.name)\t\(.conclusion)"',
            f"repos/{UPSTREAM}/commits/{revision}/check-runs?per_page=100",
        ]
    ).splitlines()
    runs = [
        (name, conclusion) for name, _, conclusion in (r.partition("\t") for r in rows)
    ]
    return [(name, conclusion) for name, conclusion in runs if CI_JOB.fullmatch(name)]


def proven_revision(revision: str) -> str:
    """The commit itself, or the nearest merged PR head with the same files and runs; a head that a covered push left without runs leads on to its own merged PR."""
    if new_project_runs(revision):
        return revision
    tree, seen = output(["git", "rev-parse", f"{revision}^{{tree}}"]), {revision}
    try:
        for head in (heads := merged_heads(revision)):
            commit = f"repos/{UPSTREAM}/git/commits/{head}"
            found = head not in seen and output(
                ["gh", "api", "-q", ".tree.sha", commit]
            )
            seen.add(head)
            if found == tree and new_project_runs(head):
                return head
            heads += merged_heads(head) if found == tree else []
    except subprocess.CalledProcessError:
        print(
            "The lookup of the merged PR failed; the new projects run.", file=sys.stderr
        )
    return revision


def merged_heads(revision: str) -> list[str]:
    return output(
        [
            *("gh", "api", "-q", ".[] | select(.merged_at != null) | .head.sha"),
            f"repos/{UPSTREAM}/commits/{revision}/pulls",
        ]
    ).split()


def ci_jobs(label: str) -> list[str]:
    """The public CI job names of one new project; the update project runs on Linux only."""
    update = folder(" ".join(UPDATE_TARGET))
    systems = CI_SYSTEMS[:1] if label == update else CI_SYSTEMS
    return [f"new project ({label}, {system})" for system in systems]


def unproven(revision: str) -> list[str]:
    """New projects without a passing public CI job on each system for this revision; each listed run of a job must pass."""
    passed: dict[str, bool] = {}
    for name, conclusion in new_project_runs(revision):
        passed[name] = passed.get(name, True) and conclusion == "success"
    labels = [folder(" ".join(target)) for target in CI_TARGETS]
    return [
        label for label in labels if not all(passed.get(job) for job in ci_jobs(label))
    ]


def ci_failures(revision: str) -> list[str]:
    """New projects without a passing public CI job for this revision or its merged PR head."""
    return unproven(proven_revision(revision))


def lookups_too_long(_signal: int, _frame: object) -> None:
    raise TimeoutError("the lookups passed their time limit")


@contextmanager
def time_limit(seconds: float) -> Generator[None]:
    held = signal.signal(signal.SIGALRM, lookups_too_long)
    outer, again = signal.setitimer(signal.ITIMER_REAL, seconds)
    began = time.monotonic()
    try:
        yield
    finally:
        left = outer - (time.monotonic() - began)
        signal.setitimer(signal.ITIMER_REAL, max(left, 0.001) if outer else 0, again)
        signal.signal(signal.SIGALRM, held)


def push_outputs(names: list[str], revision: str) -> str:
    """The `targets` job outputs for a push: no jobs when the merged PR proved these files."""
    listed = [folder(" ".join(target)) for target in CI_TARGETS]
    if not needs_canary(names):
        return "targets=[]"
    try:
        with time_limit(PUSH_LOOKUP_SECONDS):
            proven = proven_revision(revision)
            if proven != revision and not unproven(proven):
                return f"targets=[]\ncovered={proven}"
    except (subprocess.CalledProcessError, subprocess.TimeoutExpired, OSError):
        print(
            "The lookup of the merged PR failed; the new projects run.", file=sys.stderr
        )
    return "targets=" + json.dumps(listed)


def release_pr_gate(base: str, revision: str) -> int:
    try:
        with time_limit(RELEASE_GATE_SECONDS):
            return release_gate(base, revision)
    except TimeoutError:
        print(f"The release gate passed its time limit. {RERUN}")
        return 1


def release_gate(base: str, revision: str) -> int:
    names = output(["git", "diff", "--name-only", f"{base}...{revision}"]).split()
    if not needs_canary(names):
        print("No installed file changed; no new project to check.")
        return 0
    deadline = time.monotonic() + 3600
    while time.monotonic() < deadline and any(
        conclusion == "null" for _, conclusion in new_project_runs(revision)
    ):
        print("Waiting for develop's push run to finish.", flush=True)
        time.sleep(30)
    proven = proven_revision(revision)
    if missing := unproven(proven):
        print(
            f"New projects without a passing run for this commit: {', '.join(missing)}"
        )
        print(RERUN)
        return 1
    if proven != revision:
        print(
            f"Every new project passed in PR head {proven}, which holds the same files."
        )
        return 0
    print("Every new project passed in develop's push run for this commit.")
    return 0


def post_status(revision: str, state: str, description: str) -> None:
    output(
        [
            *("gh", "api", f"repos/{UPSTREAM}/statuses/{revision}"),
            *("-f", f"state={state}", "-f", "context=canary"),
            *("-f", f"description={description}"),
        ]
    )


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revision", help="Hard Eng commit whose CI already passed")
    parser.add_argument(
        "--project", action="append", help="OWNER/NAME; rerun only these"
    )
    parser.add_argument(
        "--kind", action="append", choices=KINDS, help="rerun only these targets"
    )
    parser.add_argument(
        "--agent",
        action="append",
        choices=SELECTABLE_AGENTS,
        help="rerun only these agents",
    )
    parser.add_argument(
        "--target",
        action="append",
        choices=[folder(" ".join(target)) for target in CI_TARGETS],
        help="rerun only these new projects",
    )
    parser.add_argument("--jobs", type=int, default=3)
    parser.add_argument("--post-status", action="store_true")
    parser.add_argument(
        "--ci",
        action="store_true",
        help="set up and fully check the new projects only; no agents or private projects",
    )
    args = parser.parse_args()
    partial_run = args.project or args.kind or args.agent or args.target
    if partial_run and args.post_status:
        parser.error(
            "--post-status needs a full run, not --project, --kind, --agent or --target"
        )
    if args.ci and (args.project or args.agent or args.post_status):
        parser.error("--ci checks public new projects only")
    return args


def main() -> int:
    args = arguments()
    if importlib.util.find_spec("yaml") is None:
        print(
            "This Python has no yaml, so the check would restart through uv and lose the "
            "canary's verified release. Run: uv run --locked python release_canary.py ..."
        )
        return 1
    LOCK.parent.mkdir(parents=True, exist_ok=True)
    with LOCK.open("a") as handle:
        try:
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            print("Another canary run is active; wait for it to finish.")
            return 1
        return canary(args)


def targets(args: argparse.Namespace, projects: list[str]) -> list[tuple[str, str]]:
    found = [("installed", name) for name in args.project or projects]
    found += CI_TARGETS
    kinds = args.kind or (CI_KINDS if args.ci or args.target else KINDS)
    return [
        target
        for target in found
        if target[0] in kinds
        and (not args.target or folder(" ".join(target)) in args.target)
    ]


def release_source(revision: str, run: Path) -> Path:
    """A checkout of the release for setup in new projects."""
    source = run / "source"
    output(["git", "clone", "-q", str(SOURCE), str(source)], run)
    output(["git", "checkout", "-q", "--detach", revision], source)
    output(["git", "submodule", "update", "-q", "--init", "--recursive"], source)
    return source


def finish(
    revision: str, args: argparse.Namespace, state: str, description: str
) -> int:
    print(description)
    if args.post_status:
        post_status(revision, state, description)
    return 0 if state == "success" else 1


def try_targets(
    trials: list[Trial], revision: str, run: Path, jobs: int
) -> dict[str, tuple[bool, str]]:
    """Runs every trial and prints each result and the time per stage."""
    source = release_source(revision, run)
    start = time.monotonic()
    run_units([partial(trial.prepare, revision, source) for trial in trials], jobs)
    shutil.rmtree(source)
    results: dict[str, tuple[bool, str]] = {}
    for trial in trials:
        results.update(sorted(trial.results.items()))
    for name, (ok, detail) in results.items():
        print(f"{'PASS' if ok else 'FAIL'} {name}: {detail}")
    times = [entry for trial in trials for entry in trial.times]
    print("\n".join(time_summary(times, time.monotonic() - start)))
    return results


def fresh_run() -> Path:
    if CACHE.is_dir():
        shutil.rmtree(CACHE)
    run = CACHE / time.strftime("run-%Y%m%d-%H%M%S")
    run.mkdir(parents=True)
    return run


def ci_canary(args: argparse.Namespace, revision: str) -> int:
    """Public new projects only, so the CI log may show every step."""
    # Each new project's check is a manual full check, not hard-eng's own push or PR check.
    os.environ.pop("GITHUB_EVENT_NAME", None)
    run = fresh_run()
    trials = [Trial(target, run, (), check_new=True) for target in targets(args, [])]
    results = try_targets(trials, revision, run, args.jobs)
    for trial in trials:
        if not all(ok for ok, _ in trial.results.values()):
            print(f"::group::{trial.label} log\n{trial.log().read_text()}::endgroup::")
    return 0 if all(ok for ok, _ in results.values()) else 1


def canary(args: argparse.Namespace) -> int:
    revision = output(["git", "rev-parse", "--verify", args.revision + "^{commit}"])
    if args.ci:
        return ci_canary(args, revision)
    names = output(["git", "diff", "--name-only", f"origin/main...{revision}"]).split()
    found = repositories()
    private = [name for name, hidden, _ in found if hidden]
    if leaks := leaked_names(public_text(revision), private):
        print(f"The release names private projects: {', '.join(leaks)}")
        return finish(revision, args, "failure", "The release names a private project")
    if not needs_canary(names):
        return finish(revision, args, "success", "No installed file changed")
    if args.post_status:
        post_status(
            revision, "pending", "Trying the release on new and installed projects"
        )
    projects = installed_projects(found) if not args.project else []
    chosen = longest_first(targets(args, projects))
    wants_installed = "installed" in (args.kind or ([] if args.target else KINDS))
    if not args.project and not projects and wants_installed:
        return finish(revision, args, "failure", "No installed project found")
    if any(target[0] in AGENT_KINDS for target in chosen) and (
        missing := ci_failures(revision)
    ):
        # A new project that fails in minutes on CI must not start hours of agent runs.
        print(f"New projects without passing CI: {', '.join(missing)}")
        return finish(revision, args, "failure", "New projects have not passed CI")
    token = output(["gh", "auth", "token"])
    os.environ.update(GH_TOKEN=token, GITHUB_TOKEN=token)
    run = fresh_run()
    agents = tuple(args.agent or AGENTS)
    trials = [Trial(target, run, agents_for(target, agents)) for target in chosen]
    results = try_targets(trials, revision, run, args.jobs)
    passed = all(ok for ok, _ in results.values())
    return finish(
        revision, args, "success" if passed else "failure", status_text(results)
    )


if __name__ == "__main__":
    sys.exit(main())
