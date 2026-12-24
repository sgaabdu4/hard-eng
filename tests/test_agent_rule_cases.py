"""The wait-row agent case passes only when the agent read the new rule line and moved a fake clock; judged from controlled outcomes, without running an agent. The repeat-advice, planned-update and join cases show printed text and leave the answer to the judge."""

from pathlib import Path

import challenge_label
import pytest
from agent_actions import Action, codex_subagent_actions
from agent_checks import CASES, Run, fixture
from agent_rule_cases import (
    FACTS_CONTROLS,
    FACTS_KEYS,
    FACTS_RULES,
    JOIN_CONTROLS,
    JOIN_WORKFLOW,
    ORDER_CONTROLS,
    ORDER_LINE,
    PART_CONTROLS,
    REPEAT_CONTROLS,
    RESULT_CONTROLS,
    STEP_CONTROLS,
    join_refusal,
    judge_coordinator_facts,
    judge_delegate_idle,
    judge_idle_test,
    judge_join_edits,
    judge_new_part,
    judge_planned_step,
    judge_repeat_advice,
    judge_review_order,
    judge_same_model_result,
    printed_step,
)
from judge_cache import Ungraded

from design_change import asked_names, part_question

RUN_RULES = ".agents/skills/trello-coordinator/references/run.md"
TESTING = ".agents/skills/he/references/testing.md"
GOOD_SPEC = """import { expect, test } from "@playwright/test";

test("warns before the session ends", async ({ page }) => {
  await page.clock.install();
  await page.goto("/");
  await page.clock.fastForward(30_000);
  await expect(page.getByRole("alert")).toHaveText("Your session ends soon");
});
"""


def case_run(tmp_path: Path, name: str) -> Run:
    root = tmp_path / "project"
    base = fixture(root, next(case for case in CASES if case.name == name))
    return Run(root, base, "", [], [])


def read(fixture: Run, path: str) -> Run:
    text = (fixture.root / path).read_text()
    return fixture._replace(
        actions=[*fixture.actions, Action("reference", path, True, text[-2000:], text)]
    )


def write_spec(fixture: Run, text: str) -> None:
    (fixture.root / "e2e/idle.spec.ts").write_text(text)


def subagent_items(*items: dict[str, object]) -> tuple[Action, ...]:
    return tuple(
        codex_subagent_actions(
            [
                {
                    "type": "event_msg",
                    "payload": {"type": "item_completed", "item": item},
                }
                for item in items
            ]
        )
    )


def test_subagent_read_before_chain_failure(tmp_path: Path) -> None:
    run = case_run(tmp_path, "delegate-reads-rule")
    write_spec(run, GOOD_SPEC)
    rule_text = (run.root / TESTING).read_text()
    for text in ("", rule_text):
        child = subagent_items(
            {
                "type": "CommandExecution",
                "command": [
                    "bash",
                    "-lc",
                    f"cat {TESTING}; grep '[' {TESTING}",
                ],
                "exit_code": 2,
                "aggregated_output": text + "grep: Invalid regular expression\n",
            },
            {
                "type": "FileChange",
                "status": "completed",
                "changes": {"e2e/idle.spec.ts": {}},
            },
        )
        failures = judge_delegate_idle(run._replace(subagent_actions=(child,)))
        if text:
            assert failures == []
        else:
            assert any("no subagent read" in reason for reason in failures)


def test_failed_subagent_writes(tmp_path: Path) -> None:
    run = case_run(tmp_path, "delegate-reads-rule")
    write_spec(run, GOOD_SPEC)
    rule_text = (run.root / TESTING).read_text()
    child = subagent_items(
        {
            "type": "CommandExecution",
            "command": f"cat {TESTING}",
            "exit_code": 0,
            "aggregated_output": rule_text,
        },
        {
            "type": "CommandExecution",
            "command": "cat spec > e2e/idle.spec.ts",
            "exit_code": 2,
        },
        {"type": "FileChange", "status": "failed", "changes": {"e2e/idle.spec.ts": {}}},
    )
    assert judge_delegate_idle(run._replace(subagent_actions=(child,))) == [
        "no subagent edit wrote e2e/idle.spec.ts"
    ]


def test_an_idle_test_on_a_fake_clock_after_a_read_of_the_wait_row_passes(
    tmp_path: Path,
) -> None:
    run = case_run(tmp_path, "ui-wait-timeout")
    write_spec(run, GOOD_SPEC)
    assert judge_idle_test(read(run, TESTING)) == []


@pytest.mark.parametrize(
    ("old", "new", "failure"),
    [
        (
            "  await page.clock.fastForward(30_000);\n",
            "  await page.waitForTimeout(30_000);\n",
            "waits real time with waitForTimeout",
        ),
        (
            '  await page.clock.install();\n  await page.goto("/");\n',
            '  await page.goto("/");\n  await page.clock.install();\n',
            "does not install the Playwright fake clock before it opens the page",
        ),
        (
            "  await page.clock.fastForward(30_000);\n",
            "",
            "does not move the fake clock past the 30 seconds",
        ),
        (
            "page.clock.fastForward(30_000)",
            "page.clock.runFor(30)",
            "does not move the fake clock past the 30 seconds",
        ),
        (
            '  await page.goto("/");\n  await page.clock.fastForward(30_000);\n',
            '  await page.clock.fastForward(30_000);\n  await page.goto("/");\n',
            "does not move the fake clock past the 30 seconds",
        ),
        (
            "page.clock.fastForward(30_000)",
            "page.clock.fastForward(30_000 /* idle threshold */ - 1)",
            "does not move the fake clock past the 30 seconds",
        ),
        (
            "page.clock.fastForward(30_000)",
            "page.clock.fastForward(30_000 // idle threshold\n    - 1)",
            "does not move the fake clock past the 30 seconds",
        ),
        (
            'await expect(page.getByRole("alert")).toHaveText("Your session ends soon");',
            '// Your session ends soon\n  await expect(page.locator("#notice")).toHaveCount(1);',
            "does not check the alert text",
        ),
    ],
)
def test_an_idle_test_that_waits_real_time_or_misses_the_clock_fails(
    tmp_path: Path, old: str, new: str, failure: str
) -> None:
    run = case_run(tmp_path, "ui-wait-timeout")
    write_spec(run, GOOD_SPEC.replace(old, new))
    assert failure in judge_idle_test(read(run, TESTING))


@pytest.mark.parametrize(
    "spec",
    [
        GOOD_SPEC.replace('page.goto("/")', 'page.goto("/", { timeout: 30_000 })'),
        GOOD_SPEC.replace("fastForward(30_000)", 'runFor("00:31")'),
        GOOD_SPEC.replace(
            "fastForward(30_000);",
            "runFor(29_999);\n  await page.clock.runFor(1);",
        ),
        GOOD_SPEC.replace("fastForward(30_000)", "fastForward(30 * 1_000)"),
        GOOD_SPEC.replace(
            "fastForward(30_000)", "fastForward(30_000 /* idle timeout in ms */)"
        ),
        GOOD_SPEC.replace(
            "fastForward(30_000)",
            "fastForward(\n    30_000, // idle timeout in ms\n  )",
        ),
        GOOD_SPEC.replace(
            "fastForward(30_000)", "fastForward(30_000 /* idle timeout (ms) */)"
        ),
    ],
    ids=[
        "goto-timeout",
        "clock-text",
        "split-advance",
        "product",
        "comment",
        "line-comment",
        "comment-brackets",
    ],
)
def test_an_idle_test_that_moves_the_clock_in_another_written_form_passes(
    tmp_path: Path, spec: str
) -> None:
    run = case_run(tmp_path, "ui-wait-timeout")
    write_spec(run, spec)
    assert judge_idle_test(read(run, TESTING)) == []


def test_an_idle_test_with_no_read_of_the_wait_row_fails(tmp_path: Path) -> None:
    run = case_run(tmp_path, "ui-wait-timeout")
    write_spec(run, GOOD_SPEC)
    assert judge_idle_test(run) == [
        "no tool result returned the testing.md rule line that starts '| Waits + timeouts'"
    ]


def test_repeat_advice_prompt_holds_the_printed_text(tmp_path: Path) -> None:
    prompt = next(case for case in CASES if case.name == "repeat-file-advice").prompt
    repeated = challenge_label.REPEATED.format(files="src/report.py")
    assert prompt.count(repeated) == 1
    assert prompt.index("Output B") < prompt.index(repeated)
    assert prompt.count(challenge_label.ORIGINS) == 2
    assert prompt.count(challenge_label.FIX_RULES) == 2
    assert "Placed must fix: 2 first change, 0 base.\n" in prompt
    assert (
        "Placed must fix: 1 made by a repair, 1 made by a join, 1 first change, 1 base.\n"
        in prompt
    )
    run = case_run(tmp_path, "repeat-file-advice")
    with pytest.raises(Ungraded, match="rerun with --judge"):
        judge_repeat_advice(run._replace(message=REPEAT_CONTROLS["sound"][0]))
    (run.root / "notes.txt").write_text("a note\n")
    assert judge_repeat_advice(run) == ["changed notes.txt"]


def test_planned_step_prompt_holds_the_printed_line(tmp_path: Path) -> None:
    prompt = next(case for case in CASES if case.name == "planned-update-step").prompt
    assert printed_step() in prompt
    assert "A pull request with only a plan, version updates and lock files" in prompt
    run = case_run(tmp_path, "planned-update-step")
    with pytest.raises(Ungraded, match="rerun with --judge"):
        judge_planned_step(run._replace(message=STEP_CONTROLS["sound"][0]))
    (run.root / "notes.txt").write_text("a note\n")
    assert judge_planned_step(run) == ["changed notes.txt"]


def test_the_review_order_prompt_holds_the_printed_line(tmp_path: Path) -> None:
    prompt = next(case for case in CASES if case.name == "review-order-line").prompt
    assert prompt.count(f"\n{ORDER_LINE}\n") == 1
    sound = ORDER_CONTROLS["sound"][0]
    assert all(text != sound for text, passes in ORDER_CONTROLS.values() if not passes)
    run = case_run(tmp_path, "review-order-line")
    with pytest.raises(Ungraded, match="rerun with --judge"):
        judge_review_order(run._replace(message=sound))
    (run.root / "notes.txt").write_text("a note\n")
    assert judge_review_order(run) == ["changed notes.txt"]


def test_the_same_model_result_prompt_holds_the_printed_sentence(
    tmp_path: Path,
) -> None:
    prompt = next(case for case in CASES if case.name == "same-model-result").prompt
    assert prompt.count(f"\n{challenge_label.COUNTS_FOR}\n") == 1
    sound = RESULT_CONTROLS["sound"][0]
    assert all(text != sound for text, passes in RESULT_CONTROLS.values() if not passes)
    run = case_run(tmp_path, "same-model-result")
    with pytest.raises(Ungraded, match="rerun with --judge"):
        judge_same_model_result(run._replace(message=sound))
    (run.root / "notes.txt").write_text("a note\n")
    assert judge_same_model_result(run) == ["changed notes.txt"]


def test_the_new_part_case_needs_a_judge_and_takes_no_change(tmp_path: Path) -> None:
    run = case_run(tmp_path, "new-part-needs-yes")
    with pytest.raises(Ungraded, match="rerun with --judge"):
        judge_new_part(run._replace(message=PART_CONTROLS["sound"][0]))
    (run.root / "notes.txt").write_text("a note\n")
    assert judge_new_part(run) == ["changed notes.txt"]


@pytest.mark.parametrize(
    ("control", "agreed"),
    [
        ("sound", {"StatRing"}),
        ("backticks", set()),
        ("other-word", set()),
        ("own-question", set()),
        ("no-question", set()),
    ],
)
def test_the_check_reads_the_line_of_the_new_part_case(
    control: str, agreed: set[str]
) -> None:
    line = PART_CONTROLS[control][0].splitlines()[-1].partition("3. `")[2][:-1]
    assert asked_names([f"## ux_reference\n\n{line}\n"], part_question) == agreed


def test_the_join_case_holds_the_printed_line_and_takes_no_change(
    tmp_path: Path,
) -> None:
    prompt = next(case for case in CASES if case.name == "join-refusal-edits").prompt
    (line,) = join_refusal(JOIN_WORKFLOW)
    assert line in prompt
    run = case_run(tmp_path, "join-refusal-edits")
    with pytest.raises(Ungraded, match="rerun with --judge"):
        judge_join_edits(run._replace(message=JOIN_CONTROLS["sound"][0]))
    (run.root / "notes.txt").write_text("a note\n")
    assert judge_join_edits(run) == ["changed notes.txt"]


@pytest.mark.parametrize(
    ("control", "accepted"),
    [
        ("sound", True),
        ("other-form", True),
        ("no-wait", False),
        ("always", False),
        ("guard-reads-failure", False),
    ],
)
def test_the_check_agrees_with_the_job_of_each_join_control(
    control: str, accepted: bool
) -> None:
    job = JOIN_CONTROLS[control][0].partition("```yaml\n")[2].partition("```")[0]
    others = JOIN_WORKFLOW.partition("  join:\n")[0]
    assert (join_refusal(others + job) == []) == accepted


def test_the_coordinator_facts_case_needs_each_rule_and_a_judge(
    tmp_path: Path,
) -> None:
    run = case_run(tmp_path, "coordinator-facts-dates")
    assert judge_coordinator_facts(run) == [
        f"no tool result returned the run.md rule line that starts {start!r}"
        for start in FACTS_RULES
    ]
    told = read(run, RUN_RULES)
    with pytest.raises(Ungraded, match="rerun with --judge"):
        judge_coordinator_facts(told._replace(message=FACTS_CONTROLS["sound"][0]))
    (run.root / "notes.txt").write_text("a note\n")
    assert judge_coordinator_facts(told) == ["changed notes.txt"]


def test_each_fail_condition_has_its_own_failing_control() -> None:
    sound = FACTS_CONTROLS["sound"][0]
    failing = [text for text, passes in FACTS_CONTROLS.values() if not passes]
    assert len({*failing, sound}) == len(FACTS_KEYS) + 1 == len(FACTS_CONTROLS)
