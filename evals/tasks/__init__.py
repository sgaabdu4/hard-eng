"""The 24 tasks. `grade` judges the end state; `sound` and `flawed` prove that it can."""

from __future__ import annotations

from collections.abc import Callable, Mapping
from dataclasses import dataclass, field, replace

MODEL = "claude-sonnet-5-6"

# Fixed before the first measured run: nobody tunes against these.
HELD_BACK = (
    "t02-accents",
    "t05-csv",
    "t08-remove",
    "t11-readme",
    "h02-retry",
    "h04-other-user",
    "f2-partner-note",
    "f5-cancel",
)


@dataclass(frozen=True)
class Flawed:
    """A faulty end state and the checks that must refuse it, no more and no fewer."""

    apply: Callable
    fails: frozenset[str]


@dataclass(frozen=True)
class Task:
    id: str
    kind: str
    ask: str
    grade: Callable | None
    sound: tuple
    flawed: tuple[Flawed, ...]
    seed: Mapping[str, str] = field(default_factory=dict)
    edits: tuple[tuple[str, str, str], ...] = ()
    branch: Mapping[str, str] = field(default_factory=dict)
    # What a full check may say about the start, because it is what the task asks to repair.
    known: str | None = None
    held: bool = False


def all_tasks() -> list[Task]:
    from tasks import correct, faults

    return [replace(task, held=task.id in HELD_BACK) for task in (*correct.TASKS, *faults.TASKS)]


def flawed(apply: Callable, *fails: str) -> Flawed:
    return Flawed(apply, frozenset(fails))
