"""The wait-row agent case passes only when the agent read the new rule line and moved a fake clock; judged from controlled outcomes, without running an agent."""

from pathlib import Path

import pytest
from agent_actions import Action
from agent_checks import CASES, Run, fixture
from agent_rule_cases import judge_idle_test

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
