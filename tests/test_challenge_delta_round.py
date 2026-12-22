"""A round after a review with findings checks its points again and hunts openly only in the lines changed since that review (#1533)."""

import itertools
import json
import re
import shlex
import subprocess
from pathlib import Path

import challenge
import challenge_bundle
import challenge_carry
import challenge_host
import challenge_tree
import pytest
from conftest import commit, fake_cli, git
from test_challenge import record_of
from test_challenge_carry import carries, carries_as_a_same_change_rebase
from test_challenge_delta import review_now
from test_gate_speed import counted_git

FIRST = "src/a.py:3 `must fix` the list is read while it is empty\nVERDICT: findings"
LINES = "".join(f"line_{number} = {number}\n" for number in range(1, 7))
DELTA = "This is a delta round"
WHOLE = "Read the whole change"
NO_NEW_LINE = "No branch line is new since the last review"
ORIGINS = (
    "Each count is of `must fix` lines that cite a file and a line. Each such line counts "
    "once, at its first cited place, sorted by where that cited line came from. The counts "
    "also hold lines that this round marks as not counted, and no `must fix` line without "
    "a place. Made by a repair: the branch changed the "
    "line after the last reviewed head. First change: the branch changed the line, but "
    "not after the last reviewed head. Made by a join: the branch did not change the "
    "line, and the base changed it after the last review. Base: the branch did not "
    "change the line, and the base did not change it after the last review. In a review "
    "with no earlier review record, each place is first change or base."
)


def reviewed(branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> str:
    """A first open review with one point at `src/a.py:3`; the reviewed head."""
    monkeypatch.setenv("CLAUDECODE", "1")
    (branch / "src").mkdir()
    (branch / "src/a.py").write_text(LINES)
    (branch / "src/other.py").write_text(LINES)
    (branch / "tests").mkdir(exist_ok=True)
    (branch / "tests/tool_helper.py").write_text(LINES)
    run(branch, tmp_path, "the change", FIRST)
    return git(branch, "rev-parse", "HEAD")


def first_review_of_a(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, output: str
) -> str:
    """A first open review of a branch that adds `src/a.py`, by a stand-in reviewer that prints `output`; the reviewed head."""
    monkeypatch.setenv("CLAUDECODE", "1")
    (branch / "src").mkdir()
    (branch / "src/a.py").write_text(LINES)
    run(branch, tmp_path, "the change", output)
    return git(branch, "rev-parse", "HEAD")


def run(branch: Path, tmp_path: Path, message: str, output: str) -> str:
    """Commit the work tree and review it with a stand-in reviewer that prints `output`; the prompt it got."""
    commit(branch, message)
    return review_now(branch, tmp_path, output)


def lose_tree(branch: Path, revision: str) -> None:
    """Remove the tree object of `revision`, so Git cannot give a diff from it."""
    tree = git(branch, "rev-parse", f"{revision}^{{tree}}")
    (branch / ".git/objects" / tree[:2] / tree[2:]).unlink()


def counted(branch: Path) -> tuple[str, list[str], str]:
    """The outcome, the places that still need an answer, and the stored text of the review of HEAD."""
    record = record_of(branch)
    head = git(branch, "rev-parse", "HEAD")
    text = Path(record["output"]).read_text()
    return record["outcome"], challenge.unanswered_findings(branch, record, head), text


def edit(branch: Path, name: str, number: int, text: str) -> None:
    path = branch / name
    lines = path.read_text().splitlines(keepends=True)
    lines[number - 1] = text
    path.write_text("".join(lines))


def test_a_fix_in_an_uncited_new_file_gets_a_delta_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 3, "line_3 = guard(3)\n")
    (branch / "src/guard.py").write_text("def guard(value):\n    return value\n")
    (branch / "features/fix").mkdir(parents=True)
    (branch / "features/fix/PLAN.md").write_text("# Fix\n")
    prompt = run(branch, tmp_path, "fix with a new helper", "VERDICT: clean")
    assert DELTA in prompt
    assert "src/a.py:3 `must fix` the list is read while it is empty" in prompt
    assert "+line_3 = guard(3)" in prompt
    assert "+def guard(value):" in prompt
    assert WHOLE not in prompt
    assert "This is the one open round" not in prompt


@pytest.mark.parametrize("helper", [False, True], ids=["cited-file", "uncited-file"])
def test_a_must_fix_on_a_line_the_fix_added_ends_the_round_with_findings(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, helper: bool
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 3, "line_3 = 3\nguard = values or None\n")
    place = "src/a.py:4"
    if helper:
        (branch / "src/guard.py").write_text("def guard(value):\n    return value\n")
        place = "src/guard.py:2"
    output = f"{place} `must fix` the fix passes None on\nVERDICT: findings"
    run(branch, tmp_path, "fix", output)
    outcome, open_places, text = counted(branch)
    assert outcome == "findings"
    assert open_places == [place]
    assert "Not counted" not in text


def test_a_new_finding_on_an_unchanged_line_is_not_counted(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 3, "line_3 = guard(3)\n")
    (branch / "src/guard.py").write_text("def guard(value):\n    return value\n")
    output = (
        "src/other.py:2 `must fix` an old read that no review named\nVERDICT: findings"
    )
    run(branch, tmp_path, "fix with a new helper", output)
    outcome, _, text = counted(branch)
    assert outcome == "clean"
    assert f"{challenge.NOT_COUNTED}src/other.py:2" in text
    assert text.endswith("VERDICT: clean\n")


def test_a_must_fix_that_is_not_counted_does_not_block_beside_a_counted_worth_fixing(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 3, "line_3 = guard(3)\n")
    output = (
        "src/a.py:3 worth fixing the name says little\n"
        "src/other.py:2 must fix an old read that no review named\nVERDICT: findings"
    )
    run(branch, tmp_path, "fix", output)
    outcome, _, text = counted(branch)
    assert outcome == "clean"
    assert f"{challenge.NOT_COUNTED}src/other.py:2" in text
    assert not challenge.unplaced_must_fix(text.replace("clean", "findings"))


def test_a_new_finding_on_changed_tool_code_under_tests_counts(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 3, "line_3 = 33\n")
    edit(branch, "tests/tool_helper.py", 2, "line_2 = read()\n")
    output = "tests/tool_helper.py:2 `must fix` the tool reads a closed file\nVERDICT: findings"
    run(branch, tmp_path, "fix the tool too", output)
    outcome, open_places, _ = counted(branch)
    assert outcome == "findings"
    assert open_places == ["tests/tool_helper.py:2"]


def test_a_finding_that_names_an_older_line_and_a_changed_line_counts(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 4, "line_4 = None\n")
    output = (
        "src/other.py:2 `must fix` the old read now gets None from src/a.py:4\n"
        "VERDICT: findings"
    )
    run(branch, tmp_path, "fix", output)
    outcome, open_places, text = counted(branch)
    assert outcome == "findings"
    assert open_places == ["src/other.py:2"]
    assert "Not counted" not in text


def test_line_numbers_are_read_on_the_head_side(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    other = branch / "src/other.py"
    other.write_text("first = 0\nsecond = 0\n" + other.read_text())
    output = (
        "src/other.py:4 `must fix` a line that the insertion only moved\n"
        "src/other.py:2 `must fix` the inserted line hides the first\n"
        "VERDICT: findings"
    )
    run(branch, tmp_path, "insert above", output)
    outcome, open_places, text = counted(branch)
    assert outcome == "findings"
    assert open_places == ["src/other.py:2"]
    assert f"{challenge.NOT_COUNTED}src/other.py:4" in text


def test_a_finding_beside_deleted_lines_counts(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    path = branch / "src/a.py"
    lines = path.read_text().splitlines(keepends=True)
    path.write_text("".join(lines[:3] + lines[5:]))
    output = "src/a.py:4 `must fix` the guard that the fix removed is gone\nVERDICT: findings"
    run(branch, tmp_path, "remove two lines", output)
    outcome, open_places, _ = counted(branch)
    assert outcome == "findings"
    assert open_places == ["src/a.py:4"]


def test_a_round_after_findings_and_a_rebase_is_a_delta_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    last = reviewed(branch, tmp_path, monkeypatch)
    on_main(branch, "NOTES.md", "notes\n")
    git(branch, "rebase", "-q", "main")
    edit(branch, "src/a.py", 3, "line_3 = 33\n")
    prompt = run(branch, tmp_path, "fix", "VERDICT: clean")
    assert DELTA in prompt
    assert f"since the last review at {last}" in prompt
    assert "src/a.py:3 `must fix` the list is read while it is empty" in prompt
    assert "src/a.py:3: line_3 = 33" in prompt
    assert "notes" not in prompt
    assert WHOLE not in prompt


def test_an_open_round_after_a_delta_round_focuses_from_the_last_open_round(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    opened = reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 3, "line_3 = guard(3)\n")
    (branch / "src/guard.py").write_text("def guard(value):\n    return value\n")
    run(branch, tmp_path, "fix with a new helper", "VERDICT: clean")
    delta = git(branch, "rev-parse", "HEAD")
    (branch / "src/extra.py").write_text("extra = 1\n")
    commit(branch, "new code")
    lose_tree(branch, delta)
    capsys.readouterr()
    prompt = review_now(branch, tmp_path, "VERDICT: clean")
    assert DELTA not in prompt
    assert f"focus starts at {opened[:12]}" in capsys.readouterr().out


def test_a_round_whose_diff_git_cannot_give_is_open(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    head = reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 3, "line_3 = 33\n")
    commit(branch, "fix")
    lose_tree(branch, head)
    log = fake_cli(tmp_path / "bin", "codex", "VERDICT: clean")
    assert challenge.challenge(branch, None, None) == 0
    prompt = str(json.loads(log.read_text())["argv"][-1])
    assert DELTA not in prompt
    assert "This is a closing round" not in prompt
    assert "list every fault you can prove" in prompt


def test_an_old_point_that_is_still_open_counts(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    (branch / "src/guard.py").write_text("def guard(value):\n    return value\n")
    output = "src/a.py:3 `must fix` the list is still read while it is empty\nVERDICT: findings"
    prompt = run(branch, tmp_path, "a helper that is not called yet", output)
    assert DELTA in prompt
    outcome, open_places, _ = counted(branch)
    assert outcome == "findings"
    assert open_places == ["src/a.py:3"]


def test_a_cut_delta_diff_needs_the_cut_read_line(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    path = branch / "src/a.py"
    path.write_text(path.read_text() + "".join(f"x_{n} = {n}\n" for n in range(3000)))
    commit(branch, "a long fix")
    fake_cli(tmp_path / "bin", "codex", "VERDICT: clean")
    assert challenge.challenge(branch, None, None) == 1
    assert "did not write `CUT FILES: all read`" in record_of(branch)["outcome"]
    path.write_text(path.read_text() + "y = 1\n")
    run(branch, tmp_path, "one more line", f"{challenge.CUT_READ}\nVERDICT: clean")
    assert record_of(branch)["outcome"] == "clean"


def test_a_delta_round_names_only_the_diff_since_the_last_review(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    last = reviewed(branch, tmp_path, monkeypatch)
    point = git(branch, "merge-base", "HEAD", "main")
    edit(branch, "src/a.py", 3, "line_3 = 33\n")
    prompt = run(branch, tmp_path, "fix", "VERDICT: clean")
    head = git(branch, "rev-parse", "HEAD")
    assert (
        f"the change since the last review: `git diff --no-ext-diff --no-renames --diff-algorithm=myers {last} {head}`"
        in prompt
    )
    assert f"`git diff {point} " not in prompt


SHARED = "".join(f"shared_{number} = {number}\n" for number in range(1, 11))


def on_main(branch: Path, name: str, text: str) -> None:
    git(branch, "checkout", "-q", "main")
    path = branch / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    commit(branch, f"main changes {name}")
    git(branch, "checkout", "-q", "feature")


def clean_review_of_shared(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, output: str
) -> str:
    """A first review of a branch that edits line 2 of a file that the base owns; the reviewed head."""
    monkeypatch.setenv("CLAUDECODE", "1")
    on_main(branch, "shared.py", SHARED)
    git(branch, "rebase", "-q", "main")
    edit(branch, "shared.py", 2, "shared_2 = 'branch'\n")
    edit(branch, "shared.py", 5, "shared_5 = 'branch'\n")
    run(branch, tmp_path, "the change", output)
    return git(branch, "rev-parse", "HEAD")


def test_placed_findings_by_origin(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    first = (
        "shared.py:2 must fix the first edit\n"
        "shared.py:5 must fix the second edit\n"
        "shared.py:9 must fix a base line\n"
        "shared.py:4 worth fixing the name\nVERDICT: findings"
    )
    clean_review_of_shared(branch, tmp_path, monkeypatch, first)
    shown = capsys.readouterr().out
    assert f"Placed must fix: 2 first change, 1 base.\n{ORIGINS}\n" in shown
    assert "made by a repair" not in shown
    assert record_of(branch)["origins"] == {"first_change": 2, "base": 1}
    edit(branch, "shared.py", 5, "shared_5 = 'repair'\n")
    commit(branch, "change one line")
    edit(branch, "shared.py", 7, "shared_7 = 'repair'\n")
    later = (
        "./shared.py:7 must fix the new line\n"
        "shared.py:3 must fix an unchanged line\n"
        "must fix the missing file\n" + first
    )
    run(branch, tmp_path, "repair another line", later)
    counts = (
        "Placed must fix: 2 made by a repair, 0 made by a join, 1 first change, 2 base."
    )
    shown = capsys.readouterr().out
    assert shown.splitlines().count(counts) == 1
    assert f"{counts}\n{ORIGINS}\n" in shown
    assert record_of(branch)["origins"] == {
        "repair": 2,
        "join": 0,
        "first_change": 1,
        "base": 2,
    }
    assert f"{challenge.NOT_COUNTED}shared.py:3" in counted(branch)[2]
    assert challenge_host.shown(branch, git(branch, "rev-parse", "HEAD")) == 1
    assert capsys.readouterr().out.splitlines().count(counts) == 1


def test_closing_points_after_the_base_moves(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setenv("CLAUDECODE", "1")
    output = (
        "gone.py:1 must fix the old value\n"
        "./app.py:1 must fix the read on the unchanged line\nVERDICT: findings"
    )
    (branch / "gone.py").write_text("old = 1\n")
    (branch / "app.py").write_text("value = 1\nadded = 2\n")
    run(branch, tmp_path, "change two files", output)
    on_main(branch, "gone.py", "old = 1\n")
    git(branch, "rebase", "-q", "main")
    capsys.readouterr()
    prompt = review_now(branch, tmp_path, output)
    outcome, points, text = counted(branch)
    assert points == ["app.py:1"]
    assert outcome == "findings"
    assert f"{challenge.NOT_COUNTED}gone.py:1" in text
    assert "gone.py" not in prompt
    assert "./app.py:1 must fix the read" in prompt
    assert "--- app.py (lines" in prompt
    assert (
        "Delta round: 1 lines of the last review are checked again"
        in capsys.readouterr().out
    )


def test_join_origins_after_rebase(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    clean_review_of_shared(
        branch,
        tmp_path,
        monkeypatch,
        "shared.py:2 must fix the first edit\nVERDICT: findings",
    )
    rebased_onto(branch, 9, "shared_9 = 90\n")
    shared = branch / "shared.py"
    shared.write_text("extra = 1\n" + shared.read_text())
    capsys.readouterr()
    output = (
        "shared.py:1 must fix the inserted line\n"
        "shared.py:10 must fix the new base line used by shared.py:1\n"
        "shared.py:9 must fix the old base line used by shared.py:1\n"
        "shared.py:3 must fix the branch line used by shared.py:1\nVERDICT: findings"
    )
    run(branch, tmp_path, "insert a line", output)
    assert (
        "Placed must fix: 1 made by a repair, 1 made by a join, 1 first change, 1 base."
        in capsys.readouterr().out
    )
    assert record_of(branch)["origins"] == {
        "repair": 1,
        "join": 1,
        "first_change": 1,
        "base": 1,
    }
    assert len(counted(branch)[1]) == 4
    assert record_of(branch)["covers"] == git(branch, "rev-parse", "main")


def test_unreadable_diff_does_not_invent_origins(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    head = reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 3, "line_3 = 33\n")
    commit(branch, "repair")
    lose_tree(branch, head)
    capsys.readouterr()
    review_now(branch, tmp_path, FIRST)
    assert (
        "Placed must fix: Git could not determine origins." in capsys.readouterr().out
    )
    assert counted(branch)[1] == ["src/a.py:3"]


OLD_FILE = "".join(f"old_{number} = {number}\n" for number in range(1, 6))
PATH_STATES = (
    "edited",
    "deleted",
    "old path of a rename",
    "new path of a rename",
    "untouched",
)
CHANGE_TIMES = {
    "before the last reviewed head": "before",
    "in a repair": "repair",
    "none": "none",
}


def test_a_finding_on_a_file_deleted_in_round_one_is_a_first_change(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("CLAUDECODE", "1")
    on_main(branch, "old.py", OLD_FILE)
    git(branch, "rebase", "-q", "main")
    (branch / "old.py").unlink()
    run(
        branch,
        tmp_path,
        "delete old.py",
        "old.py:2 must fix: a caller still reads it\nVERDICT: findings",
    )
    assert record_of(branch)["origins"] == {"first_change": 1, "base": 0}


def test_a_finding_on_a_file_a_repair_deleted_is_made_by_a_repair(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("CLAUDECODE", "1")
    on_main(branch, "old.py", OLD_FILE)
    git(branch, "rebase", "-q", "main")
    edit(branch, "old.py", 2, "old_2 = 'branch'\n")
    finding = "old.py:2 must fix: a caller still reads it\nVERDICT: findings"
    run(branch, tmp_path, "change old.py", finding)
    (branch / "old.py").unlink()
    run(branch, tmp_path, "delete old.py", finding)
    assert record_of(branch)["origins"] == {
        "repair": 1,
        "join": 0,
        "first_change": 0,
        "base": 0,
    }


def path_of(state: str, time: str) -> str:
    stem = state if state in {"edited", "deleted", "untouched"} else "renamed"
    new = "_new" if state == "new path of a rename" else ""
    return f"{stem}_{CHANGE_TIMES[time]}{new}.py"


def change_paths(branch: Path, short: str) -> None:
    edit(branch, f"edited_{short}.py", 2, "line_2 = 'changed'\n")
    (branch / f"deleted_{short}.py").unlink()
    git(branch, "mv", f"renamed_{short}.py", f"renamed_{short}_new.py")


AT_P, NOT_AT_P = "at the previous base", "not at the previous base"
AT_L, NOT_AT_L = "at the last reviewed head", "not at the last reviewed head"
DELETED_PATH_ROWS = {
    (AT_P, AT_L, "deleted"): ("deleted_repair.py", "repair"),
    (AT_P, AT_L, "old path of a rename"): ("renamed_repair.py", "repair"),
    (AT_P, NOT_AT_L, "deleted"): ("deleted_before.py", "first_change"),
    (AT_P, NOT_AT_L, "old path of a rename"): ("renamed_before.py", "first_change"),
    (NOT_AT_P, AT_L, "deleted"): ("both_deleted.py", "repair"),
    (NOT_AT_P, AT_L, "old path of a rename"): ("both_renamed.py", "repair"),
    (NOT_AT_P, NOT_AT_L, "deleted"): ("joined_deleted.py", "repair"),
    (NOT_AT_P, NOT_AT_L, "old path of a rename"): ("joined_renamed.py", "repair"),
    ("branch added", "a repair removed", "deleted"): ("branch_deleted.py", "repair"),
    ("branch added", "a repair removed", "old path of a rename"): (
        "branch_renamed.py",
        "repair",
    ),
    ("on the old base", "the base move removed", "deleted"): ("dropped.py", "base"),
}
FINDING_ON_DELETED = "deleted_before.py:2 must fix: x\nVERDICT: findings"
NO_JOIN_ROW = {
    (
        "only on the moved base",
        "the branch took neither a rebase nor a merge",
        "added",
    ): (
        "joined_deleted.py",
        "base",
    ),
}


def drop_paths(branch: Path, stem: str) -> None:
    (branch / f"{stem}_deleted.py").unlink()
    git(branch, "mv", f"{stem}_renamed.py", f"{stem}_renamed_new.py")


@pytest.mark.parametrize("join", ["rebase", "merge", "neither"])
def test_origin_of_each_path_state_and_change_time(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, join: str
) -> None:
    monkeypatch.setenv("CLAUDECODE", "1")
    git(branch, "checkout", "-q", "main")
    for short in CHANGE_TIMES.values():
        for stem in ("edited", "deleted", "renamed", "untouched"):
            (branch / f"{stem}_{short}.py").write_text(LINES)
    (branch / "dropped.py").write_text(LINES)
    commit(branch, "main adds the files")
    git(branch, "checkout", "-q", "feature")
    git(branch, "rebase", "-q", "main")
    change_paths(branch, "before")
    for name in ("both_deleted", "both_renamed", "branch_deleted", "branch_renamed"):
        (branch / f"{name}.py").write_text(LINES)
    run(
        branch,
        tmp_path,
        "change before the review",
        "edited_before.py:2 must fix: x\nVERDICT: findings",
    )
    last = git(branch, "rev-parse", "HEAD")
    git(branch, "checkout", "-q", "main")
    for name in ("joined_deleted", "joined_renamed", "both_deleted", "both_renamed"):
        (branch / f"{name}.py").write_text(LINES)
    (branch / "dropped.py").unlink()
    commit(branch, "the base move adds and removes files")
    git(branch, "checkout", "-q", "feature")
    if join != "neither":
        git(branch, join, "-q", "main")
    change_paths(branch, "repair")
    for stem in (
        ("both", "branch") if join == "neither" else ("joined", "both", "branch")
    ):
        drop_paths(branch, stem)
    table = NO_JOIN_ROW if join == "neither" else DELETED_PATH_ROWS
    head = commit(branch, "repair")
    point = git(branch, "merge-base", "HEAD", "main")
    rows = list(itertools.product(PATH_STATES, CHANGE_TIMES))
    found = {}
    for key, cited in [
        *((row, path_of(*row)) for row in rows),
        *((row, path) for row, (path, _) in table.items()),
    ]:
        text = f"{cited}:2 must fix: x\nVERDICT: findings"
        with counted_git() as starts:
            counts = challenge_tree.finding_origins(branch, (head, point), last, text)
        assert counts is not None
        assert len(starts) == (2 if join == "neither" else 3), starts
        found[key] = [kind for kind, number in counts.items() if number]
    with counted_git() as starts:
        challenge_tree.finding_origins(branch, (head, point), "", FINDING_ON_DELETED)
    assert len(starts) == 1, starts
    assert found == {row: [kind] for row, (_, kind) in table.items()} | {
        (state, time): [
            "base"
            if state == "untouched" or time == "none"
            else "repair"
            if time == "in a repair"
            else "first_change"
        ]
        for state, time in rows
    }


def rebased_onto(branch: Path, number: int, text: str) -> None:
    """The base changes one line of the shared file, and the branch is rebased onto it; a conflict stays for the test to resolve."""
    lines = SHARED.splitlines(keepends=True)
    lines[number - 1] = text
    on_main(branch, "shared.py", "".join(lines))
    subprocess.run(
        ["git", "rebase", "-q", "main"], cwd=branch, capture_output=True, check=False
    )


def resolve(
    branch: Path, monkeypatch: pytest.MonkeyPatch, base: dict[int, str]
) -> None:
    """End the rebase conflict on line 5 with a line that holds both sides, keeping the branch's line 2 and the `base` lines."""
    resolved = SHARED.splitlines(keepends=True)
    for number, text in {**base, 2: "shared_2 = 'branch'\n"}.items():
        resolved[number - 1] = text
    resolved[4] = "shared_5 = 'both'\n"
    (branch / "shared.py").write_text("".join(resolved))
    git(branch, "add", "shared.py")
    monkeypatch.setenv("GIT_EDITOR", "true")
    git(branch, "rebase", "--continue")


def test_a_round_after_a_clean_review_and_a_rebase_is_a_delta_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clean_review_of_shared(branch, tmp_path, monkeypatch, "VERDICT: clean")
    rebased_onto(branch, 9, "shared_9 = 90\n")
    head = git(branch, "rev-parse", "HEAD")
    assert challenge_carry.carried(branch, head) == {}
    output = (
        "shared.py:9 `must fix` the base change breaks the branch's read\n"
        "shared.py:2 `must fix` an unchanged branch line\n"
        "VERDICT: findings"
    )
    prompt = review_now(branch, tmp_path, output)
    assert DELTA in prompt
    assert NO_NEW_LINE in prompt
    assert "shared_9" not in prompt
    assert WHOLE not in prompt
    outcome, _, text = counted(branch)
    assert outcome == "clean"
    assert f"{challenge.NOT_COUNTED}shared.py:9" in text
    assert f"{challenge.NOT_COUNTED}shared.py:2" in text


def test_a_finding_on_a_resolved_conflict_line_counts(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clean_review_of_shared(branch, tmp_path, monkeypatch, "VERDICT: clean")
    rebased_onto(branch, 5, "shared_5 = 'base'\n")
    resolve(branch, monkeypatch, {})
    output = (
        "shared.py:5 `must fix` the resolution drops the base value\nVERDICT: findings"
    )
    prompt = review_now(branch, tmp_path, output)
    assert DELTA in prompt
    assert "shared.py:5: shared_5 = 'both'" in prompt
    outcome, open_places, _ = counted(branch)
    assert outcome == "findings"
    assert open_places == ["shared.py:5"]


def rebased_onto_base_files(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, last: str
) -> None:
    first_review_of_a(branch, tmp_path, monkeypatch, last)
    on_main(branch, ".hooks/challenge_host.py", "host = 1\n")
    on_main(branch, "base_code.py", "from src import a\nbase = a.line_1\n")
    git(branch, "rebase", "-q", "main")


@pytest.mark.parametrize("last", [FIRST, "VERDICT: clean"], ids=["findings", "clean"])
def test_a_rebase_onto_base_files_hunts_no_base_line(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    last: str,
) -> None:
    rebased_onto_base_files(branch, tmp_path, monkeypatch, last)
    if last != FIRST:
        assert carries(branch, monkeypatch, capsys)
        carries_as_a_same_change_rebase(branch)
        return
    head = git(branch, "rev-parse", "HEAD")
    assert challenge_carry.carried(branch, head) == {}
    output = (
        "base_code.py:2 `must fix` the base reads a missing name\n"
        ".hooks/challenge_host.py:1 `must fix` the host value is wrong\n"
        f"{FIRST if last == FIRST else 'VERDICT: findings'}"
    )
    prompt = review_now(branch, tmp_path, output)
    assert DELTA in prompt
    assert NO_NEW_LINE in prompt
    assert "base = a.line_1" not in prompt
    assert "host = 1" not in prompt
    outcome, open_places, text = counted(branch)
    assert f"{challenge.NOT_COUNTED}base_code.py:2" in text
    assert f"{challenge.NOT_COUNTED}.hooks/challenge_host.py:1" in text
    if last == FIRST:
        assert (outcome, open_places) == ("findings", ["src/a.py:3"])
    else:
        assert outcome == "clean"


def test_new_code_after_a_clean_delta_round_on_a_rebased_branch_gets_a_delta_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clean_review_of_shared(branch, tmp_path, monkeypatch, "VERDICT: clean")
    rebased_onto(branch, 9, "shared_9 = 90\n")
    review_now(branch, tmp_path, "VERDICT: clean")
    (branch / "later.py").write_text("later = 1\n")
    prompt = run(branch, tmp_path, "new code", "VERDICT: clean")
    assert DELTA in prompt
    assert "+later = 1" in prompt
    assert WHOLE not in prompt


def test_a_rebase_after_findings_with_no_place_gives_an_open_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clean_review_of_shared(
        branch, tmp_path, monkeypatch, "It breaks somewhere.\nVERDICT: findings"
    )
    rebased_onto(branch, 9, "shared_9 = 90\n")
    prompt = review_now(branch, tmp_path, "VERDICT: clean")
    assert DELTA not in prompt
    assert "This is the one open round" in prompt


def test_a_round_after_a_clean_review_and_new_code_is_a_delta_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    last = first_review_of_a(branch, tmp_path, monkeypatch, "VERDICT: clean")
    edit(branch, "src/a.py", 3, "line_3 = 33\n")
    output = (
        "src/a.py:5 `must fix` an old line that no change reaches\n"
        "src/a.py:3 `must fix` the new value is wrong\n"
        "VERDICT: findings"
    )
    prompt = run(branch, tmp_path, "one fix", output)
    head = git(branch, "rev-parse", "HEAD")
    assert DELTA in prompt
    assert (
        f"`git diff --no-ext-diff --no-renames --diff-algorithm=myers {last} {head}`"
        in prompt
    )
    assert WHOLE not in prompt
    outcome, open_places, text = counted(branch)
    assert (outcome, open_places) == ("findings", ["src/a.py:3"])
    assert f"{challenge.NOT_COUNTED}src/a.py:5" in text


def test_a_branch_that_merges_its_base_hunts_no_base_line(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    last = reviewed(branch, tmp_path, monkeypatch)
    on_main(branch, "base_code.py", "from src import a\nbase = a.line_1\n")
    git(branch, "merge", "-q", "--no-edit", "main")
    edit(branch, "src/a.py", 3, "line_3 = 33\n")
    output = (
        "base_code.py:2 `must fix` the base reads a missing name\nVERDICT: findings"
    )
    prompt = run(branch, tmp_path, "fix after the merge", output)
    assert DELTA in prompt
    assert f"since the last review at {last}" in prompt
    assert "src/a.py:3: line_3 = 33" in prompt
    assert "base = a.line_1" not in prompt
    outcome, _, text = counted(branch)
    assert outcome == "clean"
    assert f"{challenge.NOT_COUNTED}base_code.py:2" in text


def test_a_must_fix_in_a_file_with_a_non_ascii_name_counts(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    (branch / "src/caf\u00e9.py").write_text("value = 1\n")
    output = "src/caf\u00e9.py:1 `must fix` the value is wrong\nVERDICT: findings"
    run(branch, tmp_path, "a new file", output)
    outcome, open_places, _ = counted(branch)
    assert (outcome, open_places) == ("findings", ["src/caf\u00e9.py:1"])


def test_a_changed_file_whose_name_no_finding_can_cite_gives_an_open_round(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    (branch / "src/my notes.py").write_text("value = 1\n")
    output = "src/my notes.py:1 `must fix` the value is wrong\nVERDICT: findings"
    prompt = run(branch, tmp_path, "a new file", output)
    assert DELTA not in prompt
    assert record_of(branch)["outcome"] == "findings"


@pytest.mark.parametrize("second", [False, True], ids=["alone", "beside-a-finding"])
@pytest.mark.parametrize("mark", ["", "`"], ids=["bare", "backticks"])
def test_a_must_fix_in_backticks_after_a_bracketed_changed_place_keeps_the_delta_round_at_findings(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    mark: str,
    second: bool,
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 4, "line_4 = drop(4)\n")
    output = (
        f"(src/a.py:4) {mark}must fix{mark} the new call drops the result\n"
        + ("src/a.py:3 worth fixing redundant check\n" if second else "")
        + "VERDICT: findings"
    )
    prompt = run(branch, tmp_path, "a new call", output)
    assert DELTA in prompt
    outcome, open_places, _ = counted(branch)
    assert outcome == "findings"
    assert challenge.UNPLACED_MUST_FIX in open_places


BASE_LINES = (
    "base_code.py:2 `must fix` the base reads a missing name\n"
    ".hooks/challenge_host.py:1 `must fix` the host value is wrong\n"
)


def test_a_base_review_input_and_a_new_branch_commit_hunt_only_the_branch_line(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    first_review_of_a(branch, tmp_path, monkeypatch, FIRST)
    on_main(branch, ".hooks/challenge_host.py", "host = 1\n")
    on_main(branch, "base_code.py", "from src import a\nbase = a.line_1\n")
    git(branch, "rebase", "-q", "main")
    edit(branch, "src/a.py", 5, "line_5 = 55\n")
    output = (
        f"src/a.py:5 `must fix` the new value is wrong\n{BASE_LINES}VERDICT: findings"
    )
    prompt = run(branch, tmp_path, "new branch code", output)
    assert DELTA in prompt
    assert "src/a.py:5: line_5 = 55" in prompt
    assert "base = a.line_1" not in prompt
    assert "host = 1" not in prompt
    outcome, open_places, text = counted(branch)
    assert (outcome, open_places) == ("findings", ["src/a.py:5"])
    assert f"{challenge.NOT_COUNTED}base_code.py:2" in text
    assert f"{challenge.NOT_COUNTED}.hooks/challenge_host.py:1" in text


def test_a_base_review_input_and_a_conflict_hunt_only_the_resolved_branch_line(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clean_review_of_shared(branch, tmp_path, monkeypatch, "VERDICT: clean")
    on_main(branch, ".hooks/challenge_host.py", "host = 1\n")
    base = {9: "shared_9 = 90\n"}
    lines = SHARED.splitlines(keepends=True)
    lines[4], lines[8] = "shared_5 = 'base'\n", base[9]
    on_main(branch, "shared.py", "".join(lines))
    subprocess.run(
        ["git", "rebase", "-q", "main"], cwd=branch, capture_output=True, check=False
    )
    resolve(branch, monkeypatch, base)
    output = (
        "shared.py:5 `must fix` the resolution drops the base value\n"
        "shared.py:9 `must fix` the base value is too large\n"
        ".hooks/challenge_host.py:1 `must fix` the host value is wrong\n"
        "VERDICT: findings"
    )
    prompt = review_now(branch, tmp_path, output)
    assert DELTA in prompt
    assert "shared.py:5: shared_5 = 'both'" in prompt
    assert "shared_9 = 90" not in prompt
    assert "host = 1" not in prompt
    outcome, open_places, text = counted(branch)
    assert (outcome, open_places) == ("findings", ["shared.py:5"])
    assert f"{challenge.NOT_COUNTED}shared.py:9" in text
    assert f"{challenge.NOT_COUNTED}.hooks/challenge_host.py:1" in text


@pytest.mark.parametrize("remade", ["reset", "created again"])
def test_a_branch_made_again_gets_a_first_open_round(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    remade: str,
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    git(branch, "checkout", "-q", "main")
    if remade == "reset":
        git(branch, "checkout", "-q", "-B", "feature", "main")
    else:
        git(branch, "branch", "-q", "-D", "feature")
        git(branch, "checkout", "-q", "-b", "feature", "main")
    (branch / "src").mkdir(exist_ok=True)
    (branch / "src/again.py").write_text("again = 1\n")
    output = "src/again.py:1 `must fix` the value is wrong\nVERDICT: findings"
    capsys.readouterr()
    prompt = run(branch, tmp_path, "the branch made again", output)
    assert DELTA not in prompt
    assert "This is the one open round" in prompt
    assert "the list is read while it is empty" not in prompt
    assert "Earlier reviews passed: 0;" in capsys.readouterr().out
    assert record_of(branch)["outcome"] == "findings"


@pytest.mark.parametrize("name", ["docs/guide.md", "AGENTS.md"])
def test_a_must_fix_on_a_changed_markdown_or_rule_line_counts(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, name: str
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    path = branch / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("# Guide\n\n- Run the delta check before each push.\n")
    output = f"{name}:3 `must fix` the rule names a check that does not exist\nVERDICT: findings"
    prompt = run(branch, tmp_path, "a rule line", output)
    assert DELTA in prompt
    outcome, open_places, _ = counted(branch)
    assert (outcome, open_places) == ("findings", [f"{name}:3"])


@pytest.mark.parametrize("new", [False, True], ids=["no-new-line", "new-line"])
def test_a_delta_round_after_a_rebase_names_the_list_of_new_branch_lines(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, new: bool
) -> None:
    clean_review_of_shared(branch, tmp_path, monkeypatch, "VERDICT: clean")
    rebased_onto(branch, 9, "shared_9 = 90\n")
    if new:
        (branch / "later.py").write_text("later = 1\n")
        commit(branch, "new code")
    prompt = review_now(branch, tmp_path, "VERDICT: clean")
    assert DELTA in prompt
    assert "the diff since that review" not in prompt
    assert "the list of branch lines that are new since that review" in prompt
    hunt = "Then hunt openly in the branch lines that the bundle lists as new"
    none = "No branch line is new since that review: check the earlier points only"
    assert (hunt in prompt, none in prompt) == (new, not new)


def test_a_delta_round_after_a_rebase_with_thousands_of_new_files_gives_their_count_and_the_command(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clean_review_of_shared(branch, tmp_path, monkeypatch, "VERDICT: clean")
    on_main(branch, "base_only.py", "base = 1\n")
    rebased_onto(branch, 9, "shared_9 = 90\n")
    for index in range(5000):
        (branch / f"module_{index:04}.py").write_text(f"value = {index}\n")
    commit(branch, "new code")
    prompt = review_now(branch, tmp_path, f"{challenge.CUT_READ}\nVERDICT: clean")
    assert DELTA in prompt
    assert len(prompt.encode()) < challenge_bundle.PROMPT_LIMIT_BYTES
    note = next(line for line in prompt.splitlines() if line.startswith("[diff cut"))
    form = r"\[diff cut at \d+ bytes; it cuts or leaves out (\d+) files; `(.+)` lists them\]"
    found = re.fullmatch(form, note)
    assert found, note
    assert 4000 < int(found[1]) < 5000
    names = (f"module_{index:04}.py" for index in range(5000))
    left = next(name for name in names if f"\n{name}:1: " not in prompt)
    listing = git(branch, *shlex.split(found[2])[1:])
    assert left in listing
    assert "base_only.py" not in listing
