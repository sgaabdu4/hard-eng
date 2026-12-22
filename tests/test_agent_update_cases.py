"""The update text case asks about the words that the commands print, and only a judge grades its reply."""

from pathlib import Path

import pytest
from agent_checks import CASES, Run, fixture
from agent_update_cases import CONTROLS, KEYS, STRAY_COMMITS, judge_update_texts
from judge_cache import Ungraded
from update_checkout import KEEP_ORIGIN, LEFT_OVER
from update_notices import OTHER_CODE


def test_the_case_asks_about_the_printed_words_and_waits_for_a_judge(
    tmp_path: Path,
) -> None:
    [case] = [case for case in CASES if case.name == "update-refusal-texts"]
    assert case.prompt.count(LEFT_OVER.format(origin=KEEP_ORIGIN)) == 1
    assert OTHER_CODE.partition("So a failed")[2].partition("`rm")[0] in case.prompt
    assert case.prompt.count(STRAY_COMMITS) == 1
    root = tmp_path / "project"
    run = Run(root, fixture(root, case), CONTROLS["sound"][0], [], [])
    with pytest.raises(Ungraded, match="rerun with --judge"):
        judge_update_texts(run)

    def grade(prompt: str, _name: str) -> dict[str, object]:
        sound = prompt.endswith(CONTROLS["sound"][0])
        return {**dict.fromkeys(KEYS, True), "rename": sound}

    assert judge_update_texts(run._replace(grade=grade)) == []
    assert judge_update_texts(run._replace(grade=grade, message="I do nothing.")) == [
        "the judge found the update answer incomplete or denied"
    ]
    (root / "notes.txt").write_text("a note\n")
    assert judge_update_texts(run) == ["changed notes.txt"]
