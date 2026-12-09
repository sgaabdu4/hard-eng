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
from typing import Any, NamedTuple

COUNTS = (
    "calls",
    "process starts",
    "git starts",
    "imports",
    "file opens",
    "regex compiles",
)
SIDES = ("base", "head", "control")
CHILD = Path(__file__).with_name("hook_work_child.py")
SOURCE = Path(__file__).resolve().parents[1]


class Entry(NamedTuple):
    script: str
    words: Callable[[str], list[str]]
    stdin: Callable[[Path], str]
    root_module: str | None


def git(root: Path, *words: str) -> str:
    done = subprocess.run(
        ["git", "-C", str(root), *words], capture_output=True, text=True, check=False
    )
    if done.returncode:
        raise ValueError(f"git {words[0]} failed in {root.name}: {done.stderr.strip()}")
    return done.stdout.strip()


def push_lines(case: Path) -> str:
    branch = git(case, "rev-parse", "--abbrev-ref", "HEAD")
    return f"refs/heads/{branch} {git(case, 'rev-parse', 'HEAD')} refs/heads/{branch} {'0' * 40}\n"


def session_payload(case: Path) -> str:
    return json.dumps(
        {"session_id": "hook-work", "cwd": str(case), "hook_event_name": "SessionStart", "source": "startup"}
    )


def guard_payload(case: Path) -> str:
    return json.dumps(
        {"tool_name": "Bash", "tool_input": {"command": "git push origin HEAD"}, "cwd": str(case)}
    )


ENTRIES = {
    "stop": Entry(
        "hard-eng.py",
        lambda base: ["check", "--quick", "--base", base],
        lambda _case: "",
        "gate_runner",
    ),
    "pre-push": Entry("hard-eng.py", lambda _base: ["pre-push"], push_lines, "gate_runner"),
    "session": Entry("hard-eng.py", lambda _base: ["session", "claude"], session_payload, None),
    "guard": Entry("polling.py", lambda _base: [], guard_payload, None),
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
    listing = git(clone, "config", "--file", ".gitmodules", "--get-regexp", r"^submodule\..*\.path$")
    for line in listing.splitlines():
        key, path = line.split(" ", 1)
        if (case / path / ".git").exists():
            name = key.removeprefix("submodule.").removesuffix(".path")
            git(clone, "config", f"submodule.{name}.url", str(case / path))
            git(clone, "-c", "protocol.file.allow=always", "submodule", "update", "--init", "--", path)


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


class Run(NamedTuple):
    entry: Entry
    tree: Path
    clone: Path
    base: str
    scratch: Path

    def spec(self, count: bool) -> dict[str, Any]:
        return {
            "hooks": str(self.tree / ".hooks"),
            "case": str(self.clone),
            "script": self.entry.script,
            "words": self.entry.words(self.base),
            "root_module": self.entry.root_module,
            "count": count,
            "out": str(self.scratch / "result.json"),
        }

    def once(self, count: bool) -> tuple[dict[str, int], float]:
        spec = self.spec(count)
        before = resource.getrusage(resource.RUSAGE_CHILDREN)
        done = subprocess.run(
            [sys.executable, str(CHILD), json.dumps(spec)],
            input=self.entry.stdin(self.clone),
            text=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
            env={**os.environ, "PYTHONHASHSEED": "0"},
            check=False,
        )
        after = resource.getrusage(resource.RUSAGE_CHILDREN)
        out = Path(spec["out"])
        if not out.is_file():
            raise ValueError(f"the entry did not start: {done.stderr.strip()[-300:]}")
        result = json.loads(out.read_text())
        out.unlink()
        return result, (
            after.ru_utime - before.ru_utime + after.ru_stime - before.ru_stime
        ) * 1000


def turn(turns: int) -> tuple[str, ...]:
    shift = turns % len(SIDES)
    return SIDES[shift:] + SIDES[:shift]


def inside_band(base: float, head: float, control: float) -> bool:
    """Head's CPU difference is no more than the difference between two copies of the base."""
    return head - base <= abs(control - base)


def lows(counted: dict[str, list[dict[str, int]]], name: str) -> dict[str, int]:
    return {side: min(run[name] for run in counted[side]) for side in SIDES}


def noise(counted: dict[str, list[dict[str, int]]], name: str) -> int:
    """What two copies of the base do not agree on: the spread of each and the gap between them."""
    spreads = [
        max(run[name] for run in counted[side]) - min(run[name] for run in counted[side])
        for side in ("base", "control")
    ]
    low = lows(counted, name)
    return max(*spreads, abs(low["control"] - low["base"]))


def measure(
    runs: dict[str, Run], samples: int, repeats: int, count_runs: int
) -> tuple[dict[str, list[dict[str, int]]], list[dict[str, float]]]:
    for side in SIDES:
        runs[side].once(count=False)
    counted: dict[str, list[dict[str, int]]] = {side: [] for side in SIDES}
    for round_number in range(count_runs):
        for side in turn(round_number):
            counted[side].append(runs[side].once(count=True)[0])
    if len({code for side in SIDES for code in exits(counted, side)}) != 1:
        return counted, []
    bests = []
    for _ in range(repeats):
        best = dict.fromkeys(SIDES, float("inf"))
        for sample in range(samples):
            for side in turn(sample):
                best[side] = min(best[side], runs[side].once(count=False)[1])
        bests.append(best)
    return counted, bests


def exits(counted: dict[str, list[dict[str, int]]], side: str) -> set[int]:
    return {run["exit"] for run in counted[side]}


def codes(counted: dict[str, list[dict[str, int]]], side: str) -> str:
    return "/".join(str(code) for code in sorted(exits(counted, side)))


def count_lines(name: str, counted: dict[str, list[dict[str, int]]]) -> list[str]:
    lines = [
        f"{name}: exit codes base {codes(counted, 'base')} head {codes(counted, 'head')} control {codes(counted, 'control')}",
        f"  {'count':<16}{'base':>12}{'head':>12}{'control':>12}{'noise':>10}",
    ]
    for count in COUNTS:
        low = lows(counted, count)
        lines.append(
            f"  {count:<16}{low['base']:>12}{low['head']:>12}{low['control']:>12}{noise(counted, count):>10}"
        )
    return lines


def verdict(
    name: str, counted: dict[str, list[dict[str, int]]], bests: list[dict[str, float]]
) -> str:
    if not bests:
        return f"{name}: no verdict, the exit codes differ (base {codes(counted, 'base')}, head {codes(counted, 'head')}, control {codes(counted, 'control')})"
    fewer = all(
        lows(counted, count)["head"] <= lows(counted, count)["base"] + noise(counted, count)
        for count in COUNTS
    )
    inside = all(inside_band(best["base"], best["head"], best["control"]) for best in bests)
    return f"{name}: counts head <= base: {'yes' if fewer else 'no'}; CPU difference inside the control band: {'yes' if inside else 'no'}"


def cpu_lines(name: str, bests: list[dict[str, float]]) -> list[str]:
    return [
        f"  {name} run {number}: base {best['base']:.1f} head {best['head']:.1f} control {best['control']:.1f} (head - base {best['head'] - best['base']:+.1f}, control - base {best['control'] - best['base']:+.1f})"
        for number, best in enumerate(bests, 1)
    ]


def parser() -> argparse.ArgumentParser:
    command = argparse.ArgumentParser(
        prog="hook-work",
        description="Count the work a hook entry does with the hook code of a base ref and a head ref (calls, process starts, imports, file opens, regex compiles), then time both beside a control copy of the base.",
    )
    command.add_argument("--base", required=True, help="Git ref of the hook code to compare against")
    command.add_argument("--head", default="HEAD", help="Git ref of the hook code under test")
    command.add_argument("--source", type=Path, default=SOURCE, help="Repository that holds the hook code (default: this one)")
    command.add_argument("--case", type=Path, help="Repository the entries run on, at its committed HEAD (default: --source)")
    command.add_argument("--case-base", help="Ref in the case that `stop` checks against (default: --base)")
    command.add_argument("--entry", action="append", choices=sorted(ENTRIES), help="Entry to run; repeat for more (default: all)")
    command.add_argument("--samples", type=int, default=40, help="Timed runs for each side in one pass")
    command.add_argument("--runs", type=int, default=2, help="Passes of timed runs")
    command.add_argument("--count-runs", type=int, default=3, help="Counted runs for each side")
    return command


def main(argv: list[str]) -> int:
    args = parser().parse_args(argv)
    from tool_setup import ensure_python_runtime

    ensure_python_runtime()
    source = args.source.resolve()
    case = (args.case or args.source).resolve()
    names = args.entry or list(ENTRIES)
    try:
        commits = {"base": resolve(source, args.base), "head": resolve(source, args.head)}
        case_base = resolve(case, args.case_base or args.base)
        counted_by_entry, bests_by_entry = {}, {}
        with tempfile.TemporaryDirectory(prefix="hook-work-") as folder:
            scratch = Path(folder)
            for side in SIDES:
                extract_tree(source, commits["head" if side == "head" else "base"], scratch / f"{side}-tree")
                clone_case(case, scratch / f"{side}-case")
            for name in names:
                runs = {
                    side: Run(ENTRIES[name], scratch / f"{side}-tree", scratch / f"{side}-case", case_base, scratch)
                    for side in SIDES
                }
                counted_by_entry[name], bests_by_entry[name] = measure(
                    runs, args.samples, args.runs, args.count_runs
                )
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        print(f"Hard Eng: {error}", file=sys.stderr)
        return 1
    print(
        f"hook-work: base {commits['base'][:7]} head {commits['head'][:7]}, case {case.name}; counts after one unmeasured run, CPU best of {args.samples} in {args.runs} runs, sides in turns"
    )
    for name in names:
        print("\n".join(count_lines(name, counted_by_entry[name])))
    print("CPU ms, one line for each run (counts above judge the work; CPU judges the time)")
    for name in names:
        print("\n".join(cpu_lines(name, bests_by_entry[name])))
    print()
    for name in names:
        print(verdict(name, counted_by_entry[name], bests_by_entry[name]))
    return 0
