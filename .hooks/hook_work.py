"""`hook-work`: run a hook entry on the hook code of a base ref and a head ref, count the work it does, then time it beside a control."""

import argparse
import compileall
import json
import os
import resource
import subprocess
import sys
import tarfile
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import NamedTuple

from hook_work_child import COUNTS, Spec

SIDES = ("base", "head", "control")
CHILD = Path(__file__).with_name("hook_work_child.py")
SOURCE = Path(__file__).resolve().parents[1]
Counted = dict[str, list[dict[str, int]]]
Bests = list[dict[str, float]]


class Entry(NamedTuple):
    """What a hook process runs: a `script` run as `__main__`, or a function `call` ("module:function"); `$base` in a word is the case's base."""

    script: str
    call: str
    root: str
    words: list[str]
    stdin: Callable[[Path], str]


def git(root: Path, *words: str) -> str:
    done = subprocess.run(
        ["git", "-C", str(root), *words], capture_output=True, text=True, check=False
    )
    if done.returncode:
        raise ValueError(f"git {words[0]} failed in {root.name}: {done.stderr.strip()}")
    return done.stdout.strip()


def no_input(_case: Path) -> str:
    return ""


def empty_payload(_case: Path) -> str:
    return "[]"


def push_lines(case: Path) -> str:
    branch = git(case, "rev-parse", "--abbrev-ref", "HEAD")
    return f"refs/heads/{branch} {git(case, 'rev-parse', 'HEAD')} refs/heads/{branch} {'0' * 40}\n"


def session_payload(case: Path) -> str:
    return json.dumps(
        {
            "session_id": "hook-work",
            "cwd": str(case),
            "hook_event_name": "SessionStart",
            "source": "startup",
        }
    )


def guard_payload(case: Path) -> str:
    return json.dumps(
        {
            "tool_name": "Bash",
            "tool_input": {"command": "git push origin HEAD"},
            "cwd": str(case),
        }
    )


ENTRIES = {
    "stop": Entry(
        "",
        "gate_runner:run",
        "module",
        ["check", "--quick", "--base", "$base"],
        no_input,
    ),
    "pre-push": Entry("", "gate_runner:run", "module", ["pre-push"], push_lines),
    "session": Entry(
        "",
        "agent_hooks:handle_event",
        "argument",
        ["session", "claude"],
        session_payload,
    ),
    "guard": Entry("polling.py", "", "", [], guard_payload),
    "dispatch": Entry("hard-eng.py", "", "", ["stop", "claude"], empty_payload),
}


def resolve(root: Path, ref: str) -> str:
    try:
        return git(root, "rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}")
    except ValueError as error:
        raise ValueError(f"{root.name} has no commit named {ref}") from error


def extract_tree(source: Path, commit: str, tree: Path) -> None:
    """The hook code of one commit, as Git holds it, compiled the way an installed project has it."""
    paths = [".hooks"]
    if git(source, "ls-tree", "--name-only", commit, ".agents"):
        paths.append(".agents")
    archive = subprocess.Popen(
        ["git", "-C", str(source), "archive", "--format=tar", commit, *paths],
        stdout=subprocess.PIPE,
    )
    with tarfile.open(fileobj=archive.stdout, mode="r|") as tar:
        tar.extractall(tree, filter="data")
    if archive.wait():
        raise ValueError(f"git archive failed for {commit}")
    if not compileall.compile_dir(tree / ".hooks", quiet=2, force=True):
        raise ValueError(f"the hook modules of {commit} do not compile")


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


def clone_case(case: Path, clone: Path) -> None:
    done = subprocess.run(
        ["git", "clone", "--shared", "-q", str(case), str(clone)],
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode:
        raise ValueError(f"cloning {case.name} failed: {done.stderr.strip()}")
    link_submodules(case, clone)


class Once(NamedTuple):
    work: dict[str, int]
    cpu: float
    last_line: list[str]


class Measured(NamedTuple):
    counted: Counted
    bests: Bests
    last_lines: dict[str, str]


class Run(NamedTuple):
    entry: Entry
    tree: Path
    clone: Path
    base: str
    scratch: Path

    def spec(self, count: bool) -> Spec:
        return {
            "hooks": str(self.tree / ".hooks"),
            "case": str(self.clone),
            "script": self.entry.script,
            "call": self.entry.call,
            "root": self.entry.root,
            "words": [word.replace("$base", self.base) for word in self.entry.words],
            "count": count,
            "out": str(self.scratch / "result.json"),
        }

    def once(self, count: bool) -> Once:
        spec = self.spec(count)
        before = resource.getrusage(resource.RUSAGE_CHILDREN)
        done = subprocess.run(
            [sys.executable, str(CHILD), json.dumps(spec)],
            input=self.entry.stdin(self.clone),
            text=True,
            stdout=subprocess.PIPE if count else subprocess.DEVNULL,
            stderr=subprocess.STDOUT,
            env={**os.environ, "PYTHONHASHSEED": "0"},
            check=False,
        )
        after = resource.getrusage(resource.RUSAGE_CHILDREN)
        out = Path(spec["out"])
        if not out.is_file():
            raise ValueError(
                f"the entry did not finish: {(done.stdout or '').strip()[-300:]}"
            )
        result = json.loads(out.read_text())
        out.unlink()
        cpu = after.ru_utime - before.ru_utime + after.ru_stime - before.ru_stime
        return Once(result, cpu * 1000, (done.stdout or "").strip().splitlines()[-1:])


def turn(turns: int) -> tuple[str, ...]:
    shift = turns % len(SIDES)
    return SIDES[shift:] + SIDES[:shift]


def inside_band(bases: list[float], heads: list[float], controls: list[float]) -> bool:
    """Head's CPU difference in each run is no more than what two copies of the base show: their gap in each run, or the spread of either across runs."""
    band = max(
        max(bases) - min(bases),
        max(controls) - min(controls),
        *(abs(control - base) for base, control in zip(bases, controls, strict=True)),
    )
    return all(head - base <= band for base, head in zip(bases, heads, strict=True))


def lows(counted: Counted, name: str) -> dict[str, int]:
    return {side: min(run[name] for run in counted[side]) for side in SIDES}


def noise(counted: Counted, name: str) -> int:
    """What two copies of the base do not agree on: the spread of each and the gap between them."""
    spreads = [
        max(run[name] for run in counted[side])
        - min(run[name] for run in counted[side])
        for side in ("base", "control")
    ]
    low = lows(counted, name)
    return max(*spreads, abs(low["control"] - low["base"]))


def measure(
    runs: dict[str, Run], samples: int, repeats: int, count_runs: int
) -> Measured:
    for side in SIDES:
        runs[side].once(count=False)
    counted: Counted = {side: [] for side in SIDES}
    last_lines: dict[str, str] = {}
    for round_number in range(count_runs):
        for side in turn(round_number):
            done = runs[side].once(count=True)
            counted[side].append(done.work)
            if done.work["exit"]:
                last_lines[side] = "".join(done.last_line)
    if len({code for side in SIDES for code in exits(counted, side)}) != 1:
        return Measured(counted, [], last_lines)
    bests: Bests = []
    for _ in range(repeats):
        best = dict.fromkeys(SIDES, float("inf"))
        for sample in range(samples):
            for side in turn(sample):
                best[side] = min(best[side], runs[side].once(count=False).cpu)
        bests.append(best)
    return Measured(counted, bests, last_lines)


def exits(counted: Counted, side: str) -> set[int]:
    return {run["exit"] for run in counted[side]}


def codes(counted: Counted, side: str) -> str:
    return "/".join(str(code) for code in sorted(exits(counted, side)))


def count_lines(name: str, measured: Measured) -> list[str]:
    counted = measured.counted
    lines = [
        f"{name}: exit codes base {codes(counted, 'base')} head {codes(counted, 'head')} control {codes(counted, 'control')}",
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


def verdict(name: str, counted: Counted, bests: Bests) -> str:
    if not bests:
        return f"{name}: no verdict, the exit codes differ (base {codes(counted, 'base')}, head {codes(counted, 'head')}, control {codes(counted, 'control')})"
    fewer = all(
        lows(counted, count)["head"]
        <= lows(counted, count)["base"] + noise(counted, count)
        for count in COUNTS
    )
    inside = inside_band(
        [best["base"] for best in bests],
        [best["head"] for best in bests],
        [best["control"] for best in bests],
    )
    return f"{name}: counts head <= base: {'yes' if fewer else 'no'}; CPU difference inside the control band: {'yes' if inside else 'no'}"


def cpu_lines(name: str, bests: Bests) -> list[str]:
    return [
        f"  {name} run {number}: base {best['base']:.1f} head {best['head']:.1f} control {best['control']:.1f} (head - base {best['head'] - best['base']:+.1f}, control - base {best['control'] - best['base']:+.1f})"
        for number, best in enumerate(bests, 1)
    ]


def parser() -> argparse.ArgumentParser:
    command = argparse.ArgumentParser(
        prog="hook-work",
        description="Count the work a hook entry does with the hook code of a base ref and a head ref (calls, process starts, imports, file opens, regex compiles), then time both beside a control copy of the base.",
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
        help="Repository the entries run on, at its committed HEAD (default: --source)",
    )
    command.add_argument(
        "--case-base",
        help="Ref in the case that `stop` checks against (default: --base)",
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


def main(argv: list[str]) -> int:
    args = parser().parse_args(argv)
    from tool_setup import ensure_python_runtime

    ensure_python_runtime()
    source = args.source.resolve()
    case = (args.case or args.source).resolve()
    names = args.entry or list(ENTRIES)
    try:
        commits = {
            "base": resolve(source, args.base),
            "head": resolve(source, args.head),
        }
        case_base = resolve(case, args.case_base or args.base)
        measured: dict[str, Measured] = {}
        with tempfile.TemporaryDirectory(prefix="hook-work-") as folder:
            scratch = Path(folder).resolve()
            for side in SIDES:
                extract_tree(
                    source,
                    commits["head" if side == "head" else "base"],
                    scratch / f"{side}-tree",
                )
            for name in names:
                runs: dict[str, Run] = {}
                for side in SIDES:
                    clone = scratch / f"{name}-{side}-case"
                    clone_case(case, clone)
                    runs[side] = Run(
                        ENTRIES[name],
                        scratch / f"{side}-tree",
                        clone,
                        case_base,
                        scratch,
                    )
                measured[name] = measure(runs, args.samples, args.runs, args.count_runs)
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        print(f"Hard Eng: {error}", file=sys.stderr)
        return 1
    print(
        f"hook-work: base {commits['base'][:7]} head {commits['head'][:7]}, case {case.name}; counts after one unmeasured run, CPU best of {args.samples} in {args.runs} runs, sides in turns"
    )
    for name in names:
        print("\n".join(count_lines(name, measured[name])))
    print(
        "CPU ms, one line for each run (counts above judge the work; CPU judges the time)"
    )
    for name in names:
        print("\n".join(cpu_lines(name, measured[name].bests)))
    print()
    for name in names:
        print(verdict(name, measured[name].counted, measured[name].bests))
    return 0
