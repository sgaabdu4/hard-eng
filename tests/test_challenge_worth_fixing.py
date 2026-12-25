"""Only a `must fix` point blocks: a round whose open points are all `worth fixing` is clean and prints them as follow-ups (#1533)."""

import json
from pathlib import Path

import challenge
import challenge_bundle
import challenge_host
import challenge_label
import pytest
from conftest import git
from test_challenge import big, record_of
from test_challenge_closing_scope import save_checked_review
from test_challenge_delta_round import counted, edit, reviewed, run
from test_challenge_host import ASKER, PLAIN, session
from test_join_review_workflow import find_join_error, refreshed_join

FOLLOW_UP = (
    "Not blocking: record each `worth fixing` point below as a follow-up after the merge. A repair now makes this review, the captures and the look record old.\n"
    "src/a.py:3 `worth fixing` a fallback that the outcome does not need"
)
WORTH = "src/a.py:3 `worth fixing` a fallback that the outcome does not need\nVERDICT: findings"
BOTH = (
    "src/a.py:3 `must fix` the list is read while it is empty\n"
    "src/b.py:9 the same read\n"
    "src/c.py:12 `worth fixing` a fallback that the outcome does not need\n"
    "VERDICT: findings"
)


def first(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, output: str
) -> str:
    """A first open review by a stand-in reviewer that prints `output`; the reviewed head."""
    monkeypatch.setenv("CLAUDECODE", "1")
    (branch / "src").mkdir()
    (branch / "src/a.py").write_text("value = 1\n")
    run(branch, tmp_path, "the change", output)
    return git(branch, "rev-parse", "HEAD")


@pytest.mark.parametrize("in_session", [True, False])
def test_finished_review_shows_blockers_before_follow_ups(
    branch: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    in_session: bool,
) -> None:
    big(branch)
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    blocker = "src/a.py:10 must fix The check returns too early."
    follow_up = "src/b.py:20 worth fixing The import can move into the branch."
    text = f"{blocker}\n{follow_up}\nVERDICT: findings"
    challenge.save(branch, (head, point), "codex", ("findings", text), closing=[])
    capsys.readouterr()
    session(monkeypatch, ASKER if in_session else {})
    code = challenge_host.host_review(branch, None, "claude", PLAIN)
    assert capsys.readouterr().out == (
        f"Independent review by codex at {head}: findings\n"
        f"Reviewer output: {challenge.store(branch, head).with_suffix('.txt')}\n"
        "Blocking: 1 must fix point is open. Fix or decline each one:\n"
        f"{blocker}\n{challenge.NOT_BLOCKING}\n{follow_up}\n"
        "Placed must fix: 0 first change, 1 base.\n"
        f"{challenge_label.ORIGINS}\n{challenge_label.FIX_RULES}\n"
    )
    assert code == 1


def test_a_round_with_only_worth_fixing_points_is_clean_and_prints_them(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    head = first(branch, tmp_path, monkeypatch, WORTH)
    shown = capsys.readouterr().out
    outcome, open_places, text = counted(branch)
    assert outcome == "clean"
    assert open_places == []
    assert shown.endswith(f"{FOLLOW_UP}\n")
    session(monkeypatch, ASKER)
    assert challenge_host.host_review(branch, None, None, PLAIN) == 0
    assert capsys.readouterr().out == (
        f"Independent review by codex at {head}: clean\n"
        f"Reviewer output: {challenge.store(branch, head).with_suffix('.txt')}\n"
        f"{FOLLOW_UP}\n"
    )
    assert text == f"{FOLLOW_UP}\nVERDICT: clean\n"
    assert text.endswith("VERDICT: clean\n")
    big = (False, "a big change")
    assert challenge.shipping_note(branch, head, verdict=big) == (
        "Independent review by codex: clean"
    )
    assert isinstance(challenge.checked_review(branch, head, verdict=big), dict)


def test_a_round_with_a_must_fix_and_a_worth_fixing_point_has_findings(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    head = first(branch, tmp_path, monkeypatch, BOTH)
    outcome, open_places, _ = counted(branch)
    assert outcome == "findings"
    assert open_places == ["src/a.py:3", "src/b.py:9"]
    assert capsys.readouterr().out.endswith(
        "Blocking: 2 must fix points are open. Fix or decline each one:\n"
        f"{BOTH.splitlines()[0]}\n{BOTH.splitlines()[1]}\n"
        f"{challenge.NOT_BLOCKING}\n{BOTH.splitlines()[2]}\n"
        "Placed must fix: 0 first change, 2 base.\n"
        f"{challenge_label.ORIGINS}\n{challenge_label.FIX_RULES}\n"
    )
    with pytest.raises(ValueError, match=r"answers: src/a\.py:3, src/b\.py:9\. "):
        challenge.shipping_note(branch, head, verdict=(False, "a big change"))


def test_a_delta_round_whose_new_point_is_worth_fixing_is_clean(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed(branch, tmp_path, monkeypatch)
    edit(branch, "src/a.py", 3, "line_3 = 3\nguard = values or None\n")
    run(branch, tmp_path, "fix", WORTH.replace("src/a.py:3", "src/a.py:4"))
    outcome, open_places, text = counted(branch)
    assert outcome == "clean"
    assert open_places == []
    assert challenge_bundle.NOT_BLOCKING in text


def test_a_join_closing_round_whose_open_point_is_worth_fixing_is_clean(
    tmp_path: Path,
) -> None:
    root, app = find_join_error(tmp_path)
    develop, head = refreshed_join(root, app, None)
    assert "This is a closing round" in challenge.prompt_for(root, develop, head)
    _, scope = challenge.covered_point(root, None, head)
    worth = "app.py:1 `worth fixing` the new name reads oddly"
    save_checked_review(root, (head, scope), f"{worth}\nVERDICT: findings")
    record = json.loads(challenge.store(root, head).with_suffix(".json").read_text())
    assert (record["outcome"], record["closing"]) == ("clean", "yes")
    assert Path(record["output"]).read_text() == (
        f"{challenge_bundle.NOT_BLOCKING}\n{worth}\nVERDICT: clean\n"
    )


MIGRATION = "must fix The migration is missing."
ROLLBACK = "must fix The rollback step is missing."
PLACED = "src/a.py:10 must fix The check returns too early."


@pytest.mark.parametrize(
    ("review", "expected", "unplaced"),
    [
        (f"{MIGRATION}\n{ROLLBACK}", f"{MIGRATION}\n{ROLLBACK}", True),
        (f"{MIGRATION}\n{PLACED}", f"{PLACED}\n{MIGRATION}", True),
        (f"{challenge.NOT_COUNTED}{MIGRATION}\n{PLACED}", PLACED, False),
        (f"{challenge.NOT_COUNTED}my notes.py:2 {ROLLBACK}\n{PLACED}", PLACED, False),
    ],
    ids=["two-unplaced", "placed-first", "not-counted", "not-counted-spaced-path"],
)
def test_blocking_lines_without_a_place(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    review: str,
    expected: str,
    unplaced: bool,
) -> None:
    text = f"{review}\nVERDICT: findings"
    head = first(branch, tmp_path, monkeypatch, text)
    heading = (
        "Blocking: 2 must fix points are open. Fix or decline each one:"
        if expected != PLACED
        else "Blocking: 1 must fix point is open. Fix or decline each one:"
    )
    header = f"Reviewer output: {challenge.store(branch, head).with_suffix('.txt')}\n"
    assert capsys.readouterr().out.partition(header)[2] == (
        f"{heading}\n{expected}\n"
        f"Placed must fix: 0 first change, {int(PLACED in expected)} base.\n"
        f"{challenge_label.ORIGINS}\n{challenge_label.FIX_RULES}\n"
    )
    assert challenge.unplaced_must_fix(text) is unplaced


def test_a_must_fix_with_no_place_keeps_the_round_at_findings(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    output = (
        "`must fix` The cache is never cleared.\n"
        "src/a.py:3 `worth fixing` a fallback that the outcome does not need\n"
        "VERDICT: findings"
    )
    head = first(branch, tmp_path, monkeypatch, output)
    assert capsys.readouterr().out.endswith(
        f"Reviewer output: {challenge.store(branch, head).with_suffix('.txt')}\n"
        "Blocking: 1 must fix point is open. Fix or decline each one:\n"
        "`must fix` The cache is never cleared.\n"
        f"{FOLLOW_UP}\nPlaced must fix: 0 first change, 0 base.\n"
        f"{challenge_label.ORIGINS}\n{challenge_label.FIX_RULES}\n"
    )
    outcome, open_places, _ = counted(branch)
    assert outcome == "findings"
    assert open_places == [challenge.UNPLACED_MUST_FIX]


def test_a_finding_line_with_no_weight_blocks(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    output = (
        "src/a.py:3 `worth fixing` a fallback that the outcome does not need\n"
        "src/b.py:9 the list is read while it is empty\n"
        "VERDICT: findings"
    )
    first(branch, tmp_path, monkeypatch, output)
    outcome, open_places, _ = counted(branch)
    assert outcome == "findings"
    assert open_places == ["src/b.py:9"]


@pytest.mark.parametrize(
    ("line", "blocks"),
    [
        ('src/a.py:3: worth fixing: an unclear name; this is not a "must fix".', False),
        ("- `src/a.py:3` `worth fixing` the plan says `must fix` for it", False),
        ("src/a.py:3-7 **worth fixing** no must fix: the name", False),
        ("src/a.py:3 the name is unclear, worth fixing", False),
        ("src/a.py:3 the list is read while it is empty", True),
        ("src/a.py:3 must fix: more than worth fixing", True),
        ("src/a.py:3 `worth fixing` / `must fix`: the name", True),
        ("src/a.py:3 worth fixing or must fix: the name", True),
        ("src/a.py:3 a crash, first worth fixing and now must fix", True),
        ("src/a.py:3 worth fixing: a name. `src/b.py:9` must fix: a crash", True),
        ("src/a.py:3 worth fixing: a name. src/b.py:9-12 must fix: a crash", True),
        ("src/a.py:3 — worth fixing — a name; `b.py:9` — must fix — a crash", True),
        ("src/a.py:3 worth fixing: a name; src/b.py:9, must fix: a crash", True),
        ("src/a.py:3 | worth fixing | a name | src/b.py:9 | must fix | a crash", True),
        ('src/a.py:3 worth fixing: a name; "src/b.py:9" "must fix" a crash', True),
        ("src/a.py:3 worth fixing: a name; src/b.py:9 is a must fix: a crash", True),
        ("src/a.py:3 worth fixing: a name; src/b.py:9–12 must fix: a crash", True),
        ("src/a.py:3 worth fixing: a name; src/b.py:9, 12 must fix: a crash", True),
        ("src/a.py:3 worth fixing: a name; Must fix: src/b.py:9 a crash", True),
        ("src/a.py:3 worth fixing: a name; must fix a crash at src/b.py:9-12", True),
        ("src/a.py:3 worth fixing: a name; must fix (src/日本.py:9) a crash", True),
        ("src/a.py:3 worth fixing: a name; [src/b.py:9](b.py) must fix: a crash", True),
        ("src/a.py:3 worth fixing: a name, as in src/b.py:9", False),
        ('src/a.py:3 worth fixing: rule 2: 3 lines quote "must fix"', False),
    ],
)
def test_the_first_label_after_the_place_decides_whether_a_line_blocks(
    line: str, blocks: bool
) -> None:
    [(place, found, counted_as)] = challenge.finding_lines(line)
    assert (place, found, counted_as) == ("src/a.py:3", line, blocks)


@pytest.mark.parametrize(
    ("origins", "line"),
    [
        ("absent", ""),
        (None, "Placed must fix: Git could not determine origins.\n"),
    ],
)
def test_an_old_record_prints_no_origins_and_a_git_failure_keeps_its_line(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    origins: str | None,
    line: str,
) -> None:
    point = "src/a.py:3 `must fix` the list is read while it is empty"
    head = first(branch, tmp_path, monkeypatch, f"{point}\nVERDICT: findings")
    record: dict[str, object] = {
        key: value for key, value in record_of(branch).items() if key != "origins"
    }
    if origins is None:
        record["origins"] = None
    capsys.readouterr()
    assert challenge.say_fix(branch, head, record) == 1
    assert capsys.readouterr().out == (
        "Blocking: 1 must fix point is open. Fix or decline each one:\n"
        f"{point}\n{line}{challenge_label.FIX_RULES}\n"
    )
