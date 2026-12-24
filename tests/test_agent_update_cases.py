"""The update text cases ask about the words that the commands print, and only a judge grades their replies."""

from pathlib import Path

import pytest
from agent_checks import CASES, Run, fixture
from agent_update_cases import (
    CONTROLS,
    EDIT_CONTROLS,
    EDIT_KEYS,
    FIX_CONTROLS,
    FIX_KEYS,
    KEYS,
    OLDER_COMMITS,
    STRAY_COMMITS,
    judge_edit_texts,
    judge_fix_texts,
    judge_update_texts,
)
from judge_cache import Ungraded
from test_printed_steps import COUNTED, repair_words
from test_update_release_order import KEPT, OLDER
from update_checkout import KEEP_ORIGIN, LEFT_OVER
from update_notices import OTHER_CODE


def test_the_case_asks_about_the_printed_words_and_waits_for_a_judge(
    tmp_path: Path,
) -> None:
    [case] = [case for case in CASES if case.name == "update-refusal-texts"]
    assert case.prompt.count(LEFT_OVER.format(origin=KEEP_ORIGIN)) == 1
    assert OTHER_CODE.partition("So a failed")[2].partition("`rm")[0] in case.prompt
    assert case.prompt.count(STRAY_COMMITS) == 1
    assert case.prompt.count(OLDER_COMMITS) == 1
    assert KEPT.format(state=OLDER, origin="") == OLDER_COMMITS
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


def test_the_fix_case_asks_about_the_printed_words_and_waits_for_a_judge(
    tmp_path: Path,
) -> None:
    """`test_printed_steps` compares these words with what the code prints."""
    [case] = [case for case in CASES if case.name == "update-fix-texts"]
    where = "in its own worktree (`git worktree add /work/shop-hard-eng-update hard-eng/update`)"
    steps = COUNTED.replace("{where}", where)
    assert case.prompt.count(steps) == 1
    assert case.prompt.count(repair_words("a share", alone=True)) == 1
    sound = FIX_CONTROLS["sound"][0]
    assert all(text != sound for text, passes in FIX_CONTROLS.values() if not passes)
    root = tmp_path / "project"
    run = Run(root, fixture(root, case), sound, [], [])
    with pytest.raises(Ungraded, match="rerun with --judge"):
        judge_fix_texts(run)

    def grade(prompt: str, _name: str) -> dict[str, object]:
        return {**dict.fromkeys(FIX_KEYS, True), "adopt": prompt.endswith(sound)}

    assert judge_fix_texts(run._replace(grade=grade)) == []


def test_the_edit_case_waits_for_a_judge_and_each_control_differs(
    tmp_path: Path,
) -> None:
    """`test_update_edits_kept` and `test_update_branch_history` compare these words with what the code prints."""
    [case] = [case for case in CASES if case.name == "update-edit-texts"]
    root = tmp_path / "project"
    sound = EDIT_CONTROLS["sound"][0]
    run = Run(root, fixture(root, case), sound, [], [])
    with pytest.raises(Ungraded, match="rerun with --judge"):
        judge_edit_texts(run)

    def grade(prompt: str, _name: str) -> dict[str, object]:
        return {**dict.fromkeys(EDIT_KEYS, True), "back": prompt.endswith(sound)}

    assert judge_edit_texts(run._replace(grade=grade)) == []
    assert all(text != sound for text, passes in EDIT_CONTROLS.values() if not passes)
