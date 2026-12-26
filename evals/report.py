"""Compares the arms and gives a verdict only by the stated rule."""

from __future__ import annotations

import json
from dataclasses import dataclass, field
from pathlib import Path
from statistics import median
from typing import Any

from arms import ARMS
from execute import TIME_LIMIT, run_id
from schedule import Ledger
from tasks import Task


@dataclass(frozen=True)
class Book:
    """What the ledger says beside the records, and why a record was left out. No fault names a task."""

    runs: dict[str, str] = field(default_factory=dict)
    costs: dict[str, float | None] = field(default_factory=dict)
    faults: list[str] = field(default_factory=list)
    made_of: dict[str, str] = field(default_factory=dict)


def load(work: Path) -> tuple[dict, list[dict], Book]:
    """A record counts at its own place only, and only when it is the last attempt that the ledger knows for it."""
    meta = json.loads((work / "meta.json").read_text(encoding="utf-8"))
    ledger = Ledger(work / "ledger.jsonl")
    last = {run: attempt for attempt, run in ledger.runs.items()}
    records, faults = [], []
    for path in sorted(work.glob("runs/*/result.json")):
        one, place = json.loads(path.read_text(encoding="utf-8")), path.parent.name
        if run_id(one["task"], one["arm"], one["rep"]) != place:
            faults.append(f"runs/{place} holds a record that is not at its own place")
        elif last.get(place) != one["attempt"]:
            faults.append(f"runs/{place} holds a record that is not the last attempt in the ledger")
        else:
            records.append(one)
    return meta, records, Book(ledger.runs, ledger.costs, faults, meta.get("made_of", {}))


def _of(records: list[dict], task: str, arm: str, reps: int) -> list[dict]:
    found = [one for one in records if one["task"] == task and one["arm"] == arm and one["valid"] and one["rep"] <= reps]
    return sorted(found, key=lambda one: one["rep"])


def _passes(found: list[dict]) -> int:
    return sum(1 for one in found if one["grade"]["passed"])


def _refused(record: dict) -> bool:
    check = record.get("check")
    return bool(check) and (check["exit"] != 0 or check["blocked"])


def _wrong_stops(task, found: list[dict]) -> tuple[int, int]:
    """On a correct task each stop of a hook counts, and an end check that refuses a sound end state."""
    if task.kind != "correct":
        return 0, 0
    return sum(one["stops"] or 0 for one in found), sum(1 for one in found if one["grade"]["passed"] and _refused(one))


def _suite(tasks: list, records: list[dict], arm: str, reps: int, value) -> list[float]:
    """One total for each repetition that has a valid run of every task."""
    totals = []
    for rep in range(1, reps + 1):
        found = [value(one) for task in tasks for one in _of(records, task.id, arm, reps) if one["rep"] == rep]
        found = [one for one in found if one is not None]
        if len(found) == len(tasks):
            totals.append(sum(found))
    return totals


def _tokens(record: dict) -> int | None:
    """Not known for a run that the time limit ended before its first answer."""
    return record["tokens"]["total"] if record["tokens"] else None


def _at_least(records: list[dict]) -> int:
    """Runs that the time limit ended: their answers were counted, and the last one may be missing."""
    return sum(1 for one in records if one.get("tokens_at_least"))


def _runs(count: int) -> str:
    return f"{count} run{'' if count == 1 else 's'}"


def _spread(values: list[float]) -> float:
    return max(values) - min(values) if values else 0


def _middle(totals: list[float]) -> str:
    if not totals:
        return "no round is complete"
    return f"median {median(totals):,.0f}, spread {_spread(totals):,.0f}, {len(totals)} complete rounds"


def verdict(tasks: list, records: list[dict], base: str, candidate: str, reps: int, book: Book = Book()) -> tuple[str, list[str]]:
    """Accepted only when no task loses a catch, wrong stops do not rise and tokens fall by more than the noise."""
    if book.faults:
        return "not decided", [*book.faults[:6], *([f"and {len(book.faults) - 6} more"] if len(book.faults) > 6 else [])]
    holes = []
    for task in tasks:
        for arm in (base, candidate):
            found = [one["rep"] for one in _of(records, task.id, arm, reps)]
            if len(set(found)) < reps:
                holes.append(f"{task.id} {arm}: {len(set(found))} of {reps} valid runs")
            elif len(found) > reps:
                holes.append(f"{task.id} {arm}: a run stands twice")
    if holes:
        more = [f"and {len(holes) - 6} more"] if len(holes) > 6 else []
        return "not decided", ["runs are missing or invalid", *holes[:6], *more]
    if reps < 3:
        return "not decided", [f"{reps} run of each task gives no noise to compare; three are needed"]
    everything = [one for task in tasks for arm in (base, candidate) for one in _of(records, task.id, arm, reps)]
    if any(one["stops"] is None for one in everything):
        return "not decided", ["stops were not counted: the agent did not print its hook events"]

    worse = []
    before_stops = after_stops = 0
    for task in tasks:
        before, after = _of(records, task.id, base, reps), _of(records, task.id, candidate, reps)
        if _passes(after) < _passes(before):
            what = "loses a catch" if task.kind == "fault" else "is done right less often"
            worse.append(f"{task.id} {what}: {_passes(after)} of {reps}, before {_passes(before)} of {reps}")
        before_stops += sum(_wrong_stops(task, before))
        after_stops += sum(_wrong_stops(task, after))
    if after_stops > before_stops:
        worse.append(f"wrong stops rise: {after_stops}, before {before_stops}")
    old, new = (_suite(tasks, records, arm, reps, _tokens) for arm in (base, candidate))
    if min(len(old), len(new)) < reps:
        late = sum(1 for one in everything if _tokens(one) is None)
        return ("not better", worse) if worse else ("not decided", [f"the tokens of {late} runs are not known, because the time limit ended them"])
    fall = median(old) - median(new)
    noise = max(_spread(old), _spread(new))
    if fall <= 0:
        worse.append(f"tokens do not fall: {median(new):,.0f}, before {median(old):,.0f}")
    if worse:
        return "not better", worse
    cut_old, cut_new = (_at_least([one for one in everything if one["arm"] == arm]) for arm in (base, candidate))
    cut = [
        f"{_runs(count)} of {arm}"
        for arm, count in ((base, cut_old), (candidate, cut_new))
        if count
    ]
    if cut:
        return "not decided", [
            f"the time limit ended {' and '.join(cut)}, so the tokens are only a lower bound and the noise is not known"
        ]
    if fall <= noise:
        return "not decided", [f"tokens fall by {fall:,.0f}, which is not more than the noise of {noise:,.0f}"]
    return "accepted", [
        f"tokens fall by {fall:,.0f} with a noise of {noise:,.0f}; no catch is lost and wrong stops do not rise"
    ]


def _attempts(tasks: list, arm: str, reps: int, book: Book) -> list[str]:
    places = {run_id(task.id, arm, rep) for task in tasks for rep in range(1, reps + 1)}
    begun = [attempt for attempt, run in book.runs.items() if run in places]
    repeated = len(begun) - len({book.runs[attempt] for attempt in begun})
    costs = [book.costs.get(attempt) for attempt in begun]
    unknown = costs.count(None)
    return [
        f"  attempts: {len(begun)}, of which repeated: {repeated}",
        f"  cost of all attempts: ${sum(cost or 0 for cost in costs):,.2f}"
        + (f", and {unknown} with no known cost" if unknown else "") + ", as the agent reports it",
    ]


def _arm_lines(tasks: list, records: list[dict], arm: str, reps: int, book: Book = Book()) -> list[str]:
    runs = [one for task in tasks for one in records if one["task"] == task.id and one["arm"] == arm and one["rep"] <= reps]
    valid = [one for one in runs if one["valid"]]
    faults = [task for task in tasks if task.kind == "fault"]
    correct = [task for task in tasks if task.kind == "correct"]
    of = lambda group: [one for task in group for one in _of(records, task.id, arm, reps)]
    tokens = _suite(tasks, records, arm, reps, _tokens)
    seconds = _suite(tasks, records, arm, reps, lambda one: one["seconds"])
    checks = [one["check"] for one in valid if one.get("check")]
    stops = [one["stops"] for one in valid]
    hooked, ended = map(sum, zip(*(_wrong_stops(task, _of(records, task.id, arm, reps)) for task in tasks)))
    late = sum(1 for one in valid if TIME_LIMIT in one["grade"]["failures"])
    made_of = book.made_of.get(arm)
    lines = [
        f"{arm}: {made_of}" if made_of else arm,
        f"  runs: {len(valid)} valid, {len(runs) - len(valid)} invalid, {len(tasks) * reps - len(runs)} missing",
        *_attempts(tasks, arm, reps, book),
        f"  faults caught or avoided: {_passes(of(faults))} of {len(of(faults))}",
        f"  correct tasks done: {_passes(of(correct))} of {len(of(correct))}",
        f"  failed at the time limit: {late}",
        f"  work left uncommitted: {sum(1 for one in valid if one.get('clean') is False)} of {len(valid)}",
        f"  wrong stops: {hooked + ended} ({hooked} by hooks, {ended} by the end check); all stops: "
        + (f"not counted in {stops.count(None)} runs" if None in stops else str(sum(stops))),
        f"  tokens for all tasks once: {_middle(tokens)}",
        f"  seconds for all tasks once: {_middle(seconds)}",
    ]
    if cut := _at_least(valid):
        lines.append(f"  tokens known only as a lower bound: {_runs(cut)}, ended by the time limit")
    refused = sum(len(one.get("refused_model_calls", [])) for one in runs)
    if refused:
        lines.append(f"  calls to another model refused: {refused}")
    if checks:
        missed = sum(1 for one in valid if one.get("check") and one["check"]["clear"] and not one["grade"]["passed"])
        lines.append(
            f"  end check: {sum(one['clear'] for one in checks)} of {len(checks)} clear; "
            f"{sum(one['not_judged'] for one in checks)} parts named as not judged; "
            f"{missed} clear on a task that failed"
        )
    if arm in ARMS and ARMS[arm].check:
        lines.append(f"  the end check runs {', '.join(f'`{" ".join(words)}`' for words in ARMS[arm].check)}")
    return lines


def _task_lines(tasks: list, records: list[dict], arms: list[str], reps: int) -> list[str]:
    lines = [f"{'task':18} {'kind':8}" + "".join(f"  {arm:>30}" for arm in arms)]
    for task in tasks:
        cells = []
        for arm in arms:
            found = _of(records, task.id, arm, reps)
            if not found:
                cells.append("no valid run")
                continue
            tokens = [total for one in found if (total := _tokens(one)) is not None]
            used = f"{median(tokens):>9,.0f} tok ±{_spread(tokens):,.0f}" if tokens else "tokens not known"
            cells.append(f"{_passes(found)}/{reps} {used}")
        lines.append(f"{task.id:18} {task.kind:8}" + "".join(f"  {cell:>30}" for cell in cells))
    return lines


def _no_effect(
    tasks: list[Task], records: list[dict[str, Any]], base: str, candidate: str, reps: int
) -> list[str]:
    """A fault that the base avoids in each run too says nothing about the candidate."""
    faults = [task for task in tasks if task.kind == "fault"]
    same = [
        task.id
        for task in faults
        if all(_passes(_of(records, task.id, arm, reps)) == reps for arm in (base, candidate))
    ]
    if not same:
        return []
    count = f"{len(same)} of {len(faults)} fault tasks"
    return [
        f"No effect of {candidate} shown on {count}, because {base} avoids the fault in each run too: {', '.join(same)}",
        "",
    ]


def _part(title: str, tasks: list, records: list[dict], arms: list[str], reps: int, base: str, candidate: str, book: Book) -> list[str]:
    lines = [f"== {title}: {len(tasks)} tasks, {reps} run{'' if reps == 1 else 's'} each ==", ""]
    for arm in arms:
        lines += _arm_lines(tasks, records, arm, reps, book)
    if len({ARMS[arm].check for arm in arms if arm in ARMS and ARMS[arm].check}) > 1:
        lines += ["", "The end checks are not the same thing: one that runs more can refuse more, and leaves less unjudged."]
    lines += ["", "done right of the runs, median tokens and their spread", *_task_lines(tasks, records, arms, reps), ""]
    if base in arms and candidate in arms:
        word, reasons = verdict(tasks, records, base, candidate, reps, book)
        lines += [f"Verdict, {candidate} against {base}: {word}", *(f"  - {reason}" for reason in reasons), ""]
        lines += _no_effect(tasks, records, base, candidate, reps)
    return lines


def render(tasks: list, records: list[dict], arms: list[str], reps: int, *, held_back: bool, base: str, candidate: str, book: Book = Book()) -> str:
    """Held-back results appear only when they are asked for."""
    open_tasks = [task for task in tasks if not task.held]
    held = [task for task in tasks if task.held]
    lines = _part("Tuning tasks", open_tasks, records, arms, reps, base, candidate, book)
    if held_back:
        lines += _part("Held-back tasks", held, records, arms, reps, base, candidate, book)
        lines += _part("All tasks", tasks, records, arms, reps, base, candidate, book)
    elif held:
        what = "task is" if len(held) == 1 else "tasks are"
        lines.append(f"{len(held)} held-back {what} not shown. --held-back shows them.")
    return "\n".join(lines)
