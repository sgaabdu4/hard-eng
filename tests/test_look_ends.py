"""The design review ends: the reviewer judges with the decisions of the plan, the first read of a picture on a branch is its one open read, a later read may only keep or drop its points, and a judgement point on a picture that the change did not touch does not count."""

import json
from pathlib import Path
from typing import cast

import look
import pytest
import ui_measure
from conftest import commit, git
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
from test_look_dispute import dispute, stored
from test_look_findings_cover import answer
from test_look_full_read import head_of, look_problem_at, write_policy

project = pytest.fixture(look_project)

PLAN = "features/leads/PLAN.md"
CHOICE = "Decision: a note is required for every closed lead — maintainer, in session, 2026-12-01"
CRAMPED = "image-1.png: the card is cramped"
NEW = "image-1.png: the close dialog asks for a note"
GONE = "Recheck R1: gone. image-1.png: the card has room now"


def decision_plan(project: Path, decision: str = CHOICE) -> int:
    """Commit a plan whose ux_reference holds one Decision line; returns its line number."""
    ux = f"Surface: Existing — /leads, rendered by app\nRules:\n- No clutter: Pass — ok\n\n{decision}"
    text = full_plan("Close a lead with a note.", ux)
    (project / PLAN).parent.mkdir(parents=True, exist_ok=True)
    (project / PLAN).write_text(text)
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "plan")
    return text.splitlines().index(decision) + 1


def not_counted(record: dict[str, object]) -> list[dict[str, object]]:
    return listed(record, "not_counted") if "not_counted" in record else []


def test_the_reviewer_gets_the_decisions_and_the_block_lists_them(
    tmp_path: Path, project: Path
) -> None:
    line = decision_plan(project)
    images = make_images(project, 1)
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "claude", images, extra=["--plan", PLAN])
    prompt = prompt_text(log)
    assert "a note is required for every closed lead" in prompt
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
    with pytest.raises(ValueError, match="not passed to the reviewer"):
        dispute(project, images, NEW, [f"{other}:{line}-{line}"])


def ui_measure_sha(image: Path) -> str:
    return look.sha256(image.read_bytes())


def fixed_after_findings(
    tmp_path: Path, project: Path, second: str
) -> dict[str, object]:
    """A first read fails the cramped card; a fix changes the picture, and the next read answers `second`."""
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, answer(1, CRAMPED))
    assert run_look(project, "claude", images)["outcome"] == "findings"
    images[0].write_bytes(PNG + b"fixed" * 4)
    next_head(project)
    install_agent(tmp_path, "claude", 1, second)
    return run_look(project, "claude", images)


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


def test_a_measured_item_counts_on_a_picture_in_a_closing_read_or_not_touched() -> None:
    import look_ends

    measured = "image-1.png: title [size] — code: 11 px is under the 12 px floor"
    line = f"Alignment: Fail — {measured}; {NEW} Fix: change it."
    for ends in (
        look_ends.Ends(closing=frozenset({"image-1.png"})),
        look_ends.Ends(untouched=frozenset({"image-1.png"})),
    ):
        outcome, lines, moved = look_ends.without_uncounted("findings", [line], ends)
        assert outcome == "findings"
        assert lines == [f"Alignment: Fail — {measured} Fix: change it."]
        assert [entry["item"] for entry in moved] == [NEW]
