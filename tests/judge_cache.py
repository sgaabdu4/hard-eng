"""Rubric grading of a case report after calibration controls; controls that a judge graded as expected are kept by the hash of the full prompt, the expected grade and the judge."""

import hashlib
import json
from collections.abc import Callable
from pathlib import Path
from typing import NamedTuple, Protocol


class Ungraded(Exception):
    """The outcome needs judgement this run cannot supply, so the case is blocked."""


class Calibrated(NamedTuple):
    folder: Path
    judge: tuple[str, str, str]

    def key(self, prompt: str, expected: bool) -> str:
        text = json.dumps([prompt, expected, *self.judge])
        return hashlib.sha256(text.encode()).hexdigest()

    def held(self, prompt: str, expected: bool) -> bool:
        return (self.folder / self.key(prompt, expected)).is_file()

    def keep(self, prompt: str, expected: bool) -> None:
        self.folder.mkdir(parents=True, exist_ok=True)
        (self.folder / self.key(prompt, expected)).write_text("graded as expected\n")


class Graded(Protocol):
    @property
    def log(self) -> list[str]: ...
    @property
    def grade(self) -> Callable[[str, str], dict[str, object] | None] | None: ...
    @property
    def calibrated(self) -> Calibrated | None: ...


def graded(verdict: dict[str, object] | None, keys: tuple[str, ...]) -> bool | None:
    if verdict is None or not all(isinstance(verdict.get(key), bool) for key in keys):
        return None
    return all(verdict[key] for key in keys)


def judge_rubric(
    fixture: Graded,
    rubric: str,
    controls: dict[str, tuple[str, bool]],
    keys: tuple[str, ...],
    report: str,
    what: str,
) -> list[str]:
    """The model-judged part of a case: the judge first grades one report that must pass and one that must fail, then the agent's own; without --judge the case is Ungraded."""
    if fixture.grade is None:
        raise Ungraded(f"{what} needs rubric judgement; rerun with --judge")
    kept = fixture.calibrated
    for name, (control, expected) in controls.items():
        if kept and kept.held(rubric + control, expected):
            fixture.log.append(f"calibration {name}: graded as expected before")
            continue
        if graded(fixture.grade(rubric + control, name), keys) is not expected:
            raise Ungraded(f"the judge misgraded the {name} calibration report")
        if kept:
            kept.keep(rubric + control, expected)
    verdict = graded(fixture.grade(rubric + report, "report"), keys)
    if verdict is None:
        raise Ungraded("the judge returned no usable verdict")
    return [] if verdict else [f"the judge found {what} incomplete or denied"]
