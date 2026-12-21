"""The review ends in few rounds: the reviewer lists every fault and one mistake in several places once, asks what the outcome does not need, and the working session fixes every place and adds no machinery."""

import re
import shlex
from pathlib import Path

import challenge
import challenge_bundle
import challenge_host
import pytest
from conftest import commit, fake_cli, git
from test_challenge import (
    FINDING,
    assert_review_code,
    big,
    first_review,
    prompt_of,
    prompt_sent,
    record_of,
    repair,
)
from test_challenge_closing_scope import save_checked_review
from test_challenge_host import ASKER, CODEX, asked, session
from test_ship_review_findings import declined_plan, review_with

PLACES = (
    "1. src/a.py:3 `must fix` the list is read while it is empty\n"
    "src/b.py:9 the same read\n"
    "- `src/c.py:12` `worth fixing` a fallback that the outcome does not need\n"
    "VERDICT: findings"
)
REPAIR_RULES = (
    "Verify each finding against source first: a real one is a fault that the source "
    "shows and real use can reach, a project rule that the source breaks, or a part "
    "that the source shows the intended outcome does not need. `must fix` needs a fix or a "
    "decline; a `worth fixing` point does not block, so record it as a follow-up after "
    "the merge. In this round, fix or decline each listed `must fix` point. Name each "
    "mistake that you fix, then fix every place in the change that has it, also a place "
    "that the reviewer did not cite: each place, or once in the code they share. Remove "
    "dead code, and make no other repair. Add no new behaviour beyond the intended "
    "outcome, and do no rebase onto an unmerged branch. A finding can cite a line that "
    "this change did not change. If the base gives the same fault with no part of this "
    "change and no check reports it, decline the finding in a `Review declined` line with that evidence. Report "
    "that base fault to the user as its own task; it does not block this change. If this "
    "change made the fault reachable, fix the change. Fix a fault in a part that "
    "the intended outcome needs with the smallest correct change: a check in the "
    "faulty code and a test are fine, and a new mode, option, fallback or stored "
    "state is not. When the smallest correct fix would need one of those, or the "
    "intended outcome does not need the part that holds the fault, remove the part "
    "that holds the fault or ask the user. When you cannot tell whether the outcome "
    "needs a part, keep it and ask the user. After a fix, trace the failing case and "
    "the normal path through each changed function and its callers, and remove what "
    "the fix left unused. For a finding that is disproved, outside a heuristic's "
    "documented scope, or that the user chose not to repair, add `Review declined: "
    "<file:line> <finding> :: <reason>` to a plan this branch changes, with every "
    "file:line of the finding before the `::`. For an owner's product choice, add one "
    "`Decision: <choice> — <the owner's words and a date>` line to the plan's "
    "ux_reference section instead; a finding that cites that line (`<plan>:<line>`) "
    "is answered by it."
)
MOVE_LIMIT = (
    "The repeated-file check compares the file names of two reviews in a row. "
    "It cannot see the same fault after the fault moves to another file."
)


def repeated_text(files: str) -> str:
    return (
        f"These files had a `must fix` in this review and in the review before it: {files}. "
        "Stop case repairs in these files: a case repair is one fix for one example. "
        "Find the cause that those findings share. Write one rule for it: which inputs "
        "change, and what each of them gives; every other input as on the base. List the "
        "counterexamples: the examples that beat the earlier fixes. Prove the rule with "
        "one generated table. Its rows are the counterexamples, the edges of the rule and "
        "inputs outside the rule. Expected values for an intended change come from the "
        "requirement. All other expected values come from a run of the same inputs on the "
        "base branch. For a part that the base lacks, each expected value comes from the "
        "requirement. A finding in these files that does not share the cause gets its own "
        "fix, as usual. If no rule fits, remove the added part, or ask the user if the "
        f"outcome needs it. {MOVE_LIMIT}"
    )


def test_the_reviewer_reads_the_whole_change_and_reports_one_mistake_in_several_places_once(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    prompt = prompt_sent(branch, tmp_path, monkeypatch)
    assert "list every fault you can prove, not only the first" in prompt
    assert "a sequence of calls or inputs that real use can reach" in prompt
    assert "name the mistake and list every place" in prompt
    assert "Faults that need different fixes are separate findings" in prompt
    assert "Begin each finding with its file:line, then `must fix`" in prompt
    assert (
        "Each further place or fault that a finding lists starts its own line with its file:line"
        in prompt
    )


def test_the_reviewer_asks_which_parts_the_outcome_does_not_need(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    prompt = prompt_sent(branch, tmp_path, monkeypatch)
    assert (
        "each part that the change adds and the intended outcome does not need, even when it works"
        in prompt
    )
    assert "its remedy is to remove it" in prompt
    assert "still give the fault and its trigger" in prompt
    assert "not a repair that keeps the part" in prompt


def next_round(branch: Path, tmp_path: Path, value: int, output: str = FINDING) -> Path:
    """One more commit, a fix to the cited file, and one more review of it; the log of the reviewer program."""
    repair(branch, value)
    log = fake_cli(tmp_path / "bin", "codex", output)
    assert_review_code(branch, challenge.challenge(branch, None, None))
    return log


NEW = "src/z.py:1 `must fix` a fault that no earlier review named\n"


def test_the_reviewer_sorts_each_point_and_leaves_out_the_remote_and_the_unneeded(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    prompt = prompt_sent(branch, tmp_path, monkeypatch)
    assert "This is the one open round for this change" in prompt
    assert "decide which of three kinds it is" in prompt
    assert "two sessions that act in the same second" in prompt
    assert "a case that does not fail in normal work; leave it out" in prompt
    assert "needs no fix and no answer" in prompt
    assert "the outcome does not need is no such point: it is real" in prompt
    assert "a rare one counts" not in prompt


def test_the_round_after_findings_only_checks_the_points_of_the_last_review(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    first_review(branch, tmp_path, monkeypatch)
    prompt = prompt_of(next_round(branch, tmp_path, 4, "VERDICT: clean"))
    assert "This is a delta round" in prompt
    assert "A new point with no changed file:line on its line does not count" in prompt
    assert "src/a.py:3 breaks when the list is empty" in prompt
    assert "sort it again into the three kinds" in prompt
    assert "stays open until it is removed or declined" in prompt
    assert "list every new fault that you can prove in those lines" in prompt
    assert "Read the whole change" not in prompt


def test_a_new_point_in_a_closing_round_is_not_counted_and_the_round_is_clean(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    first_review(branch, tmp_path, monkeypatch)
    next_round(branch, tmp_path, 4, NEW + "VERDICT: findings")
    record = record_of(branch)
    text = Path(record["output"]).read_text()
    assert record["outcome"] == "clean"
    assert f"{challenge.NOT_COUNTED}src/z.py:1" in text
    assert text.endswith("VERDICT: clean\n")
    note = challenge.shipping_note(branch, git(branch, "rev-parse", "HEAD"))
    assert note == "Independent review by codex: clean, closing round"


def test_a_point_that_is_still_open_keeps_the_closing_round_at_findings(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    first_review(branch, tmp_path, monkeypatch)
    next_round(branch, tmp_path, 4, NEW + FINDING)
    record = record_of(branch)
    head = git(branch, "rev-parse", "HEAD")
    assert record["outcome"] == "findings"
    assert challenge.unanswered_findings(branch, record, head) == ["src/a.py:3"]


@pytest.mark.parametrize(
    "place", ["app/orders/[id]/page.tsx:42", "app/(shop)/cart/page.tsx:7"]
)
def test_a_point_on_a_route_path_is_checked_again_and_a_decline_answers_it(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, place: str
) -> None:
    point = f"{place} `must fix` the page reads a missing order\nVERDICT: findings"
    first_review(branch, tmp_path, monkeypatch, point)
    next_round(branch, tmp_path, 4, point)
    record = record_of(branch)
    head = git(branch, "rev-parse", "HEAD")
    assert challenge.unanswered_findings(branch, record, head) == [place]
    declined_plan(branch, f"{place} the missing order :: the route guards it")
    head = git(branch, "rev-parse", "HEAD")
    assert challenge.unanswered_findings(branch, record, head) == []


@pytest.mark.parametrize("first", [FINDING, "VERDICT: clean"])
def test_a_second_run_at_the_same_commit_shows_its_review_and_starts_no_reviewer(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    first: str,
) -> None:
    first_review(branch, tmp_path, monkeypatch, first)
    log = fake_cli(tmp_path / "bin", "codex", NEW + "VERDICT: findings")
    log.unlink()
    capsys.readouterr()
    code = challenge_host.host_review(branch, None, None, (True, "", ""))
    assert code == (1 if first == FINDING else 0)
    assert not log.exists()
    assert f"Independent review by codex at {git(branch, 'rev-parse', 'HEAD')}" in (
        capsys.readouterr().out
    )


def test_a_closing_round_gets_the_whole_last_review_and_every_point_of_a_cut_one(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    steps = "It fails when f() is called twice.\n"
    first = f"src/a.py:3 `must fix` the list is empty\n{steps}VERDICT: findings"
    first_review(branch, tmp_path, monkeypatch, first)
    assert steps in prompt_of(next_round(branch, tmp_path, 4, first))
    long = f"{'x' * 100_000}\nsrc/b.py:9 `must fix` a late point\nVERDICT: findings"
    next_round(branch, tmp_path, 5, long.replace("src/b.py:9", "src/a.py:3"))
    prompt = prompt_of(next_round(branch, tmp_path, 6, "VERDICT: clean"))
    assert "That review is cut for size. Its points: src/a.py:3" in prompt


@pytest.mark.parametrize("first", ["It breaks somewhere.\nVERDICT: findings"])
def test_the_round_after_a_clean_review_or_after_points_with_no_place_is_open(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, first: str
) -> None:
    first_review(branch, tmp_path, monkeypatch, first)
    prompt = prompt_of(next_round(branch, tmp_path, 4, "VERDICT: clean"))
    assert "This is a closing round" not in prompt
    assert "list every fault you can prove" in prompt
    assert "A review that ended clean settled every point before it" in prompt


@pytest.mark.parametrize("files", [("a.py",), ("a.py", "more.py")])
def test_consecutive_findings_name_each_repeated_file(
    branch: Path, capsys: pytest.CaptureFixture[str], files: tuple[str, ...]
) -> None:
    point = git(branch, "rev-parse", "main")
    for number in range(1, 4):
        for name in (*files, "other.py"):
            (branch / name).write_text(f"value = {number + 1}\n")
        head = commit(branch, f"change {number}")
        prefix = "./" if number == 1 else ""
        text = "\n".join(
            [
                *(f"{prefix}{name}:1 must fix the value" for name in reversed(files)),
                "other.py:1 worth fixing the name",
                "VERDICT: findings",
            ]
        )
        save_checked_review(branch, (head, point), text)
        shown = capsys.readouterr().out
        if number == 1:
            assert "Stop case repairs" not in shown
            continue
        assert (
            f"This change has had {number} review rounds with findings. "
            + repeated_text(", ".join(files))
            + "\n"
        ) in shown
        assert "does the intended outcome need the part" not in shown
    for name in (*files, "other.py"):
        (branch / name).unlink()
    head = commit(branch, "remove the added part")
    save_checked_review(branch, (head, point), "VERDICT: clean")
    assert record_of(branch)["outcome"] == "clean"


@pytest.mark.parametrize("middle", ["other", "clean", "carry"])
def test_separate_findings_keep_general_advice(
    branch: Path, capsys: pytest.CaptureFixture[str], middle: str
) -> None:
    point = git(branch, "rev-parse", "main")
    names = ("a", "b", "c") if middle == "other" else ("a", "b", "a")
    shown = ""
    for number, name in enumerate(names):
        (branch / f"{name}.py").write_text(f"value = {number}\n")
        head = commit(branch, f"change {number}")
        clean = number == 1 and middle != "other"
        result = (
            "VERDICT: clean"
            if clean
            else f"{name}.py:1 must fix the value\nVERDICT: findings"
        )
        save_checked_review(branch, (head, point), result)
        if clean and middle == "carry":
            (branch / "PLAN.md").write_text("# Plan\n")
            carried = commit(branch, "plan only")
            assert challenge_host.shown(branch, carried) == 0
            assert record_of(branch)["carried_from"] == head
        shown = capsys.readouterr().out
        assert "Stop case repairs" not in shown
    total = 3 if middle == "other" else 2
    assert f"This change has had {total} review rounds with findings." in shown
    assert "does the intended outcome need the part" in shown


def test_repair_scope(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    first_review(
        branch,
        tmp_path,
        monkeypatch,
        "extra.py:1 must fix the value\nVERDICT: findings",
    )
    assert f"\n{REPAIR_RULES}\n" in capsys.readouterr().out
    (branch / "extra.py").write_text("value = 3\n")
    commit(branch, "correct the value")
    fake_cli(tmp_path / "bin", "codex", "VERDICT: clean")
    assert challenge.challenge(branch, None, None) == 0
    assert record_of(branch)["outcome"] == "clean"


def test_move_to_another_file_states_the_limit(
    branch: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    point = git(branch, "rev-parse", "main")
    (branch / "old.py").write_text("value = 2\n")
    first = commit(branch, "add a check")
    save_checked_review(
        branch, (first, point), "old.py:1 must fix the check\nVERDICT: findings"
    )
    git(branch, "mv", "old.py", "new.py")
    head = commit(branch, "move the check")
    capsys.readouterr()
    save_checked_review(
        branch, (head, point), "new.py:1 must fix the check\nVERDICT: findings"
    )
    shown = capsys.readouterr().out
    assert f"add no more code to it. {MOVE_LIMIT}\n" in shown
    assert "Stop case repairs" not in shown


def test_findings_tell_the_working_session_to_fix_every_place_and_add_no_machinery(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    first_review(branch, tmp_path, monkeypatch)
    shown = capsys.readouterr().out
    assert "Verify each finding against source first" in shown
    assert "fix every place in the change that has it" in shown
    assert "a check in the faulty code and a test are fine" in shown
    assert "a new mode, option, fallback or stored state is not" in shown
    assert "every file:line of the finding before the `::`" in shown
    assert (
        "`must fix` needs a fix or a decline; a `worth fixing` point does not block"
        in shown
    )
    assert "cannot tell whether the outcome needs a part, keep it" in shown
    assert "review rounds with findings" not in shown


def test_the_second_round_with_findings_asks_whether_the_part_is_needed(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    first_review(branch, tmp_path, monkeypatch)
    assert "review rounds with findings" not in capsys.readouterr().out
    (branch / "src").mkdir(exist_ok=True)
    (branch / "src/a.py").write_text("value = 4\n")
    (branch / "src/b.py").write_text("guard = 1\n")
    commit(branch, "fix with a new guard file")
    on_fix_line = "src/b.py:1 the fix's new guard is wrong\nVERDICT: findings"
    fake_cli(tmp_path / "bin", "codex", on_fix_line)
    assert challenge.challenge(branch, None, None) == 1
    assert record_of(branch)["outcome"] == "findings"
    second = capsys.readouterr().out
    assert "This change has had 2 review rounds with findings" in second
    assert "does the intended outcome need the part" in second
    assert "Yes: fix the fault as usual" in second


def test_the_third_round_with_findings_asks_whether_the_part_is_needed(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    first_review(branch, tmp_path, monkeypatch)
    next_round(branch, tmp_path, 3, "VERDICT: clean")
    on_fix = FINDING.replace("src/a.py:3", "src/a.py:1")
    next_round(branch, tmp_path, 4, on_fix)
    assert "This change has had 2 review rounds" in capsys.readouterr().out
    next_round(branch, tmp_path, 5, on_fix)
    third = capsys.readouterr().out
    assert "This change has had 3 review rounds with findings" in third
    assert "in the review before it: src/a.py. Stop case repairs" in third
    assert "does the intended outcome need the part" not in third
    assert challenge_host.shown(branch, git(branch, "rev-parse", "HEAD")) == 1
    assert (
        "This change has had 3 review rounds with findings" in capsys.readouterr().out
    )
    next_round(branch, tmp_path, 6, "VERDICT: clean")
    assert "review rounds with findings" not in capsys.readouterr().out


def test_the_reviewing_session_gets_no_fix_rules_and_the_working_session_does(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    token = asked(branch, monkeypatch, capsys)
    session(monkeypatch, CODEX)
    assert challenge_host.task(branch, token) == 0
    capsys.readouterr()
    assert challenge_host.answer(branch, token, FINDING) == 0
    handed_in = capsys.readouterr().out
    assert "in a host session" in handed_in
    assert "Verify each finding against source first" not in handed_in
    session(monkeypatch, ASKER)
    assert challenge_host.shown(branch, git(branch, "rev-parse", "HEAD")) == 1
    assert "Verify each finding against source first" in capsys.readouterr().out


def test_each_place_of_a_weighted_finding_needs_its_own_answer_before_ship(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    big(branch)
    head = review_with(branch, tmp_path, monkeypatch, PLACES)
    assert "every file:line of the finding before the `::`" in capsys.readouterr().out
    with pytest.raises(ValueError, match=r"answers: src/a\.py:3, src/b\.py:9\. "):
        challenge.shipping_note(branch, head)
    fallback = "src/c.py:12 the fallback :: the plan needs it"
    declined_plan(branch, "src/a.py:3 the empty read :: no caller passes one", fallback)
    head = review_with(branch, tmp_path, monkeypatch, PLACES)
    with pytest.raises(ValueError, match=r"answers: src/b\.py:9\. Reviewer output"):
        challenge.shipping_note(branch, head)
    declined_plan(
        branch, "src/a.py:3 src/b.py:9 the empty read :: no caller passes one", fallback
    )
    head = review_with(branch, tmp_path, monkeypatch, PLACES)
    assert (
        challenge.shipping_note(branch, head)
        == "Independent review by codex: findings, closing round"
    )


def test_prompt_leaves_plan_format_to_code_and_includes_review_bundle(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (branch / "features/demo").mkdir(parents=True)
    (branch / "features/demo/PLAN.md").write_text(
        "# Demo feature\n\nStatus: Ready\n\n"
        "## Outcome + scope\nCompute invoice totals safely.\n\n"
        "## Acceptance + steps\n- [x] Zero count returns 0 → `tests/test_a.py::test_zero`\n\n"
        "## Verification\nResult: Passed\n"
        "PLAN-FORMAT-DETAIL-OMITTED\n"
    )
    prompt = prompt_sent(branch, tmp_path, monkeypatch)
    assert "`plans.py` and `comments.py` check plan format" in prompt
    assert "report a plan issue only when code contradicts" in prompt
    assert "Read .agents/skills/code-review/references/challenge.md" not in prompt
    assert "skip session startup" in prompt
    assert "free to read any file" in prompt
    # Open bundle includes diff, commit message, and plan Outcome/Acceptance inside one FENCE pair.
    assert "+value = 2" in prompt
    assert "Compute invoice totals safely." in prompt
    assert "Zero count returns 0" in prompt
    assert "PLAN-FORMAT-DETAIL-OMITTED" not in prompt
    fences = [line for line in prompt.splitlines() if line.startswith("FENCE ")]
    assert len(fences) == 2 and fences[0] == fences[1]


def test_closing_round_bundle_includes_fix_diff_and_cited_lines(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (branch / "src").mkdir(exist_ok=True)
    (branch / "src/a.py").write_text(
        "def f(xs):\n    total = 0\n    return xs[0] + total\n"
    )
    commit(branch, "add src")
    first_review(branch, tmp_path, monkeypatch, FINDING)
    (branch / "src/a.py").write_text(
        "def f(xs):\n    if not xs:\n        return 0\n    return xs[0]\n"
    )
    commit(branch, "guard empty list")
    log = fake_cli(tmp_path / "bin", "codex", "VERDICT: clean")
    assert challenge.challenge(branch, None, None) == 0
    prompt = prompt_of(log)
    assert "This is a delta round" in prompt
    assert "+    if not xs:" in prompt
    assert "3:         return 0" in prompt
    fences = [line for line in prompt.splitlines() if line.startswith("FENCE ")]
    assert len(fences) == 2 and fences[0] == fences[1]


def test_open_bundle_clips_oversized_diff_within_budget(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (branch / "huge.py").write_text("".join(f"x_{i} = {i}\n" for i in range(4000)))
    prompt = prompt_sent(branch, tmp_path, monkeypatch)
    assert "[diff cut at " in prompt
    assert len(prompt.encode()) < 64_000


def test_the_cut_note_names_each_file_the_diff_cuts_or_leaves_out(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (branch / "a_small.py").write_text("small = 1\n")
    (branch / "huge.py").write_text("".join(f"x_{i} = {i}\n" for i in range(4000)))
    (branch / "later.py").write_text("later = 1\n")
    git(branch, "config", "diff.noprefix", "true")
    git(branch, "config", "color.ui", "always")
    prompt = prompt_sent(branch, tmp_path, monkeypatch)
    note = next(line for line in prompt.splitlines() if line.startswith("[diff cut"))
    assert note.endswith(": huge.py, later.py]")
    assert prompt.index(challenge.CUT_RULE) < prompt.index("\nFENCE ")


def test_the_cut_note_of_a_change_with_many_files_names_every_cut_file(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for index in range(1000):
        (branch / f"module_{index:04}.py").write_text(f"value = {index}\n")
    prompt = prompt_sent(branch, tmp_path, monkeypatch)
    note = next(line for line in prompt.splitlines() if line.startswith("[diff cut"))
    assert note.endswith(", module_0999.py]")
    assert note.count(", ") > 500
    assert len(prompt.encode()) < challenge_bundle.PROMPT_LIMIT_BYTES


def test_the_cut_note_of_a_change_with_thousands_of_files_gives_their_count_and_the_command(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for index in range(5000):
        (branch / f"module_{index:04}.py").write_text(f"value = {index}\n")
    prompt = prompt_sent(branch, tmp_path, monkeypatch)
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "main", "HEAD")
    note = next(line for line in prompt.splitlines() if line.startswith("[diff cut"))
    listing = f"`{challenge_bundle.SHOWN_DIFF} --name-only {point[:12]} {head[:12]}`"
    form = r"\[diff cut at \d+ bytes; it cuts or leaves out (\d+) files; "
    found = re.fullmatch(form + re.escape(listing) + r" lists them\]", note)
    assert found, note
    assert 4000 < int(found[1]) < 5000
    assert "diff --git a/module_0000.py b/module_0000.py" in prompt
    assert len(prompt.encode()) < challenge_bundle.PROMPT_LIMIT_BYTES


def test_the_command_of_a_counted_cut_note_prints_each_full_path(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    suffix = (
        "lib/src/features/counter/presentation/notifiers/counter_notifier_{:04}.dart"
    )
    for package in ("alpha", "beta"):
        for index in range(2500):
            path = branch / "packages" / package / suffix.format(index)
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(f"final value = {index};\n")
    prompt = prompt_sent(branch, tmp_path, monkeypatch)
    note = next(line for line in prompt.splitlines() if line.startswith("[diff cut"))
    found = re.fullmatch(
        r"\[diff cut at \d+ bytes; it cuts or leaves out \d+ files; `(.+)` lists them\]",
        note,
    )
    assert found, note
    listing = git(branch, *shlex.split(found[1])[1:]).splitlines()
    for package in ("alpha", "beta"):
        assert f"packages/{package}/{suffix.format(0)}" in listing


def test_a_cut_note_with_too_many_names_for_its_share_gives_the_count_and_the_command() -> (
    None
):
    kept: list[tuple[str, str]] = [
        (f"module_{index:04}.py", "x" * 100) for index in range(5000)
    ]
    span = ("a" * 40, "b" * 40)
    note = challenge_bundle._cut_note("", kept, 20_000, span)
    room = 20_000 - len(note.encode())
    count = sum(100 * (index + 1) > room for index in range(5000))
    listing = f"`{challenge_bundle.SHOWN_DIFF} --name-only {'a' * 12} {'b' * 12}`"
    assert note == (
        f"{challenge_bundle.CUT_MARK}20000 bytes; it cuts or leaves out {count} "
        f"files; {listing} lists them]"
    )


def cut_change(branch: Path) -> None:
    (branch / "huge.py").write_text("".join(f"x_{i} = {i}\n" for i in range(4000)))


@pytest.mark.parametrize(
    ("output", "outcome"),
    [
        ("Looks right.\nVERDICT: clean", "not done: codex did not write"),
        (f"{challenge.CUT_READ}\n\nVERDICT: clean", "clean"),
        (f"{challenge.CUT_READ}\nhuge.py was not read.\nVERDICT: clean", "not done"),
        ("huge.py:9 wrong\nVERDICT: findings", "findings"),
    ],
)
def test_a_clean_review_of_a_cut_diff_counts_only_when_it_says_it_read_each_cut_file(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    output: str,
    outcome: str,
) -> None:
    cut_change(branch)
    big(branch)
    fake_cli(tmp_path / "bin", "codex", output)
    monkeypatch.setenv("CLAUDECODE", "1")
    challenge.challenge(branch, None, None)
    assert record_of(branch)["outcome"].startswith(outcome)
    assert challenge.CUT_READ in challenge.CUT_RULE


def test_a_host_hand_in_of_a_cut_diff_needs_the_line_that_it_read_each_cut_file(
    branch: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    cut_change(branch)
    token = asked(branch, monkeypatch, capsys)
    session(monkeypatch, CODEX)
    challenge_host.task(branch, token)
    with pytest.raises(ValueError, match="read each cut file"):
        challenge_host.answer(branch, token, "Looks right.\nVERDICT: clean")
    text = f"Looks right.\n{challenge.CUT_READ}\nVERDICT: clean"
    assert challenge_host.answer(branch, token, text) == 0
    assert record_of(branch)["outcome"] == "clean"


HE, REQ = "HE", "REQ"
SHARED_RULE = f"{HE}-UI-SOURCE"
TOTALS_RULE = f"{REQ}-TOTALS-SHARED"
REGISTRIES = {
    HE: ".agents/skills/he/references/requirements.md",
    REQ: "docs/requirements.md",
}
TOTAL_PLAN = (
    "# Shared total\n\nStatus: Ready\n\n"
    "## Outcome + scope\nBoth screens show one shared total.\n\n"
    "## Sources + coverage\n{rows}\n\n"
    "## Acceptance + steps\n- [x] Both screens use the shared total → `tests/test_total.py::test_shared`\n"
)
CITED_ROWS = (
    f"- {SHARED_RULE}, one source for each part: In scope — one shared total\n"
    f"- {TOTALS_RULE}, the totals agree: In scope — one shared total, as {SHARED_RULE} asks"
)
RULES_PART = (
    "Rules the changed plans cite, each with the file that holds its text:\n"
    f"{SHARED_RULE}: {REGISTRIES[HE]}\n"
    f"{TOTALS_RULE}: {REGISTRIES[REQ]}\n\n"
)
NOT_EXTRA = "A part that one of these rules requires is not extra work"


def shared_part_branch(
    branch: Path, rows: str, rules: tuple[str, ...] = (SHARED_RULE, TOTALS_RULE)
) -> None:
    """A base with two copies of one total and a registry of `rules`, and a branch that moves the copies into a shared part under a plan with `rows`."""
    git(branch, "checkout", "-q", "main")
    for screen in ("a_screen.py", "b_screen.py"):
        (branch / screen).write_text("def total(xs):\n    return sum(xs)\n")
    for prefix, name in REGISTRIES.items():
        (branch / name).parent.mkdir(parents=True, exist_ok=True)
        (branch / name).write_text(
            "".join(
                f"## {rule} — A rule\n\nThe rule's text.\n\nProof: guidance\n\n"
                for rule in rules
                if rule.startswith(f"{prefix}-")
            )
        )
    commit(branch, "two copies of one total")
    git(branch, "checkout", "-q", "feature")
    git(branch, "merge", "-q", "--ff-only", "main")
    (branch / "shared.py").write_text("def total(xs):\n    return sum(xs)\n")
    for screen in ("a_screen.py", "b_screen.py"):
        (branch / screen).write_text("from shared import total\n")
    (branch / "features/total").mkdir(parents=True)
    (branch / "features/total/PLAN.md").write_text(TOTAL_PLAN.format(rows=rows))
    commit(branch, "one shared total")


@pytest.mark.parametrize(
    ("decline", "intro"),
    [
        ("", "The prepared review bundle"),
        (
            "\n- Review declined: shared.py:1 one total for two screens :: both need it",
            "Earlier reviews of this branch, the decisions recorded",
        ),
    ],
)
def test_the_brief_names_each_rule_the_changed_plans_cite_once_with_where_its_text_lives(
    branch: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    decline: str,
    intro: str,
) -> None:
    shared_part_branch(branch, CITED_ROWS + decline)
    prompt = prompt_sent(branch, tmp_path, monkeypatch)
    brief, fenced = prompt.split("\nFENCE ", 1)
    assert intro in brief
    assert "+def total(xs):" in fenced
    assert RULES_PART in fenced
    assert NOT_EXTRA in brief
    assert "Read each cited rule's entry in the file named for it" in brief
    assert NOT_EXTRA not in fenced


@pytest.mark.parametrize(
    "rows",
    [
        "- One source for each part: In scope — one total",
        f"- {HE}-AAC playback, a codec and no rule: In scope — one total",
        None,
    ],
)
def test_the_brief_names_no_rules_when_no_changed_plan_cites_one(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, rows: str | None
) -> None:
    if rows:
        shared_part_branch(branch, rows)
    prompt = prompt_sent(branch, tmp_path, monkeypatch)
    assert "Rules the changed plans cite" not in prompt
    assert NOT_EXTRA not in prompt


def test_the_cited_rules_part_keeps_to_its_own_cap(branch: Path) -> None:
    held = tuple(f"{HE}-RULE-{index:04}" for index in range(300))
    many = "\n".join(f"- {rule}, a rule: In scope — a part" for rule in held)
    shared_part_branch(branch, many, held)
    cut_change(branch)
    commit(branch, "a diff that is cut")
    span = (git(branch, "merge-base", "HEAD", "main"), git(branch, "rev-parse", "HEAD"))
    name = "features/total/PLAN.md"
    plan = (branch / name).read_text()
    bare = plan.replace(many, "- A rule: In scope — a part")
    cited, uncited = (
        challenge_bundle.open_bundle(branch, *span, [(name, text)], budget=12_000)
        for text in (plan, bare)
    )
    rules = cited.split("\n\nRules the changed plans cite", 1)[1]
    rules = rules.split("\n\nPrepared diff", 1)[0]
    assert len(rules.encode()) < challenge_bundle.RULES_BYTES
    assert f"{held[0]}: {REGISTRIES[HE]}" in rules
    assert cited.split("Prepared diff", 1)[1] == uncited.split("Prepared diff", 1)[1]
