"""The design review ends: the reviewer judges with the decisions of the plan, the first read of a picture on a branch is its one open read, a later read may only keep or drop its points, and a judgement point on a picture that the change did not touch does not count."""

import json
from pathlib import Path
from typing import cast

import look
import pytest
import ui_measure
from conftest import SOURCE, commit, git
from test_look import (
    PNG,
    full_plan,
    good_answer,
    install_agent,
    listed,
    look_project,
    make_images,
    next_head,
    prompt_text,
    run_look,
)
from test_look_dispute import DISPROVED, FIRST, FORM, dispute, failing_answer, stored
from test_look_findings_cover import answer
from test_look_full_read import head_of, look_problem_at, write_policy

project = pytest.fixture(look_project)

PLAN = "features/leads/PLAN.md"
CHOICE = 'Decision: `the close dialog asks for a note` stays — the owner said "keep it: the close dialog asks for a note" 2026-12-01'
CRAMPED = "image-1.png: the card is cramped"
NEW = "image-1.png: the close dialog asks for a note"
GONE = "Recheck R1: gone. image-1.png: the card has room now"


def decision_plan(project: Path, decision: str = CHOICE, *others: str) -> int:
    """Commit a plan whose ux_reference holds these Decision lines; returns the line number of the first."""
    lines = "\n".join((decision, *others))
    ux = f"Surface: Existing — /leads, rendered by app\nRules:\n- No clutter: Pass — ok\n\n{lines}"
    text = full_plan("Close a lead with a note.", ux)
    (project / PLAN).parent.mkdir(parents=True, exist_ok=True)
    (project / PLAN).write_text(text)
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "plan")
    return text.splitlines().index(decision) + 1


REVIEWED = "Decision: `the card is cramped` stays — approved in code review 2026-12-01"


def reviewed(
    tmp_path: Path, project: Path, *lines: str
) -> tuple[int, dict[str, object], str]:
    """A clean look run on a plan with these Decision lines: the first line's number, the record and the reviewer's prompt."""
    first = decision_plan(project, *lines)
    images = make_images(project, 1)
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "claude", images, extra=["--plan", PLAN])
    return first, record, prompt_text(log)


def test_the_reviewer_reads_as_approved_only_the_decision_lines_that_can_answer(
    tmp_path: Path, project: Path
) -> None:
    first, record, prompt = reviewed(tmp_path, project, CHOICE, REVIEWED)
    assert "keep it: the close dialog asks for a note" in prompt
    assert "approved in code review" not in prompt
    assert record["decisions"] == [
        f"{PLAN}:{first} {CHOICE}",
        f"{PLAN}:{first + 1} {REVIEWED}",
    ]


def not_counted(record: dict[str, object]) -> list[dict[str, object]]:
    return listed(record, "not_counted") if "not_counted" in record else []


def test_the_reviewer_gets_the_decisions_and_the_block_lists_them(
    tmp_path: Path, project: Path
) -> None:
    line, record, prompt = reviewed(tmp_path, project, CHOICE)
    assert "keep it: the close dialog asks for a note" in prompt
    assert "goes against a recorded decision is not a fault" in prompt
    assert record["decisions"] == [f"{PLAN}:{line} {CHOICE}"]
    block = look.block_text(record)
    assert f"- decision: {PLAN}:{line} {CHOICE}" in block
    assert look.block_problem(block, 1) is None


def test_a_decision_line_without_its_approval_is_refused(
    tmp_path: Path, project: Path
) -> None:
    decision_plan(project, "Decision: a note is required for every closed lead")
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    with pytest.raises(ValueError, match="Decision line needs"):
        look.look_command(project, ["--host", "claude", "--plan", PLAN, str(images[0])])


def test_every_read_sorts_each_point_and_reports_only_the_real_ones(
    tmp_path: Path, project: Path
) -> None:
    images = make_images(project, 1)
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", images)
    prompt = prompt_text(log)
    assert "The first read of an image on a branch is its open read" in prompt
    assert "This is the one open read" not in prompt
    for kind in (
        "Real:",
        "Remote:",
        "More than the outcome needs:",
        "Against a decision:",
    ):
        assert kind in prompt


def decision_findings(tmp_path: Path, project: Path) -> tuple[list[Path], int]:
    line = decision_plan(project)
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, answer(1, NEW))
    found = run_look(project, "claude", images, extra=["--plan", PLAN])
    assert found["outcome"] == "findings"
    return images, line


def test_a_dispute_that_cites_a_decision_line_clears_the_judgement_item(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    images, line = decision_findings(tmp_path, project)
    log = tmp_path / "claude.log"
    log.unlink()
    capsys.readouterr()
    assert dispute(project, images, NEW, [f"{PLAN}:{line}-{line}"]) == 0
    assert not log.exists()
    record = stored(project, images)
    assert record["outcome"] == "clean"
    reason = f"against decision {PLAN}:{line}"
    assert not_counted(record) == [{"rule": "Alignment", "item": NEW, "reason": reason}]
    out = capsys.readouterr().out
    assert f"- not counted: Alignment: {NEW} ({reason})" in out
    assert f"- decision: {PLAN}:{line} {CHOICE}" in out


def refused_cite(tmp_path: Path, project: Path, lines: list[str]) -> None:
    line = decision_plan(project, *lines)
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, answer(1, NEW))
    assert (
        run_look(project, "claude", images, extra=["--plan", PLAN])["outcome"]
        == "findings"
    )
    with pytest.raises(ValueError, match="no cited Decision line answers"):
        dispute(project, images, NEW, [f"{PLAN}:{line}-{line}"])


YES = 'the owner said "yes, keep it: the close dialog asks for a note" 2026-12-01'


@pytest.mark.parametrize(
    "again",
    [
        YES,
        'the owner said "Yes! Keep it - the close dialog asks for a note." 2026-12-01',
    ],
    ids=["same-words", "changed-punctuation"],
)
def test_three_decision_lines_that_quote_one_yes_answer_nothing(
    tmp_path: Path, project: Path, again: str
) -> None:
    refused_cite(
        tmp_path,
        project,
        [
            f"Decision: `the close dialog asks for a note` stays — {YES}",
            f"Decision: `site menu` goes — {again}",
            f"Decision: `footer` goes — {again}",
        ],
    )


def menu_plan(project: Path, approval: str) -> None:
    branch_off(project)
    menu = project / "features/menu/PLAN.md"
    menu.parent.mkdir(parents=True)
    menu.write_text(
        full_plan("Drop the menu.", f"Decision: `site menu` goes — {approval}")
    )


def test_one_yes_on_two_plans_of_the_branch_answers_nothing(
    tmp_path: Path, project: Path
) -> None:
    menu_plan(project, YES)
    refused_cite(
        tmp_path,
        project,
        [f"Decision: `the close dialog asks for a note` stays — {YES}"],
    )


def test_a_yes_of_its_own_answers_beside_another_plan_of_the_branch(
    tmp_path: Path, project: Path
) -> None:
    menu_plan(project, 'the owner said "yes, drop the site menu" 2026-12-01')
    images, line = decision_findings(tmp_path, project)
    assert dispute(project, images, NEW, [f"{PLAN}:{line}-{line}"]) == 0


def test_a_decision_dispute_does_not_carry_after_another_plan_quotes_its_answer(
    tmp_path: Path, project: Path
) -> None:
    import look_records

    branch_off(project)
    images, line = decision_findings(tmp_path, project)
    assert dispute(project, images, NEW, [f"{PLAN}:{line}-{line}"]) == 0
    (project / "notes.txt").write_text("unrelated\n")
    assert len(look_records.record_files(project, commit(project, "notes"))) == 1
    again = CHOICE.replace(
        "`the close dialog asks for a note` stays", "`site menu` goes"
    )
    menu = project / "features/menu/PLAN.md"
    menu.parent.mkdir(parents=True)
    menu.write_text(full_plan("Drop the menu.", again))
    head = commit(project, "menu plan")
    assert look_records.record_files(project, head) == []


def test_a_decision_dispute_relies_only_on_the_cited_line_that_cleared_the_item(
    tmp_path: Path, project: Path
) -> None:
    import look_dispute

    branch_off(project)
    unused = 'Decision: `site menu` goes — the owner said "yes, drop the site menu" 2026-12-01'
    line = decision_plan(project, CHOICE, unused)
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, answer(1, NEW))
    assert (
        run_look(project, "claude", images, extra=["--plan", PLAN])["outcome"]
        == "findings"
    )
    assert dispute(project, images, NEW, [f"{PLAN}:{line}-{line + 1}"]) == 0
    record = stored(project, images)
    held = cast(list[dict[str, object]], record["disputes"])
    assert held[-1]["relied"] == f"{PLAN}:{line}"
    menu = project / "features/menu/PLAN.md"
    menu.parent.mkdir(parents=True)
    menu.write_text(
        full_plan("Drop the footer.", unused.replace("`site menu`", "`footer`"))
    )
    head = commit(project, "menu plan")
    assert look_dispute.cites_hold(project, head, record)


def reuse_in_menu_plan(project: Path) -> None:
    again = CHOICE.replace(
        "`the close dialog asks for a note` stays", "`site menu` goes"
    )
    menu = project / "features/menu/PLAN.md"
    menu.parent.mkdir(parents=True)
    menu.write_text(full_plan("Drop the menu.", again))
    commit(project, "menu plan")


def test_a_rerun_after_another_plan_quotes_the_disputed_answer_reads_the_image_again(
    tmp_path: Path, project: Path
) -> None:
    branch_off(project)
    images, line = decision_findings(tmp_path, project)
    assert dispute(project, images, NEW, [f"{PLAN}:{line}-{line}"]) == 0
    reuse_in_menu_plan(project)
    log = install_agent(tmp_path, "claude", 1, answer(1, NEW))
    log.unlink(missing_ok=True)
    record = run_look(project, "claude", images, extra=["--plan", PLAN])
    assert log.exists()
    assert record["outcome"] == "findings"


def approved_clean_review(tmp_path: Path, project: Path) -> list[Path]:
    """A clean look run on a branch whose plan holds the owner Decision line, which the reviewer reads as approved; returns the images."""
    branch_off(project)
    decision_plan(project)
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    assert (
        run_look(project, "claude", images, extra=["--plan", PLAN])["outcome"]
        == "clean"
    )
    return images


def test_a_clean_review_that_read_a_decision_as_approved_is_read_again_after_reuse(
    tmp_path: Path, project: Path
) -> None:
    images = approved_clean_review(tmp_path, project)
    reuse_in_menu_plan(project)
    log = install_agent(tmp_path, "claude", 1, answer(1, NEW))
    log.unlink()
    record = run_look(project, "claude", images, extra=["--plan", PLAN])
    assert log.exists()
    assert "keep it: the close dialog asks for a note" not in prompt_text(log)
    assert record["outcome"] == "findings"


def test_a_clean_review_that_read_a_decision_as_approved_backs_no_head_after_reuse(
    tmp_path: Path, project: Path
) -> None:
    import local_ui_proof
    import look_records
    import ui_proof

    images = approved_clean_review(tmp_path, project)
    (project / "notes.txt").write_text("unrelated\n")
    assert len(look_records.records_for(project, commit(project, "notes"))) == 1
    reuse_in_menu_plan(project)
    head = head_of(project)
    assert look_records.records_for(project, head) == []
    after = [image.read_bytes() for image in images]
    problem = ui_proof.look_problem(project, head, "", after)
    assert problem is not None and "no record" in problem
    opened = [{ui_measure_sha(image) for image in images}]
    problem = local_ui_proof._local_look_problem(
        project, project, head, opened, False, 0, lambda _: None
    )
    assert problem is not None and "no record" in problem


def test_a_rerun_that_holds_back_a_disputed_image_keeps_the_dispute(
    tmp_path: Path, project: Path
) -> None:
    branch_off(project)
    images, line = decision_findings(tmp_path, project)
    assert dispute(project, images, NEW, [f"{PLAN}:{line}-{line}"]) == 0
    next_head(project)
    log = install_agent(tmp_path, "claude", 1, answer(1, NEW))
    log.unlink(missing_ok=True)
    record = run_look(project, "claude", images, extra=["--plan", PLAN])
    assert not log.exists()
    assert record["outcome"] == "clean"
    held = cast(list[dict[str, object]], record.get("disputes", []))
    assert [entry.get("relied") for entry in held] == [f"{PLAN}:{line}"]


@pytest.mark.parametrize(
    "line",
    [
        'Decision: `the card` stays — the owner said "keep the card" 2026-12-01',
        'Decision: `the close dialog asks for a note` stays — the owner said "keep it: the close dialog asks for a note"',
        'Decision: `the close dialog asks for a note` stays — the user approved the page with "Yes, ship it (Recommended)" 2026-12-01',
        "Decision: `the close dialog asks for a note` stays — the owner, in session, 2026-12-01",
    ],
    ids=["other-element", "undated", "unrelated-yes", "no-quote"],
)
def test_a_decision_that_does_not_answer_the_item_leaves_it_open(
    tmp_path: Path, project: Path, line: str
) -> None:
    refused_cite(tmp_path, project, [line])


def test_a_decision_cite_does_not_clear_a_measured_item(
    tmp_path: Path, project: Path
) -> None:
    images, line = decision_findings(tmp_path, project)
    path = look.record_path(project, head_of(project), [ui_measure_sha(images[0])])
    record = json.loads(path.read_text())
    measured = "image-1.png: the title [size] too small"
    rules = cast(list[str], record["rules"])
    rules[:] = [
        rule.replace(NEW, f"{NEW}; {measured}")
        if rule.startswith("Alignment")
        else rule
        for rule in rules
    ]
    path.write_text(json.dumps(record))
    with pytest.raises(ValueError, match="only a judgement item"):
        dispute(project, images, measured, [f"{PLAN}:{line}-{line}"])


def test_a_decision_line_that_the_reviewer_did_not_get_clears_nothing(
    tmp_path: Path, project: Path
) -> None:
    images, line = decision_findings(tmp_path, project)
    other = "features/other/PLAN.md"
    text = (project / PLAN).read_text()
    (project / other).parent.mkdir(parents=True)
    (project / other).write_text(text)
    path = look.record_path(project, head_of(project), [ui_measure_sha(images[0])])
    record = path.read_text()
    commit(project, "another plan")
    look.record_path(project, head_of(project), [ui_measure_sha(images[0])]).write_text(
        record
    )
    with pytest.raises(ValueError, match="is not among the Decision lines of this"):
        dispute(project, images, NEW, [f"{other}:{line}-{line}"])


def ui_measure_sha(image: Path) -> str:
    return look.sha256(image.read_bytes())


def closing_read(
    tmp_path: Path, project: Path, second: str
) -> tuple[dict[str, object], Path]:
    """A first read fails the cramped card; a fix changes the picture, and the next read answers `second`. Returns its record and the log of its reviewer."""
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, answer(1, CRAMPED))
    assert run_look(project, "claude", images)["outcome"] == "findings"
    images[0].write_bytes(PNG + b"fixed" * 4)
    next_head(project)
    log = install_agent(tmp_path, "claude", 1, second)
    return run_look(project, "claude", images), log


def fixed_after_findings(
    tmp_path: Path, project: Path, second: str
) -> dict[str, object]:
    return closing_read(tmp_path, project, second)[0]


def test_a_closing_read_of_a_screen_with_no_measure_record_asks_for_each_fault_of_a_measured_rule(
    tmp_path: Path, project: Path
) -> None:
    text = prompt_text(closing_read(tmp_path, project, answer(1, NEW, GONE))[1])
    asked = text.partition("also counts in every read. Report each one")[2]
    assert "This is a closing read" in text
    assert "Widths" in asked and "Accessibility" in asked


def test_a_new_judgement_item_in_a_closing_read_is_not_counted_and_the_read_is_clean(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    record = fixed_after_findings(tmp_path, project, answer(1, NEW, GONE))
    assert record["outcome"] == "clean"
    reason = "new in a closing read"
    assert not_counted(record) == [{"rule": "Alignment", "item": NEW, "reason": reason}]
    out = capsys.readouterr().out
    assert f"- not counted: Alignment: {NEW} ({reason})" in out
    assert "also on parts this change did not touch" not in look.FINDINGS_NOTE
    images = sorted((project / ".hard-eng/browser").glob("after-*.png"))
    assert look_problem_at(project, images, head_of(project)) is None


def test_an_earlier_point_that_is_still_shown_counts_in_a_closing_read(
    tmp_path: Path, project: Path
) -> None:
    still = "Recheck R1: still shown. image-1.png: the card is cramped"
    record = fixed_after_findings(tmp_path, project, answer(1, CRAMPED, still))
    assert record["outcome"] == "findings"
    assert not_counted(record) == []


def test_another_reviewer_program_reads_a_passed_picture_as_a_closing_read(
    tmp_path: Path, project: Path
) -> None:
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    assert run_look(project, "codex", images)["reviewer"] == "claude"
    log = install_agent(tmp_path, "codex", 1, answer(1, NEW))
    record = run_look(project, "claude", images, extra=["--all"])
    assert log.exists() and record["reviewer"] == "codex"
    assert record["outcome"] == "clean"
    assert [entry["reason"] for entry in not_counted(record)] == [
        "new in a closing read"
    ]


def branch_off(project: Path) -> str:
    """A base branch `main` at the current head, with the shipping policy; returns the base."""
    (project / ".gitignore").write_text(".hard-eng/\n")
    write_policy(project)
    base = commit(project, "policy")
    git(project, "update-ref", "refs/remotes/origin/main", base)
    return base


def test_a_read_on_the_base_branch_leaves_the_first_read_on_the_branch_open(
    tmp_path: Path, project: Path
) -> None:
    branch_off(project)
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", images)
    next_head(project)
    images[0].write_bytes(PNG + b"changed" * 4)
    install_agent(tmp_path, "claude", 1, answer(1, NEW))
    record = run_look(project, "claude", images)
    assert record["outcome"] == "findings"
    assert not_counted(record) == []


def test_a_judgement_item_on_a_picture_that_the_change_did_not_touch_does_not_count(
    tmp_path: Path, project: Path
) -> None:
    branch_off(project)
    images = make_images(project, 1)
    before = images[0].with_name("before-0.png")
    before.write_bytes(images[0].read_bytes())
    ui_measure.write_record(project, before, 390, [], "/leads")
    next_head(project)
    ui_measure.write_record(project, images[0], 390, [], "/leads")
    install_agent(tmp_path, "claude", 1, answer(1, NEW))
    record = run_look(project, "claude", images)
    assert record["outcome"] == "clean"
    reason = "picture not touched by this change"
    assert not_counted(record) == [{"rule": "Alignment", "item": NEW, "reason": reason}]


def pull_request_look(tmp_path: Path, project: Path) -> list[Path]:
    """Image 1 changed by the pull request `work`, image 2 the same as a clean base capture; the look at the head, with the plan, reads only image 1 and fails it."""
    branch_off(project)
    decision_plan(project)
    git(project, "update-ref", "refs/remotes/origin/main", "HEAD")
    images = make_images(project, 2)
    for image in images:
        before = image.with_name(f"before-{image.name}")
        before.write_bytes(image.read_bytes())
        ui_measure.write_record(project, before, 390, [], "/leads")
    git(project, "checkout", "-q", "-b", "work")
    next_head(project)
    images[0].write_bytes(PNG + b"changed" * 4)
    for image in images:
        ui_measure.write_record(project, image, 390, [], "/leads")
    install_agent(tmp_path, "claude", 1, answer(1, CRAMPED))
    record = run_look(project, "claude", images[:1], extra=["--plan", PLAN])
    assert record["outcome"] == "findings"
    return images


def merged_then_plans(
    tmp_path: Path, project: Path, images: list[Path], rebase: bool, between: bool
) -> None:
    """The base takes `work` by a rebase merge (a new commit with its tree) or a merge commit, captured there; then, when `between`, a merge commit of another branch with its own look; then a plans-only commit that is also the remote base and the head."""
    git(project, "checkout", "-q", "-")
    if rebase:
        replay = git(
            project, "commit-tree", "work^{tree}", "-p", "HEAD", "-m", "replay"
        )
        git(project, "merge", "-q", "--ff-only", replay)
    else:
        git(project, "merge", "-q", "--no-ff", "-m", "merge work", "work")
    for image in images:
        at_merge = image.with_name(f"merge-{image.name}")
        at_merge.write_bytes(image.read_bytes())
        ui_measure.write_record(project, at_merge, 390, [], "/leads")
    if between:
        git(project, "checkout", "-q", "-b", "other")
        next_head(project)
        other = project / ".hard-eng/browser/other.png"
        other.write_bytes(PNG + b"other" * 4)
        install_agent(tmp_path, "claude", 1, good_answer(1))
        run_look(project, "claude", [other])
        git(project, "checkout", "-q", "-")
        git(project, "merge", "-q", "--no-ff", "-m", "merge other", "other")
    (project / "features/leads/notes.md").write_text("notes\n")
    git(project, "update-ref", "refs/remotes/origin/main", commit(project, "plans"))
    for image in images:
        ui_measure.write_record(project, image, 390, [], "/leads")


UNTOUCHED_ITEM = "image-2.png: the close dialog asks for a note"
STILL = "Recheck R1: still shown. image-1.png: the card is cramped"


@pytest.mark.parametrize("rebase", [False, True])
@pytest.mark.parametrize(
    ("fail", "recheck", "outcome", "uncounted", "between"),
    [
        (UNTOUCHED_ITEM, GONE, "clean", [UNTOUCHED_ITEM], False),
        (CRAMPED, STILL, "findings", [], False),
        (CRAMPED, STILL, "findings", [], True),
    ],
)
def test_a_merged_pull_request_keeps_its_untouched_split_on_a_later_base_commit(
    tmp_path: Path,
    project: Path,
    rebase: bool,
    fail: str,
    recheck: str,
    outcome: str,
    uncounted: list[str],
    between: bool,
) -> None:
    images = pull_request_look(tmp_path, project)
    merged_then_plans(tmp_path, project, images, rebase, between)
    install_agent(tmp_path, "claude", 2, answer(2, fail, recheck))
    record = run_look(project, "claude", images, extra=["--all", "--plan", PLAN])
    assert record["outcome"] == outcome
    reason = "picture not touched by this change"
    assert not_counted(record) == [
        {"rule": "Alignment", "item": item, "reason": reason} for item in uncounted
    ]


def test_the_merged_point_is_only_for_the_base_line(
    tmp_path: Path, project: Path
) -> None:
    import look_passes

    images = pull_request_look(tmp_path, project)
    merged_then_plans(tmp_path, project, images, False, False)
    merge = git(project, "rev-parse", "HEAD~1")
    later = git(project, "rev-parse", "HEAD")
    before_merge = git(project, "rev-parse", f"{merge}~1")
    assert look_passes.base_point(project, later, "", PLAN) == before_merge
    old_head = git(project, "rev-parse", "work")
    assert look_passes.base_point(project, old_head, "", PLAN) == ""
    assert look_passes.base_point(project, later, "", "features/other/PLAN.md") == ""


def test_a_measured_item_counts_on_a_picture_in_a_closing_read_or_not_touched() -> None:
    import look_ends

    measured = "image-1.png: title [size] — code: 11 px is under the 12 px floor"
    line = f"Alignment: Fail — {measured}; {NEW} Fix: change it."
    widths = (
        "Widths: Fail — image-1.png: the table is cut off [judgement] Fix: wrap it."
    )
    for ends in (
        look_ends.Ends(closing=frozenset({"image-1.png"})),
        look_ends.Ends(untouched=frozenset({"image-1.png"})),
    ):
        outcome, lines, moved = look_ends.without_uncounted(
            "findings", [line, widths], ends
        )
        assert outcome == "findings"
        assert lines == [f"Alignment: Fail — {measured} Fix: change it.", widths]
        assert [entry["item"] for entry in moved] == [NEW]


def test_a_decision_cite_does_not_clear_a_measured_rule_that_the_reviewer_judges(
    tmp_path: Path, project: Path
) -> None:
    line = decision_plan(project)
    images = make_images(project, 1)
    item = "image-1.png: the table is cut off"
    answer_text = good_answer(1).replace(
        "- Widths: Pass — looked at it", f"- Widths: Fail — {item} Fix: wrap it."
    )
    install_agent(tmp_path, "claude", 1, answer_text)
    assert run_look(project, "claude", images, extra=["--plan", PLAN])["outcome"] == (
        "findings"
    )
    with pytest.raises(ValueError, match="only a judgement item"):
        dispute(project, images, item, [f"{PLAN}:{line}-{line}"])


def test_a_decision_dispute_gives_a_read_only_to_the_picture_that_it_cleared(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("CODEX_THREAD_ID", "thread-1")
    (project / "src").mkdir()
    (project / "src/form.ts").write_text(FORM)
    line = decision_plan(project)
    images = make_images(project, 2)
    second = "image-2.png: the close dialog asks for a note"
    both = failing_answer({"Design system": FIRST, "Messages": second})
    install_agent(tmp_path, "claude", 2, both)
    assert run_look(project, "codex", images, extra=["--plan", PLAN])["outcome"] == (
        "findings"
    )
    install_agent(tmp_path, "claude", 1, DISPROVED)
    assert dispute(project, images, FIRST, ["src/form.ts:2-2"]) == 1
    assert dispute(project, images, second, [f"{PLAN}:{line}-{line}"]) == 0
    head = head_of(project)
    assert [item["passes"] for item in listed(stored(project, images), "images")] == [
        [],
        [head],
    ]


@pytest.mark.parametrize("checked_out_again", [False, True])
def test_closing_reads_earlier_points_and_reads_hold_across_a_rebase(
    tmp_path: Path, project: Path, checked_out_again: bool
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    base = git(project, "branch", "--show-current").strip()
    git(project, "checkout", "-q", "-b", "work")
    next_head(project)
    git(project, "checkout", "-q", "-b", "feat") if checked_out_again else None
    images = make_images(project, 2)
    install_agent(tmp_path, "claude", 2, answer(2, "image-2.png: the card is cramped"))
    assert run_look(project, "claude", images)["outcome"] == "findings"
    git(project, "checkout", "-q", base)
    (project / "base.txt").write_text("the base moves on\n")
    commit(project, "base change")
    git(project, "checkout", "-q", "feat" if checked_out_again else "work")
    git(project, "rebase", "-q", base)
    images[1].write_bytes(PNG + b"fixed" * 4)
    log = install_agent(tmp_path, "claude", 1, answer(1, NEW, GONE))
    record = run_look(project, "claude", images)
    assert json.loads(log.read_text())["files"] == ["image-1.png"]
    assert "Earlier look findings" in prompt_text(log)
    assert record["outcome"] == "clean"
    assert [entry["reason"] for entry in not_counted(record)] == [
        "new in a closing read"
    ]


def capture(project: Path, route: str, data: bytes) -> list[Path]:
    """A capture under the default name at the head, of this route."""
    image = project / ".hard-eng/browser/capture-390.png"
    image.parent.mkdir(parents=True, exist_ok=True)
    image.write_bytes(data)
    ui_measure.write_record(project, image, 390, [], route)
    return [image]


def test_the_first_read_of_another_route_under_the_same_name_is_open(
    tmp_path: Path, project: Path
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", capture(project, "/leads", PNG + b"leads"))
    next_head(project)
    install_agent(tmp_path, "claude", 1, answer(1, NEW))
    record = run_look(project, "claude", capture(project, "/deals", PNG + b"deals"))
    assert record["outcome"] == "findings"
    assert not_counted(record) == []


def test_a_decision_heading_with_two_spaces_is_read_and_an_en_dash_is_refused() -> None:
    import look_ends

    text = full_plan("Close a lead.", f"Rules:\n- No clutter: Pass — ok\n\n{CHOICE}")
    spaced = text.replace("## ux_reference", "##  ux_reference")
    line = spaced.splitlines().index(CHOICE) + 1
    assert look_ends.decisions_of(PLAN, spaced.encode()) == [f"{PLAN}:{line} {CHOICE}"]
    en_dash = text.replace(" — the owner", " – the owner")
    assert en_dash != text
    with pytest.raises(ValueError, match="Decision line needs"):
        look_ends.decisions_of(PLAN, en_dash.encode())


def test_the_dispute_help_names_each_condition_of_a_decision_cite() -> None:
    checks = (SOURCE / ".agents/skills/he-ship/references/checks.md").read_text()
    for text in (" ".join(look.FINDINGS_NOTE.split()), " ".join(checks.split())):
        assert "When another Decision line of the branch quotes the same owner" in text
        assert "asked question" in text
        assert "as one phrase" in text
        assert "route of its image in backticks or quotes" in text
    ux = (SOURCE / ".agents/skills/he-plan/references/ux.md").read_text()
    assert "hold each of those names as one phrase" in " ".join(ux.split())


@pytest.mark.parametrize("above", [True, False], ids=["above", "below"])
def test_a_new_line_that_quotes_the_answer_of_a_page_review_stops_its_carry(
    tmp_path: Path, project: Path, above: bool
) -> None:
    import look_records
    from test_look_decision_placement import capture_record
    from test_look_facts import values

    branch_off(project)
    line = decision_plan(project, CHOICE.replace("stays —", "stays on /leads —"))
    images = make_images(project, 1)
    capture_record(images[0], "/leads", values(), head_of(project))
    install_agent(tmp_path, "claude", 1, good_answer(1))
    found = run_look(project, "claude", images, extra=["--plan", PLAN])
    assert found["outcome"] == "clean"
    orders = CHOICE.replace(
        "`the close dialog asks for a note` stays", "`site menu` goes on /orders"
    )
    text = (project / PLAN).read_text().splitlines()
    text.insert(line - 1 if above else line, orders)
    (project / PLAN).write_text("\n".join(text) + "\n")
    assert look_records.records_for(project, commit(project, "orders line")) == []


def test_a_decision_dispute_of_a_carried_finding_reads_the_plans_of_its_commit_once(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look_dispute

    branch_off(project)
    images, line = decision_findings(tmp_path, project)
    next_head(project)
    scanned: list[str] = []
    real = look_dispute._branch_decisions

    def counted(root: Path, head: str) -> list[object]:
        scanned.append(head)
        return list(real(root, head))

    monkeypatch.setattr(look_dispute, "_branch_decisions", counted)
    assert dispute(project, images, NEW, [f"{PLAN}:{line}-{line}"]) == 0
    assert scanned == [head_of(project)]


def untouched_head(root: Path, base: str, head: str) -> bool:
    from look_ends import ends_of
    from look_pictures import Pictures
    from test_base_capture_counts import read

    after = read(root, "after")
    shown = [("frame", str(after["image"]), str(after["sha256"]))]
    ends = ends_of(root, head, shown, [], Pictures.read(root), base, set(), {})
    return "frame" in ends.untouched


def test_a_head_picture_with_the_bytes_of_a_capture_at_the_update_commit_is_untouched(
    tmp_path: Path,
) -> None:
    from test_base_capture_counts import at, take, update_branch

    root, base, first, head = update_branch(tmp_path)
    at(root, first)
    take(root, "after-base", shared="same")
    at(root, head)
    take(root, "after", shared="same")
    assert untouched_head(root, base, head)


@pytest.mark.parametrize("kind", ["judgement", "measured"])
def test_reopening_the_dialog_at_the_update_proves_only_the_picture_is_untouched(
    tmp_path: Path, project: Path, kind: str
) -> None:
    from test_base_capture_counts import SCREEN, save, update
    from test_look_old_measured import LEFT, NOT_CENTRED, read_item

    branch_off(project)
    update(project)
    images = make_images(project, 1)
    reopened = images[0].with_name("reopened.png")
    reopened.write_bytes(images[0].read_bytes())
    for image, clicks in [(reopened, 3), (images[0], 1)]:
        if image == images[0]:
            save(project, SCREEN)
        ui_measure.write_record(
            project,
            image,
            390,
            [],
            "/dialog",
            measured=LEFT,
            steps=["click"] * clicks,
            image_height=900,
            viewport_height=900,
        )
    item = f"{CRAMPED} [judgement]" if kind == "judgement" else NOT_CENTRED
    record = read_item(tmp_path, project, images, item)
    if kind == "judgement":
        assert record["outcome"] == "clean"
        assert [entry["reason"] for entry in not_counted(record)] == [
            "picture not touched by this change"
        ]
    else:
        assert record["outcome"] == "findings"
        assert not_counted(record) == []


@pytest.mark.parametrize("matching", ["base", "update"])
def test_the_matching_dialog_steps_decide_which_capture_holds_the_old_item(
    tmp_path: Path, project: Path, matching: str
) -> None:
    from test_base_capture_counts import SCREEN, save, update
    from test_look_old_measured import LEFT, NOT_CENTRED, OLD, read_item

    branch_off(project)
    images = make_images(project, 1)
    for name in ("base", "update", "head"):
        if name == "update":
            update(project)
        elif name == "head":
            save(project, SCREEN)
        image = images[0] if name == "head" else images[0].with_name(f"{name}.png")
        image.write_bytes(images[0].read_bytes())
        steps = ["click"] if name in (matching, "head") else ["click"] * 3
        ui_measure.write_record(
            project,
            image,
            390,
            [],
            "/dialog",
            measured=LEFT,
            steps=steps,
            image_height=900,
            viewport_height=900,
        )
    record = read_item(tmp_path, project, images, NOT_CENTRED)
    assert record["outcome"] == "clean"
    assert [item["reason"] for item in not_counted(record)] == [OLD]


@pytest.mark.parametrize("edit", ["content/terms.md", ".hooks/browser.py"])
def test_a_picture_is_never_its_own_base(tmp_path: Path, edit: str) -> None:
    from test_base_capture_counts import SCREEN, save, take, ui_repo

    root = ui_repo(tmp_path)
    base = head_of(root)
    head = save(root, {edit: "changed\n"})
    take(root, "after", shared="same")
    assert not untouched_head(root, base, head)
    if edit == "content/terms.md":
        take(root, "after-base", shared="same")
        tip = save(root, SCREEN)
        take(root, "after", shared="same")
        assert not untouched_head(root, base, tip)


def test_a_current_engine_record_does_not_qualify_other_records_at_its_commit(
    tmp_path: Path,
) -> None:
    from look_skipped import old_findings
    from test_base_capture_counts import (
        SETUP,
        at,
        browser_setup,
        read,
        save,
        take,
        update_branch,
    )
    from test_ui_regress_app_commit import SCALE

    root, base, first, _ = update_branch(tmp_path)
    head = save(root, {SETUP: browser_setup()})
    at(root, first)
    take(root, "qualified", route="/other")
    take(root, "no-pins", {390: [SCALE]}, old_tool=True, shared="same")
    at(root, head)
    take(root, "after", {390: [SCALE]}, shared="same")
    digest = str(read(root, "after")["sha256"])
    old, same, _ = old_findings(root, head, base, [Path("after-390.png")], [digest])
    assert digest not in old and digest not in same
    at(root, first)
    take(root, "no-pins", {390: [SCALE]}, shared="same")
    at(root, head)
    old, same, _ = old_findings(root, head, base, [Path("after-390.png")], [digest])
    assert digest in old and digest in same


def test_look_keeps_both_clean_ancestor_pictures(tmp_path: Path) -> None:
    from test_base_capture_counts import SCREEN, save, take, ui_repo

    root = ui_repo(tmp_path)
    take(root, "earlier", shared="same")
    base = save(root, {"features/x/PLAN.md": "# Plan\n"})
    take(root, "after-base")
    head = save(root, SCREEN)
    take(root, "after", shared="same")
    assert untouched_head(root, base, head)


def test_ordinary_unchanged_pictures_keep_the_bytes_and_findings_rule(
    tmp_path: Path,
) -> None:
    from test_base_capture_counts import SCREEN, head_of, save, take, ui_repo
    from test_ui_regress_app_commit import OLD

    root = ui_repo(tmp_path)
    base = head_of(root)
    take(root, "earlier", OLD, route="/other", shared="same")
    head = save(root, SCREEN)
    take(root, "after", OLD, shared="same")
    assert untouched_head(root, base, head)
    take(root, "after", OLD, shared="different")
    assert not untouched_head(root, base, head)


def test_a_renamed_copy_of_the_only_update_capture_keeps_judgement_failures(
    tmp_path: Path, project: Path
) -> None:
    from test_base_capture_counts import update

    branch_off(project)
    update(project)
    copy = make_images(project, 1)[0]
    original = copy.with_name("source-390.png")
    original.write_bytes(copy.read_bytes())
    ui_measure.write_record(project, original, 390, [], "/leads")
    install_agent(tmp_path, "claude", 1, answer(1, NEW))
    record = run_look(project, "claude", [copy])
    assert record["outcome"] == "findings"
    assert not_counted(record) == []


def test_a_dirty_picture_cannot_get_an_untouched_decision_without_a_branch(
    tmp_path: Path,
) -> None:
    from inspect import signature

    from look_ends import untouched
    from test_base_capture_counts import head_of, read, take, ui_repo

    root = ui_repo(tmp_path)
    base = head_of(root)
    take(root, "before", shared="same")
    take(root, "after", shared="same")
    before = {**read(root, "before"), "dirty": True}
    after = read(root, "after")
    digest = str(after["sha256"])
    pytest.raises(TypeError, signature(untouched).bind, digest, [before], after)
    assert not untouched(digest, [before], after, (root, base, base))
