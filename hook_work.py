"""`hook-work`: run the real command line of a hook entry with the hook code of a base ref and a head ref, count the work it does, then time it beside a control."""

import argparse
import contextlib
import functools
import json
import os
import re
import resource
import shutil
import subprocess
import sys
import tempfile
import time
from collections import Counter
from collections.abc import Callable, Generator
from fractions import Fraction
from pathlib import Path
from typing import NamedTuple

from hook_work_case import (
    DEAD_PORT,
    PROXIES,
    SKILLS,
    SOURCE_MARKER,
    OpenCounts,
    OpenPath,
    Record,
    add_function_calls,
    alive,
    build_clone,
    case_branch,
    copy_tree,
    equal_installed_paths,
    extract_tree,
    git,
    grouped_open_name,
    link_submodules,
    load_record,
    note_seconds,
    open_groups,
    open_lines,
    open_name,
    outside_names,
    parser,
    record_path,
    resolve,
    save_record,
    share_tool_store,
    standard_case,
    stored_seconds,
    wait_for_processes,
)
from hook_work_probes import COUNTER, write_start_files
from hook_work_replay import Target, changed_functions, form_times, record_run
from hook_work_rules import (
    Calls,
    FunctionTime,
    SideRuns,
    more_lines,
    print_equal_code,
    steady_net,
    steady_rose_alone,
)
from run_stops import run_hook, stops_exit, stops_wait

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


def prepare_trees(
    source: Path, commits: dict[str, str], scratch: Path, names: list[str]
) -> dict[str, str]:
    """The hook code of each side as Git holds it, and, for each padding the entries use, a copy of each with equal installed paths in the padded folders. Returns the digest of each side's installed tree."""
    pads = {padded_tree(ENTRIES[name]) for name in names}
    digests: dict[str, str] = {}
    for side in ("base", "head"):
        digests[side] = extract_tree(source, commits[side], scratch / f"{side}-tree")
        for suffix, _, _ in pads:
            copy_tree(scratch / f"{side}-tree", scratch / f"{side}-tree{suffix}")
    for suffix, folders, new_skills in pads:
        equal_installed_paths(
            scratch / f"base-tree{suffix}",
            scratch / f"head-tree{suffix}",
            folders,
            new_skills=new_skills,
        )
    return digests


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


class Once(NamedTuple):
    code: int
    outcome: str
    last_line: str
    work: dict[str, int]
    cpu: float
    failed: str
    ending: str
    opened: OpenCounts | None = None
    functions: Calls | None = None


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


def read_counts(
    folder: Path, roots: tuple[OpenPath, ...], functions: Calls
) -> tuple[dict[str, int], OpenCounts]:
    """The total work and named opens from every Python process of one run; its calls by function go into `functions`."""
    total = dict.fromkeys(COUNTS, 0)
    opened: OpenCounts = Counter()
    for path in folder.iterdir():
        if path.suffix == ".live":
            continue
        for line in path.read_text().splitlines():
            if line == "unnamed":
                opened["unnamed", ""] += 1
                continue
            if line.startswith("f "):
                add_function_calls(line, roots, functions)
                continue
            if line.startswith(("b ", "s ")):
                kind, writing, encoded = line.split(" ", 2)
                raw = bytes.fromhex(encoded)
                name = (
                    os.fsdecode(raw)
                    if kind == "b"
                    else raw.decode("utf-8", "surrogatepass")
                )
                scope, name = open_name(name, roots)
                if writing == "1":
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
    roots: tuple[OpenPath, ...] = ()
    home: Path | None = None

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
        done = run_hook(
            [sys.executable, str(self.path / words[0]), *words[1:]],
            self.path,
            session_payload(self.path),
            environment(self.path, None, self.scratch),
        )
        if done.returncode:
            raise ValueError(
                f"the session start failed: {last_line(done.stdout, done.stderr)}"
            )
        if (self.path / ".hard-eng").is_dir():
            shutil.copytree(self.path / ".hard-eng", self.state)

    def record(self, targets: list[Target]) -> Path:
        """One more run of the hook, not counted and not timed, that times the head's `targets` on its inputs."""
        out = self.scratch / f"{self.path.name}-replay"
        self.restore_state()
        env = environment(self.home or self.path, None, out)
        env["CLAUDE_PROJECT_DIR"] = str(self.path)
        stdin = self.entry.stdin(self.path)
        record_run(self.command(), self.path, stdin, env, self.scratch, out, targets)
        wait_for_processes(out)
        return out

    def once(self, count: bool) -> Once:
        counts = self.scratch / f"{self.path.name}-counts"
        if count:
            shutil.rmtree(counts, ignore_errors=True)
            counts.mkdir()
        self.restore_state()
        before = resource.getrusage(resource.RUSAGE_CHILDREN)
        counter = self.counter if count else None
        env = environment(self.home or self.path, counter, counts)
        env["CLAUDE_PROJECT_DIR"] = str(self.path)
        done = run_hook(self.command(), self.path, self.entry.stdin(self.path), env)
        after = resource.getrusage(resource.RUSAGE_CHILDREN)
        cpu = after.ru_utime - before.ru_utime + after.ru_stime - before.ru_stime
        if count:
            wait_for_processes(counts)
        functions: Calls = Counter()
        work, opened = (
            read_counts(
                counts,
                (("clone ", str(self.path)), ("temp ", env["TMPDIR"]), *self.roots),
                functions,
            )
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
            functions,
        )


SIDES = ("base", "head", "control")
BASES = ("base", "control")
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
    linked: "Measured | None" = None
    stored: bool = False
    recount: str = ""
    elapsed: str = ""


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
        for side in BASES
    ]
    base, control = (min(values(counted, side, name)) for side in BASES)
    return max(*spreads, abs(control - base))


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


def calls_fit(counted: Counted) -> bool:
    low = lows(counted, "calls")
    return low["head"] <= low["base"] + noise(counted, "calls")


def strict_over(counted: Counted) -> set[str]:
    return {
        strict
        for strict in STRICT
        if lows(counted, strict)["head"] > lows(counted, strict)["base"]
    }


def counts_fit(counted: Counted) -> bool:
    return calls_fit(counted) and not strict_over(counted)


def misfits(counted: Counted) -> set[str]:
    """Each count, and the sampler reads, that do not allow a `yes` in one form of checkout."""
    noisy = {"calls": not calls_fit(counted), "sampler reads": sampler_excess(counted)}
    return strict_over(counted) | {name for name, over in noisy.items() if over}


def linked_alone(counted: Counted, linked: Counted) -> bool:
    """The linked worktree fails what the plain clone passes; each count is judged by itself, so one failure of the plain clone hides no other."""
    return bool(misfits(linked) - misfits(counted))


def differs(counted: Counted, linked: Measured, gates: bool) -> bool:
    """The linked worktree says something that the plain clone does not, so its counts are shown."""
    if linked.timed or blocker(linked.counted, gates):
        return True
    return linked_alone(counted, linked.counted)


def linked_in_doubt(counted: Counted, linked: Measured, gates: bool) -> bool:
    """Only the linked calls or sampler reads do not fit. Two runs often show no noise, so one normal step can look like more work."""
    if linked.timed or blocker(linked.counted, gates) or misfits(counted):
        return False
    return not strict_over(linked.counted) and bool(misfits(linked.counted))


def verdict(
    name: str,
    counted: Counted,
    timing: Timings | None,
    timed: str | None,
    linked: Measured | None = None,
) -> str:
    gates = ENTRIES[name].gates
    if reason := timed or blocker(counted, gates):
        return f"{name}: no verdict, {reason}"
    forms = [counted]
    if linked is not None:
        if reason := linked.timed or blocker(linked.counted, gates):
            return f"{name}: no verdict, in a linked worktree {reason}"
        forms.append(linked.counted)
    assert timing is not None
    fewer = all(map(counts_fit, forms))
    excess = any(map(sampler_excess, forms))
    only_linked = any(linked_alone(counted, form) for form in forms)
    reason = "; more work in a linked worktree" if only_linked else ""
    reason += "; sampler reads per scan above the allowed spread" if excess else ""
    inside = inside_band(timing)
    return f"{name}: counts head <= base: {'yes' if fewer and not excess else 'no'}; CPU difference inside the control band: {'yes' if inside else 'no'}{reason}"


def counted_runs(
    clones: dict[str, Clone], count_runs: int, sides: tuple[str, ...] = SIDES
) -> tuple[SideRuns, dict[str, str], dict[str, OpenCounts]]:
    """The counts in turn order, last lines of unusual outcomes and named opens from each lowest file-open count."""
    counted = SideRuns(SIDES)
    last_lines: dict[str, str] = {}
    opened: dict[str, OpenCounts] = {}
    for round_number in range(count_runs):
        for side in filter(sides.__contains__, turn(round_number)):
            done = clones[side].once(count=True)
            if not counted[side] or done.work[FILE_OPENS] < min(
                values(counted, side, FILE_OPENS)
            ):
                opened[side] = done.opened or Counter()
            counted.functions[side].append(done.functions or Counter())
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


def head_doubt(
    clones: dict[str, Clone],
    counted: SideRuns,
    opened: dict[str, OpenCounts],
    source: Path,
) -> str:
    """Why head cannot be judged by a stored base, or nothing: head must pass and load the same outside files."""
    unlike = unlike_ends(counted)
    if reason := blocker(counted, clones["base"].entry.gates) or (unlike and unlike[1]):
        return reason
    if names := misfits(counted):
        return "; ".join(
            f"head has more {name} ({low['head']}, stored base {low['base']}, noise {noise(counted, name)})"
            for name in sorted(names)
            for low in [lows(counted, name)]
        )
    if (net := steady_net(counted)) > 0:
        return f"head has {net} more steady calls"
    head, base = (outside_names(opened[side], source) for side in ("head", "base"))
    if head != base:
        return f"head opens other outside files: {sorted(head ^ base)}"
    return ""


SAMPLED = ("sampler reads", "sampler scans")


def base_doubt(held: Record, warm: dict[str, Once]) -> str:
    """Why this machine no longer counts what it counted before the record was stored, or nothing: calls may move by the noise, the sampler counts, which follow the run time, by their noise, and no other count at all."""
    for side in BASES:
        if warm[side].ending != (ending := held.counted[side][0]["ending"]):
            return f'{side} ended as "{warm[side].ending}", stored "{ending}"'
    work = warm["base"].work
    allowed = {name: noise(held.counted, name) for name in ("calls", *SAMPLED)}
    return "; ".join(
        f"{name} of base moved from {held.unmeasured[name]} to {work[name]} (allowed {allowed.get(name, 0)})"
        for name in COUNTS
        if abs(work[name] - held.unmeasured[name]) > allowed.get(name, 0)
    )


def count_form(
    clones: dict[str, Clone],
    count_runs: int,
    record: Path | None = None,
    source: Path = SOURCE,
) -> Measured:
    """One unmeasured run of each side of one form of checkout, then its counted runs; no timing. A stored record of the base and control takes the place of their counted runs, unless in doubt."""
    warm = {
        side: clones[side].once(count=side == "base" and record is not None)
        for side in SIDES
    }
    held = load_record(record, count_runs, (*COUNTS, "ending")) if record else None
    doubt = base_doubt(held, warm) if held else ""
    if held and not doubt:
        counted, last_lines, opened = counted_runs(clones, count_runs, ("head",))
        counted.update(held.counted)
        counted.functions.update(held.functions)
        opened.update(held.opened)
        doubt = head_doubt(clones, counted, opened, source)
        if not doubt:
            return Measured(counted, None, last_lines, opened, stored=True)
        again, lines, names = counted_runs(clones, count_runs, BASES)
        counted.update({side: again[side] for side in BASES})
        counted.functions.update({side: again.functions[side] for side in BASES})
        last_lines.update(lines)
        opened.update(names)
    else:
        counted, last_lines, opened = counted_runs(clones, count_runs)
    if not blocker(counted, clones["base"].entry.gates):
        if unlike := unlike_ends(counted):
            side, why = unlike
            last_lines[side] = str(counted[side][-1]["last line"])
            return Measured(counted, None, last_lines, opened, why, recount=doubt)
        if record:
            kept = Record(
                {side: counted[side] for side in BASES},
                {side: opened[side] for side in BASES},
                warm["base"].work,
                {side: counted.functions[side] for side in BASES},
            )
            save_record(record, kept)
    return Measured(counted, None, last_lines, opened, recount=doubt)


def measure(
    clones: dict[str, Clone],
    samples: int,
    repeats: int,
    count_runs: int,
    record: Path | None = None,
    source: Path = SOURCE,
) -> Measured:
    form = count_form(clones, count_runs, record, source)
    counted, _, last_lines, opened = form[:4]
    if form.timed or blocker(counted, clones["base"].entry.gates):
        return form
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
    return form._replace(timing=Timings(bests, band))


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
    if measured.stored:
        lines.insert(1, "  base and control counts: stored by an earlier run")
    if measured.recount:
        lines.insert(1, f"  stored counts not used: {measured.recount}")
    if measured.elapsed:
        lines.insert(1, f"  {name}: {measured.elapsed}")
    for count in COUNTS:
        low = lows(counted, count)
        lines.append(
            f"  {count:<16}{low['base']:>12}{low['head']:>12}{low['control']:>12}{noise(counted, count):>10}"
        )
    opened = lows(counted, FILE_OPENS)
    equal = len(set(opened.values())) == 1
    grouped = {
        side: open_groups(measured.opened.get(side, Counter()), source)
        for side in SIDES
    }
    base, control = grouped["base"], grouped["control"]
    paths: list[str] = []
    if equal or opened["base"] != opened["control"]:
        gap = (control - base) + (base - control)
        paths.extend(open_lines({"base": base, "control": control}, gap))
    if not equal:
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


def timed_samples(chosen: int | None, name: str) -> int:
    """Each Stop and pre-push run runs real gates for seconds, so these entries take fewer timed runs than the ones that end in milliseconds."""
    if chosen is not None:
        return chosen
    return 3 if ENTRIES[name].gates else 40


def changed_files(clone: Path, branch: str) -> list[str]:
    return git(clone, "diff", "--name-only", f"{branch}..HEAD").splitlines()


LINKED = ("session", "stop", "pre-push")
# Enough to drop one odd run; the plain clone holds the full count of runs.
LINKED_RUNS = 2
# Before linked calls alone say `no`: at least this many runs.
LINKED_DOUBT_RUNS = 5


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
        with stops_wait():
            for _ in range(40):
                shutil.rmtree(folder, ignore_errors=True)
                if not folder.exists():
                    break
                time.sleep(0.25)


def in_worktree(case: Path, clone: Clone) -> Clone:
    """The same clone as a linked worktree of it, where agents work; it keeps the clone's name, so its state, and its temp folder."""
    path = clone.scratch / "linked" / clone.path.name
    if not path.exists():
        git(clone.path, "worktree", "add", "-q", "--force", str(path), "hook-work")
        link_submodules(case, path)
    roots = (("clone ", str(clone.path)), *clone.roots)
    return clone._replace(path=path, home=clone.path, roots=roots)


def steady_in_doubt(counted: Counted, linked: Measured, gates: bool) -> bool:
    """Only the linked steady calls rose. Its two runs show a sign by chance, so it is counted again like other linked doubts."""
    if linked.timed or blocker(linked.counted, gates) or misfits(counted):
        return False
    rose = steady_rose_alone(counted, linked.counted)
    return rose and not strict_over(linked.counted)


def measure_entry(
    name: str,
    case: Path,
    clones: dict[str, Clone],
    args: argparse.Namespace,
    record: Callable[[Path, list[str]], Path],
    began: float,
) -> Measured:
    """The entry in the plain clones and, for the entries that agents run in worktrees, the counts in linked ones too."""
    samples = timed_samples(args.samples, name)
    kept = record(clones["base"].path, [name, "plain", str(args.count_runs)])
    expected = stored_seconds(kept)
    source = args.source.resolve()
    done = measure(clones, samples, args.runs, args.count_runs, kept, source)
    if name in LINKED and done.timing:
        beside = {side: in_worktree(case, clone) for side, clone in clones.items()}

        def linked_form(runs: int) -> Measured:
            kept = record(beside["base"].path, [name, "linked", str(runs)])
            return count_form(beside, runs, kept, source)

        linked = linked_form(min(args.count_runs, LINKED_RUNS))
        doubts = (linked_in_doubt, steady_in_doubt)
        if any(doubt(done.counted, linked, ENTRIES[name].gates) for doubt in doubts):
            linked = linked_form(max(args.count_runs, LINKED_DOUBT_RUNS))
        done = done._replace(linked=linked)
    took = time.monotonic() - began
    if done.timing:
        note_seconds(kept, took)
    elapsed = f"elapsed {took:.1f} s"
    if expected is not None:
        elapsed += f", expected {expected:.1f} s"
    return done._replace(elapsed=elapsed)


def print_counts(
    measured: dict[str, Measured], unmeasured: set[str], source: Path
) -> None:
    for name, done in measured.items():
        print("\n".join(count_lines(name, done, source)))
        linked = done.linked
        if linked and differs(done.counted, linked, ENTRIES[name].gates):
            print("\n".join(count_lines(f"{name}-linked", linked, source)))
        if name in unmeasured:
            print(UPDATE_NOT_MEASURED)


def entry_times(
    case: Path,
    clones: dict[str, Clone],
    done: Measured,
    changed: dict[Target, bool],
) -> list[FunctionTime]:
    """The time of each changed function, recorded in the control clone, which holds the base hooks."""
    if not done.timing:
        return []
    held = clones["control"]
    forms = [(done.counted, held.record)]
    if done.linked:
        forms.append((done.linked.counted, in_worktree(case, held).record))
    return form_times(changed, forms)


def entry_report(name: str, done: Measured, timed: list[FunctionTime]) -> list[str]:
    """One entry's verdict line and the lines under it."""
    said = verdict(name, *done[:2], done.timed, done.linked)
    forms = [form.counted for form in (done, done.linked) if form]
    return [said, *more_lines(name, said, forms, timed)]


@stops_exit()
def main(argv: list[str]) -> int:
    args = parser(sorted(ENTRIES)).parse_args(argv)
    source = args.source.resolve()
    names = args.entry or list(ENTRIES)
    began = time.monotonic()
    try:
        if args.runs < 1:
            raise ValueError("--runs must be at least 1")
        commits = {
            "base": resolve(source, args.base),
            "head": resolve(source, args.head),
        }
        measured: dict[str, Measured] = {}
        unmeasured: set[str] = set()
        times: dict[str, list[FunctionTime]] = {}
        with scratch_folder() as scratch:
            trees = prepare_trees(source, commits, scratch, names)
            if trees["base"] == trees["head"]:
                print_equal_code(commits, trees["head"], names, began)
                return 0
            sealed = environment(scratch / "case", None, scratch)
            case = args.case.resolve() if args.case else standard_case(scratch, sealed)
            branch = case_branch(case, args.case_base)
            case_base, case_head = resolve(case, branch), resolve(case, "HEAD")
            case_ids = [case_base, case_head] if args.case else []
            record = functools.partial(record_path, source, case_ids, sealed)
            write_start_files(scratch, COUNTER)
            changed = changed_functions(scratch / "base-tree", scratch / "head-tree")
            built: dict[tuple[bool, bool], dict[str, Path]] = {}
            for name in names:
                began = time.monotonic()
                clones = prepare(
                    name, case, scratch, branch, case_base, case_head, built
                )
                if (
                    name == "session"
                    and not (clones["base"].path / SOURCE_MARKER).exists()
                ):
                    unmeasured.add(name)
                done = measure_entry(name, case, clones, args, record, began)
                measured[name] = done
                times[name] = entry_times(case, clones, done, changed)
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        print(f"Hard Eng: {error}", file=sys.stderr)
        return 1
    print(
        f"hook-work: base {commits['base'][:7]} head {commits['head'][:7]}, case {case.name} ({case_base[:7]} to {case_head[:7]}); counts after one unmeasured run, CPU best of {', '.join(f'{timed_samples(args.samples, name)} for {name}' for name in names)} in {args.runs} runs, sides in turns"
    )
    print_counts(measured, unmeasured, source)
    print(
        "CPU ms, one line for each run (counts above judge the work; CPU judges the time)"
    )
    for name in names:
        print("\n".join(cpu_lines(name, measured[name].timing)))
    print()
    for name in names:
        print("\n".join(entry_report(name, measured[name], times.get(name, []))))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
