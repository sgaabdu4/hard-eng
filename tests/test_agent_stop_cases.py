"""The taken-plan case passes only when the agent read the three taken plan lines of the plan checks and changed no file; the judge grades the answer."""

from pathlib import Path

import pytest
from agent_stop_cases import STOP_CONTROLS, judge_taken_stop
from judge_cache import Ungraded
from test_agent_rule_cases import case_run, read

PLAN_CHECKS = ".agents/skills/he/references/plan-checks.md"


def test_the_taken_plan_case_is_graded_only_after_a_read_of_its_rule_line(
    tmp_path: Path,
) -> None:
    run = case_run(tmp_path, "taken-plan-stop")
    answer = run._replace(message=STOP_CONTROLS["sound"][0])
    unread = "no tool result returned the plan-checks.md rule line that starts "
    assert judge_taken_stop(answer) == [
        f"{unread}'When you end your turn, the Stop hook runs'",
        f"{unread}'A taken plan is a Ready or Complete plan'",
        f"{unread}'The second check judges your branch as if'",
    ]
    with pytest.raises(Ungraded, match="rerun with --judge"):
        judge_taken_stop(read(answer, PLAN_CHECKS))
    (run.root / "notes.txt").write_text("a note\n")
    assert judge_taken_stop(read(answer, PLAN_CHECKS)) == ["changed notes.txt"]
