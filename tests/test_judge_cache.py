"""A calibration control that the judge graded as expected is not asked again for the same full prompt and judge; a changed rubric, a misgrade and the report are always asked."""

from argparse import Namespace
from collections.abc import Callable
from pathlib import Path

import pytest
from agent_checks import Run, Ungraded, calibration, judge_rubric
from judge_cache import Calibrated

CONTROLS = {"approve": ("\nREPORT: right", True), "deny": ("\nREPORT: wrong", False)}
KEYS = ("ok",)


def judge(
    asked: list[str], misgrade: str = ""
) -> Callable[[str, str], dict[str, object]]:
    def grade(prompt: str, name: str) -> dict[str, object]:
        asked.append(name)
        return {"ok": ("right" in prompt) != (name == misgrade)}

    return grade


def run(
    tmp_path: Path,
    asked: list[str],
    rubric: str = "Rubric.",
    who: tuple[str, str, str] = ("codex", "model-a", "high"),
    misgrade: str = "",
) -> list[str]:
    fixture = Run(
        tmp_path,
        "",
        "",
        [],
        [],
        judge(asked, misgrade),
        calibrated=Calibrated(tmp_path / "calibrated", who),
    )
    return judge_rubric(fixture, rubric, CONTROLS, KEYS, "\nREPORT: right", "it")


def test_a_rerun_with_the_same_rubric_asks_only_the_report(tmp_path: Path) -> None:
    first: list[str] = []
    assert run(tmp_path, first) == []
    assert first == ["approve", "deny", "report"]
    again: list[str] = []
    assert run(tmp_path, again) == []
    assert again == ["report"]


def test_a_changed_rubric_or_another_judge_asks_the_controls_again(
    tmp_path: Path,
) -> None:
    run(tmp_path, [])
    changed: list[str] = []
    run(tmp_path, changed, rubric="Rubric, changed.")
    assert changed == ["approve", "deny", "report"]
    other: list[str] = []
    run(tmp_path, other, who=("codex", "model-b", "high"))
    assert other == ["approve", "deny", "report"]


def test_a_misgraded_control_is_never_kept(tmp_path: Path) -> None:
    with pytest.raises(Ungraded, match="misgraded the deny"):
        run(tmp_path, [], misgrade="deny")
    asked: list[str] = []
    run(tmp_path, asked)
    assert asked == ["deny", "report"]


def test_without_a_cache_every_control_is_asked(tmp_path: Path) -> None:
    asked: list[str] = []
    fixture = Run(tmp_path, "", "", [], [], judge(asked))
    for _ in range(2):
        judge_rubric(fixture, "Rubric.", CONTROLS, KEYS, "\nREPORT: right", "it")
    assert asked == ["approve", "deny", "report"] * 2


def test_the_cache_keys_on_the_model_the_run_reports() -> None:
    options = Namespace(client="codex", model="gpt-6-astra", effort="high")
    old = calibration(options, "gpt-6-astra-2026-11").key("p", True)
    assert old != calibration(options, "gpt-6-astra-2027-01").key("p", True)
