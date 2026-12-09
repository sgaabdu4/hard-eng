"""`hook-work`: run the real command line of a hook entry with the hook code of a base ref and a head ref, count the work it does, then time it beside a control."""

import argparse
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import NamedTuple

from hook_work_install import (
    build_clone,
    case_branch,
    extract_tree,
    git,
    resolve,
)
from hook_work_run import COUNTER, COUNTS, ENTRIES, Clone

SIDES = ("base", "head", "control")
STRICT = ("imports", "file opens", "process starts", "git starts", "regex compiles")
SOURCE = Path(__file__).resolve().parents[1]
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
    """Head's CPU difference in each run is no more than what two copies of the base show: their gap in each run, or the spread of either across runs."""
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
        prog="hook-work",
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
    name: str, case: Path, scratch: Path, branch: str, base: str, head: str
) -> dict[str, Clone]:
    clones: dict[str, Clone] = {}
    for side in SIDES:
        path = scratch / f"{name}-{side}-case"
        clone = Clone(ENTRIES[name], path, scratch, scratch / "counter")
        tree = scratch / f"{'head' if side == 'head' else 'base'}-tree"
        session = clone.start_session if clone.entry.needs_session else None
        build_clone(case, tree, path, branch, base, head, session)
        clones[side] = clone
    listed = {tuple(changed_files(clone.path, branch)) for clone in clones.values()}
    if len(listed) != 1:
        raise ValueError(f"the clones of {name} see different changed files: {listed}")
    return clones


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
        branch = case_branch(case, args.case_base)
        case_base, case_head = resolve(case, branch), resolve(case, "HEAD")
        measured: dict[str, Measured] = {}
        with tempfile.TemporaryDirectory(prefix="hook-work-") as folder:
            scratch = Path(folder).resolve()
            (scratch / "counter").mkdir()
            (scratch / "counter/sitecustomize.py").write_text(COUNTER)
            for side in ("base", "head"):
                extract_tree(source, commits[side], scratch / f"{side}-tree")
            for name in names:
                clones = prepare(name, case, scratch, branch, case_base, case_head)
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
    print(
        "CPU ms, one line for each run (counts above judge the work; CPU judges the time)"
    )
    for name in names:
        print("\n".join(cpu_lines(name, measured[name].bests)))
    print()
    for name in names:
        print(verdict(name, measured[name].counted, measured[name].bests))
    return 0
