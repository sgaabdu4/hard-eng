"""The closed tables of `hook-work` beyond its totals: calls that rise in every pair, the time of changed functions and the CPU of the hook's own processes."""

import time
from collections import Counter
from collections.abc import Iterable
from typing import NamedTuple

FunctionKey = tuple[str, str, str]
Calls = Counter[FunctionKey]
MAX_CALLS = 100
Counted = dict[str, list[dict[str, int | str | bool]]]


class SideRuns(Counted):
    """The counted runs of each side, with each run's calls by function."""

    def __init__(self, sides: Iterable[str]) -> None:
        super().__init__((side, []) for side in sides)
        self.functions: dict[str, list[Calls]] = {side: [] for side in self}


class FunctionTime(NamedTuple):
    """The rounds of one changed function in ms, or the reason why it was not timed."""

    name: str
    base: tuple[float, ...] = ()
    head: tuple[float, ...] = ()
    same: bool = True
    reason: str = ""
    calls: int = 0

    def used(self) -> str:
        timed = len(self.base) and self.calls > MAX_CALLS
        return f", first {MAX_CALLS} of {self.calls} calls" if timed else ""


def steady_calls(
    base: list[Calls], head: list[Calls], control: list[Calls]
) -> list[tuple[FunctionKey, list[int]]]:
    """Each function whose head minus base has one sign in every pair while both base copies agree, with that difference in each pair."""
    steady: list[tuple[FunctionKey, list[int]]] = []
    for key in sorted(set().union(*base, *head)):
        if any(one[key] != two[key] for one, two in zip(base, control, strict=True)):
            continue
        gaps = [two[key] - one[key] for one, two in zip(base, head, strict=True)]
        if min(gaps) > 0 or max(gaps) < 0:
            steady.append((key, gaps))
    return steady


Bests = list[dict[str, float]]


class Timings(NamedTuple):
    bests: Bests
    band: float
    hooks: tuple[dict[str, list[float | None]], ...] = ()


def control_band(readings: list[float], samples: int) -> float:
    ordered = sorted(readings)
    return ordered[-samples] - ordered[0]


def inside_band(timing: Timings) -> bool:
    return all(best["head"] - best["base"] <= timing.band for best in timing.bests)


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


def hook_cpu_lines(
    entry: str, passes: list[dict[str, list[float | None]]], samples: int
) -> list[str]:
    """`passes` holds each side's hook CPU readings in each timed pass; None is a timed run that wrote none."""
    start = f"{entry}: hook CPU without gate children"
    read = [
        {side: [one for one in runs if one is not None] for side, runs in each.items()}
        for each in passes
    ]
    if any(
        len(read[at][side]) < len(runs)
        for at, each in enumerate(passes)
        for side, runs in each.items()
    ):
        return [f"{start}: no verdict, a timed run wrote no hook CPU"]
    band = control_band(
        [one for each in read for side in ("base", "control") for one in each[side]],
        samples,
    )
    bests = [{side: min(runs) for side, runs in each.items()} for each in read]
    inside = all(best["head"] - best["base"] <= band for best in bests)
    return [
        f"{start} inside the control band: {'yes' if inside else 'no'}",
        *(
            f"  {entry} hook run {number}: base {best['base']:.1f} head {best['head']:.1f} control {best['control']:.1f} (head - base {best['head'] - best['base']:+.1f})"
            for number, best in enumerate(bests, 1)
        ),
        f"  {entry} hook CPU band: {band:.3f} ms",
    ]


def side_runs(counted: Counted) -> SideRuns:
    assert isinstance(counted, SideRuns)
    return counted


def form_steady(counted: Counted) -> list[tuple[FunctionKey, list[int]]]:
    """The steady functions of one form of checkout; one pair shows no sign."""
    runs = side_runs(counted).functions
    if len(runs["base"]) < 2:
        return []
    return steady_calls(runs["base"], runs["head"], runs["control"])


def steady_net(counted: Counted) -> int:
    """The largest sum of one pair over the steady functions, so a renamed function weighs nothing."""
    steady = [gaps for _, gaps in form_steady(counted)]
    return max([sum(pair) for pair in zip(*steady, strict=True)], default=0)


def steady_rose_alone(plain: Counted, linked: Counted) -> bool:
    return steady_net(plain) <= 0 < steady_net(linked)


def function_name(key: FunctionKey) -> str:
    path, name, callee = key
    return f"{path}:{name} -> {callee}" if callee else f"{path}:{name}"


def steady_lines(entry: str, forms: list[Counted]) -> list[str]:
    """`forms` holds the plain clone's counted runs, then a linked worktree's, whose rows show only where they differ."""
    start = f"{entry}: steady calls head <= base:"
    if any(len(side_runs(form).functions["base"]) < 2 for form in forms):
        return [f"{start} no verdict, fewer than 2 counted pairs"]
    net = max(map(steady_net, forms))
    rows = [f"{start} {'no' if net > 0 else 'yes'} (net {net:+d})"]
    plain = form_steady(forms[0])
    for label, form in zip((entry, f"{entry}-linked"), forms, strict=False):
        steady = form_steady(form)
        if form is not forms[0] and steady == plain:
            continue
        runs = side_runs(form).functions
        base, head = runs["base"], runs["head"]
        rows.extend(
            f"  {label} steady {function_name(key)}: base {'/'.join(str(run[key]) for run in base)} head {'/'.join(str(run[key]) for run in head)}"
            for key, _ in steady
        )
    return rows


def slower(timed: FunctionTime) -> bool:
    return not timed.reason and min(timed.head) > max(timed.base)


def time_lines(entry: str, timed: list[FunctionTime]) -> list[str]:
    said = "no" if any(slower(one) for one in timed) else "yes"
    rows = [f"{entry}: changed function time head <= base: {said}"]
    for one in timed:
        if one.reason:
            rows.append(f"  {entry} not timed {one.name}: {one.reason}")
        else:
            differ = "" if one.same else ", results differ"
            rows.append(
                f"  {entry} changed {one.name}: base worst {max(one.base) * 1000:.1f} us, head best {min(one.head) * 1000:.1f} us{differ}{one.used()}"
            )
    return rows


def more_lines(
    entry: str,
    said: str,
    forms: list[Counted],
    timed: list[FunctionTime],
    timing: Timings | None,
    samples: int,
) -> list[str]:
    """The lines under an entry's verdict `said`, each judged by its own table; none under "no verdict"."""
    if not timing or said.startswith(f"{entry}: no verdict"):
        return []
    return [
        *steady_lines(entry, forms),
        *time_lines(entry, timed),
        *hook_cpu_lines(entry, list(timing.hooks), samples),
    ]


def print_equal_code(
    commits: dict[str, str], digest: str, names: list[str], began: float
) -> None:
    """Both sides install the same tree into the same case, so a run of an entry could only show noise."""
    print(
        f"hook-work: base {commits['base'][:7]} head {commits['head'][:7]}, equal installed trees; no case was built and no hook was run"
    )
    for name in names:
        print(
            f"{name}: equal code: no measure needed (installed tree {digest[:12]}); counts head <= base: yes"
        )
        print(f"  {name}: elapsed {time.monotonic() - began:.1f} s")
