"""Starts the runs: resumes, keeps under the cap and never mixes two set-ups in one work folder."""

from __future__ import annotations

import contextlib
import fcntl
import hashlib
import json
import os
import shutil
import subprocess
import time
import uuid
from collections.abc import Iterator
from concurrent.futures import FIRST_COMPLETED, ThreadPoolExecutor, wait
from pathlib import Path
from typing import Any

import base
import estimate
import execute
import sandbox
from arms import ARMS, Install
from grading import Project
from tasks import Task

INVALID_IN_A_ROW = 3
# A run gets at most this many times what a run may cost, so that one that hangs does not hold the whole cap.
TIMES = 4
A_DAY = 24 * 60 * 60
# An agent that starts below one of these reads its rules, so an arm would hold more than its own text.
OF_A_PROJECT = (".git", "CLAUDE.md", "AGENTS.md")


class Refused(Exception):
    pass


def write_json(path: Path, value: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    part = path.with_suffix(".part")
    part.write_text(json.dumps(value, indent=1) + "\n", encoding="utf-8")
    os.replace(part, path)


def read_json(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}


class Ledger:
    """One line when a run begins and one when it ends, so that no spend is forgotten."""

    def __init__(self, path: Path) -> None:
        self.path = path
        self.starts: dict[str, str] = {}
        self.runs: dict[str, str] = {}
        self.budgets: dict[str, float] = {}
        self.costs: dict[str, float | None] = {}
        for line in path.read_text(encoding="utf-8").splitlines() if path.exists() else []:
            entry = json.loads(line)
            if entry["event"] == "start":
                self._began(entry)
            else:
                self._ended(entry)

    def _began(self, entry: dict) -> None:
        self.starts[entry["attempt"]] = entry["arm"]
        self.runs[entry["attempt"]] = entry["run"]
        self.budgets[entry["attempt"]] = entry.get("budget") or 0.0

    def _ended(self, entry: dict) -> None:
        self.costs[entry["attempt"]] = entry["cost"]

    def add(self, entry: dict) -> None:
        with self.path.open("a", encoding="utf-8") as file:
            file.write(json.dumps(entry) + "\n")
            file.flush()
            os.fsync(file.fileno())

    def begin(self, attempt: str, run: str, arm: str, budget: float) -> None:
        entry = {"event": "start", "attempt": attempt, "run": run, "arm": arm, "budget": budget}
        self.add(entry)
        self._began(entry)

    def end(self, attempt: str, cost: float | None) -> None:
        entry = {"event": "end", "attempt": attempt, "cost": cost}
        self.add(entry)
        self._ended(entry)

    def lost(self) -> list[str]:
        """Attempts that began and never ended: their runner was killed."""
        return [attempt for attempt in self.starts if attempt not in self.costs]

    def unknown(self, running: set[str]) -> list[str]:
        return [attempt for attempt in self.starts if attempt not in running and self.costs.get(attempt) is None]

    def bound(self, arm: str) -> float:
        """What a run may cost: the largest one so far, and never less than the estimate."""
        known = [cost for cost in self.costs.values() if cost is not None]
        return max([estimate.run_cost(arm), *known])

    def spent(self, running: set[str]) -> float:
        """A run that ended with no known cost or was lost may have used its whole budget, so it counts as that."""
        ended = [attempt for attempt in self.starts if attempt not in running]
        return sum(self.budgets[attempt] if (cost := self.costs.get(attempt)) is None else cost for attempt in ended)

    def budget(self, arm: str, running: set[str], slots: int, cap: float) -> float:
        """An equal part of the rest for each free place, up to the ceiling of a run.

        What running agents may still use is not in the rest. Fewer places are filled when the rest is too small for all, and 0 says that no run fits.
        """
        left = cap - self.spent(running) - sum(self.budgets[attempt] for attempt in running)
        bound = self.bound(arm)
        places = min(slots, int(left / bound + 1e-9))
        # A budget goes to the agent in whole cents, so it is rounded down.
        return int(min(left / places, TIMES * bound) * 100 + 1e-6) / 100 if places > 0 else 0.0


@contextlib.contextmanager
def alone(work: Path) -> Iterator[None]:
    """One command at a time builds or uses a work folder."""
    work.mkdir(parents=True, exist_ok=True)
    with (work / "lock").open("w") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise Refused("another start, prepare or starts holds this work folder") from None
        yield


def _shared_tools_changed(work: Path, name: str, shared: str) -> str:
    """Why no other run can use the tools of an arm, else nothing."""
    if execute.shared_digest(work / "base" / name / "place") == shared:
        return ""
    return f"a run changed the shared tools of the arm {name}, so no other run can use them; use a new work folder"


def outside_a_project(work: Path) -> None:
    for folder in (work, *work.parents):
        for name in OF_A_PROJECT:
            if (folder / name).exists():
                raise Refused(f"the work folder is below {folder}, which holds {name}: an agent would read more than its arm")


def build_bases(work: Path, names: list[str], bun: Path, program: Path | None, source: Path | None) -> dict[str, dict]:
    """Makes the base project of each arm once and says what each is made of."""
    outside_a_project(work)
    made = {}
    for name in names:
        arm = ARMS[name]
        given = {"program": program, "source": source}.get(arm.needs)
        if arm.needs and (given is None or not given.exists()):
            option = {"program": "--rebuild-program", "source": "--released-source"}[arm.needs]
            raise Refused(f"the arm {name} needs {option}")
        try:
            wanted = {"arm": name, "identity": arm.identity(program, source), "made_of": arm.made_of(program, source), "measured": measured(bun)}
        except RuntimeError as why:
            raise Refused(str(why)) from None
        folder = work / "base" / name
        built = read_json(folder / "base.json")
        if built and built["identity"] != wanted["identity"]:
            raise Refused(f"the arm {name} changed since this work folder was made; use a new work folder")
        if built and built.get("measured") != wanted["measured"]:
            raise Refused(f"the runner, the tasks, the fixture or Bun changed since the arm {name} was prepared; use a new work folder")
        if not built:
            print(f"prepare {name}", flush=True)
            _build(folder, arm, bun, program, source)
        elif arm.guard and time.time() - built["guarded"] > A_DAY:
            print(f"check the base of {name} again: a check that asks for fresh packages may refuse an old one", flush=True)
            if why := _shared_tools_changed(work, name, built["shared"]):
                raise Refused(why)
            _guard(folder, arm, _environment(folder, arm, bun), bun)
        else:
            made[name] = built
            continue
        made[name] = {**wanted, "guarded": time.time(), "shared": execute.shared_digest(folder / "place")}
        write_json(folder / "base.json", made[name])
    return made


def _environment(folder: Path, arm, bun: Path) -> dict[str, str]:
    place = folder / "place"
    # An install step must never start a model.
    stubs = sandbox.refusing(folder / "stubs", folder / "refused.log")
    return sandbox.clean_env(
        place / "home",
        [stubs, place / "bin", bun.parent],
        ("HTTP_PROXY", "HTTPS_PROXY", "NO_PROXY", "http_proxy", "https_proxy", "no_proxy", "SSL_CERT_FILE"),
        dict(arm.env),
    )


def _build(folder: Path, arm, bun: Path, program: Path | None, source: Path | None) -> None:
    shutil.rmtree(folder, ignore_errors=True)
    place = folder / "place"
    bin = place / "bin"
    bin.mkdir(parents=True)
    env = _environment(folder, arm, bun)
    root = place / "project"
    base.workspace(root, env, bun)
    install = Install(Project(root, env, bun), place / "origin.git", bin, program, source)
    if arm.install:
        arm.install(install)
    if arm.text:
        shutil.copytree(arm.text, root, dirs_exist_ok=True)
        install.project.commit("Add the text")
    _one_commit(install.project)
    install.publish()
    _guard(folder, arm, env, bun)


def _one_commit(project: Project) -> None:
    """The words of an install step name its arm, and the agent can read the history."""
    first = project.git("rev-list", "--max-parents=0", "HEAD").strip()
    project.git("reset", "-q", "--soft", first)
    if project.git("status", "--porcelain").strip():
        project.commit("Set up the project")


TRIAL = '\ntest("the base project passes", () => {\n  expect(1).toBe(1);\n});\n'


def _guard(folder: Path, arm, env: dict[str, str], bun: Path) -> None:
    """The untouched base passes the arm's own check, or every end state would be refused for an old fault.

    The run of the check also fills the tool folders that every run then shares.
    """
    if not arm.guard:
        return
    trial = folder / "trial"
    shutil.rmtree(trial, ignore_errors=True)
    sandbox.copy_tree(folder / "place" / "project", trial)
    project = Project(trial, env, bun)
    project.git("checkout", "-q", "-b", "trial")
    # One changed file, in the package the others depend on: a larger change would ask for a plan.
    file = sorted(trial.glob("packages/shared/src/*.test.ts"))[0]
    file.write_text(file.read_text(encoding="utf-8") + TRIAL, encoding="utf-8")
    project.commit("Try the base")
    for argv in arm.guard:
        done = sandbox.run(list(argv), trial, env, 1800)
        if done.code or done.timed_out:
            said = (done.out + done.err)[-2000:]
            raise Refused(f"the base project of the arm {arm.name} does not pass its own check ({' '.join(argv)}):\n{said}")
    shutil.rmtree(trial)
    _forget_the_trial(folder / "place" / "home")


def _forget_the_trial(home: Path) -> None:
    """Records and temporary files of the trial must not reach a run; the tools stay."""
    for parent in (home / ".local/share/hard-eng", home / "tmp"):
        for one in parent.iterdir() if parent.is_dir() else []:
            if one.name not in ("tools", "hard-eng-tools"):
                shutil.rmtree(one) if one.is_dir() and not one.is_symlink() else one.unlink()


def agent_version(agent: dict) -> str:
    argv = agent.get("version_argv") or []
    if not argv:
        return ""
    done = subprocess.run(argv, capture_output=True, text=True, timeout=60, check=False)
    if done.returncode:
        raise Refused(f"{' '.join(argv)} failed: {done.stderr.strip()[-300:]}")
    return done.stdout.strip()


# They print and plan. No result comes from them.
NOT_MEASURED = ("report.py", "estimate.py", "run.py")


def measured(bun: Path) -> str:
    """What a run is asked, how it runs and how it is graded. One work folder never mixes two of these."""
    here = Path(__file__).resolve().parent
    files = [file for file in here.glob("*.py") if file.name not in NOT_MEASURED]
    files += [*here.glob("tasks/*.py"), *here.glob("graders/*")]
    files += [file for file in base.FIXTURE.rglob("*") if "node_modules" not in file.relative_to(base.FIXTURE).parts]
    digest = hashlib.sha256()
    for file in sorted(file for file in files if file.is_file()):
        digest.update(str(file.relative_to(base.REPOSITORY)).encode() + hashlib.sha256(file.read_bytes()).digest())
    with bun.open("rb") as program:
        digest.update(hashlib.file_digest(program, "sha256").digest())
    return digest.hexdigest()


def _meta(
    work: Path,
    agent: dict[str, Any],
    version: str,
    arms: dict[str, dict[str, Any]],
    bun: Path,
    tasks: list[Task],
    reps: int,
    pilot: bool,
) -> None:
    meta = read_json(work / "meta.json")
    shape = {name: agent.get(name) for name in ("model", "argv", "env", "pass_env", "timeout_seconds")}
    if meta and (meta["agent"] != shape or meta["agent_version"] != version):
        raise Refused("the agent command, its model or its version changed; use a new work folder")
    made_with = measured(bun)
    if meta and meta["measured"] != made_with:
        raise Refused("the runner, the tasks, the fixture or Bun changed since this work folder was made; use a new work folder")
    planned = meta.get("reps_of", {})
    write_json(
        work / "meta.json",
        {
            "agent": shape,
            "agent_version": version,
            "measured": made_with,
            "arms": {
                **meta.get("arms", {}),
                **{name: one["identity"] for name, one in arms.items()},
            },
            "made_of": {
                **meta.get("made_of", {}),
                **{name: one["made_of"] for name, one in arms.items()},
            },
            "reps": max(reps, meta.get("reps", 0)),
            "reps_of": {
                **planned,
                **{task.id: max(reps, planned.get(task.id, 0)) for task in tasks},
            },
            "pilot": pilot and meta.get("pilot", True),
        },
    )


def start(work: Path, *, agent: dict, arms: list[str], tasks: list, reps: int, pilot: bool, cap: float, jobs: int,
          bun: Path, program: Path | None, source: Path | None, redo_invalid: bool) -> int:
    with alone(work):
        version = agent_version(agent)
        made = build_bases(work, arms, bun, program, source)
        _meta(work, agent, version, made, bun, tasks, reps, pilot)
        shared = {name: one["shared"] for name, one in made.items()}
        return _run_all(work, agent, version, arms, tasks, reps, cap, jobs, bun, redo_invalid, shared)


def _finished(work: Path, task: str, arm: str, rep: int, redo_invalid: bool) -> bool:
    record = read_json(work / "runs" / execute.run_id(task, arm, rep) / "result.json")
    return bool(record) and (record["valid"] or not redo_invalid)


def _run_all(work, agent, version, arms, tasks, reps, cap, jobs, bun, redo_invalid, shared) -> int:
    ledger = Ledger(work / "ledger.jsonl")
    for attempt in ledger.lost():
        sandbox.end_marked(attempt)
    queue = [
        (task, arm, rep)
        for rep in range(1, reps + 1)
        for task in tasks
        for arm in arms
        if not _finished(work, task.id, arm, rep, redo_invalid)
    ]
    total, count, invalid, halted = len(queue), 0, 0, ""
    print(f"{total} runs to do, spent so far ${ledger.spent(set()):.2f} of ${cap:.2f}", flush=True)
    running: dict = {}
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        while True:
            while queue and len(running) < jobs and invalid < INVALID_IN_A_ROW and not halted:
                task, arm, rep = queue[0]
                attempts = {attempt for attempt, _ in running.values()}
                budget = ledger.budget(arm, attempts, min(jobs - len(running), len(queue)), cap)
                if not budget:
                    break
                if halted := _shared_tools_changed(work, arm, shared[arm]):
                    break
                queue.pop(0)
                attempt = uuid.uuid4().hex
                spec = execute.Spec(work, task, ARMS[arm], rep, attempt, agent, version, bun, budget)
                ledger.begin(attempt, spec.folder.name, arm, budget)
                running[pool.submit(execute.one_run, spec)] = (attempt, spec)
            if not running:
                break
            done, _ = wait(running, return_when=FIRST_COMPLETED)
            for future in done:
                attempt, spec = running.pop(future)
                record = future.result()
                write_json(spec.folder / "result.json", record)
                ledger.end(attempt, record["cost_usd"])
                count += 1
                invalid = 0 if record["valid"] else invalid + 1
                _progress(count, total, spec, record, ledger.spent({one for one, _ in running.values()}))
    for arm in arms if count else []:
        halted = halted or _shared_tools_changed(work, arm, shared[arm])
    unknown = ledger.unknown(set())
    if unknown:
        most = sum(ledger.budgets[attempt] for attempt in unknown)
        what = "run ended with no known cost and counts as its whole budget" if len(unknown) == 1 else "runs ended with no known cost and count as their whole budgets"
        print(f"{len(unknown)} {what}: ${most:.2f}.")
    if halted or invalid >= INVALID_IN_A_ROW:
        print(f"stopped: {halted or f'{INVALID_IN_A_ROW} runs in a row are invalid. Repair the cause, then start again.'}")
        return 1
    if queue:
        print(f"stopped at the cap of ${cap:.2f}: {len(queue)} runs are not started. Start again with a higher cap.")
    return 0


def _progress(count: int, total: int, spec, record: dict, spent: float) -> None:
    if not record["valid"]:
        said = f"invalid: {record['invalid_reason']}"
    elif spec.task.held:
        said = "finished, held back"
    else:
        grade = record["grade"]
        said = "passed" if grade["passed"] else f"failed: {', '.join(grade['failures'])}"
    name = "a held-back task" if spec.task.held else spec.task.id
    print(f"run {count}/{total} {name} {spec.arm.name} #{spec.rep}: {said}. Spent ${spent:.2f}", flush=True)
