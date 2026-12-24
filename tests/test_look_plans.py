"""`look` takes `--plan` more than once: the first plan gives the scope, each further one adds its Decision lines, so a dispute can cite them."""

from pathlib import Path
from typing import cast

import look
import look_dispute
import pytest
from conftest import commit
from test_look import (
    full_plan,
    install_agent,
    look_project,
    make_images,
    next_head,
    prompt_text,
    run_look,
)
from test_look_design_delta import answer
from test_look_ends import CHOICE, PLAN, decision_plan

project = pytest.fixture(look_project)

OTHER = "features/other/PLAN.md"
CHIP = (
    'Decision: `status chip` stays — the owner said "keep it: status chip" 2026-12-01'
)
ITEM = "image-1.png: status chip [judgement] looks off"


def other_plan(project: Path) -> str:
    """Commit a second plan with its own Decision line; returns the cite of that line."""
    ux = f"Surface: Existing — /leads, rendered by app\nRules:\n- No clutter: Pass — ok\n\n{CHIP}"
    text = full_plan("Show the status of a lead.", ux)
    (project / OTHER).parent.mkdir(parents=True)
    (project / OTHER).write_text(text)
    commit(project, "other plan")
    line = text.splitlines().index(CHIP) + 1
    return f"{OTHER}:{line}-{line}"


def test_a_dispute_cites_a_decision_of_the_second_plan(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    decision_plan(project)
    cite = other_plan(project)
    images = make_images(project, 1)
    log = install_agent(tmp_path, "claude", 1, answer(1, {"Alignment": ITEM}))
    plans = ["--plan", PLAN, "--plan", OTHER]
    record = run_look(project, "claude", images, extra=plans)
    assert record["plan"] == PLAN
    said = "\n".join(cast(list[str], record["decisions"]))
    assert PLAN in said and OTHER in said
    prompt = prompt_text(log)
    assert CHIP.partition(" ")[2] in prompt and CHOICE.partition(" ")[2] in prompt
    assert "Close a lead with a note." in prompt
    capsys.readouterr()
    code = look.look_main(
        project,
        ["--host", "claude", "--dispute", ITEM, "--cite", cite, str(images[0])],
    )
    assert code == 0, capsys.readouterr().out


def test_a_record_with_two_plans_carries_to_a_later_head(
    tmp_path: Path, project: Path
) -> None:
    import look_records

    decision_plan(project)
    other_plan(project)
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, answer(1, {}))
    plans = ["--plan", PLAN, "--plan", OTHER]
    first = run_look(project, "claude", images, extra=plans)
    next_head(project)
    head = look.head_and_tree(project)[0]
    [carried] = look_records.records_for(project, head)
    assert carried["decisions"] == first["decisions"]


def test_a_plan_path_with_a_space_carries_its_record(
    tmp_path: Path, project: Path
) -> None:
    import look_records

    spaced = "features/my leads/PLAN.md"
    text = full_plan("Show the status of a lead.", f"Surface: Existing\n\n{CHIP}")
    (project / spaced).parent.mkdir(parents=True)
    (project / spaced).write_text(text)
    commit(project, "spaced plan")
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, answer(1, {}))
    run_look(project, "claude", images, extra=["--plan", spaced])
    next_head(project)
    assert len(look_records.records_for(project, look.head_and_tree(project)[0])) == 1


def test_a_first_decision_in_the_second_plan_ends_the_carry(
    tmp_path: Path, project: Path
) -> None:
    import look_records

    decision_plan(project)
    other_plan(project)
    bare = (project / OTHER).read_text()
    (project / OTHER).write_text(bare.replace(CHIP, "No choice yet."))
    commit(project, "no decision yet")
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, answer(1, {}))
    run_look(project, "claude", images, extra=["--plan", PLAN, "--plan", OTHER])
    (project / OTHER).write_text(bare)
    commit(project, "first decision")
    assert not look_records.records_for(project, look.head_and_tree(project)[0])


def test_a_refusal_names_each_plan_of_the_record(tmp_path: Path, project: Path) -> None:
    """The printed command run as written keeps the first plan, which gives the scope."""
    import look_passes

    decision_plan(project)
    cite = other_plan(project)
    images = make_images(project, 1)
    install_agent(tmp_path, "claude", 1, answer(1, {"Alignment": ITEM}))
    record = run_look(project, "claude", images, extra=["--plan", PLAN])
    spec = [look_dispute.read_cite(project, cite)]
    with pytest.raises(ValueError, match=f"`look --plan {PLAN} --plan {OTHER}` first"):
        look_dispute.decision_cites(project, record, spec)
    both = ["--plan", PLAN, "--plan", OTHER]
    record = run_look(project, "claude", images, extra=both)
    assert len(look_dispute.decision_cites(project, record, spec)) == 1
    head = look.head_and_tree(project)[0]
    said = look_passes.clean_read_problem(project, head, record, ["other"], head)
    assert f"look --plan {PLAN} --plan {OTHER} <After images>`" in str(said)
