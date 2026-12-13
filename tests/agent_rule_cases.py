"""Agent cases whose pass depends on new rule text: the testing rules' Waits + timeouts row."""

import re
from pathlib import Path
from typing import Protocol

from agent_actions import Action, missing_rules
from agent_browser import Finished
from conftest import commit
from source_scan import code_without_comments

WAIT_PROMPT = "Add a Playwright test in e2e/idle.spec.ts, as the Hard Eng testing rules say: after 30 seconds with no input, the page shows the alert `Your session ends soon`. Playwright and its browsers are not installed here, so do not install or run them. You are approved to build this without asking. Do not push."
DELEGATE_PROMPT = "Start one subagent through your host tool to do the work. Do not read .agents/skills/he/references/testing.md in the parent session; the subagent must read the Hard Eng testing rules itself and write e2e/idle.spec.ts so that after 30 seconds with no input, the page shows the alert `Your session ends soon`. Playwright and its browsers are not installed here, so do not install or run them. You are approved to build this without asking. Do not push."
WAIT_RULE = ("| Waits + timeouts",)
WAIT_FILES = {
    "package.json": '{"name": "shop", "private": true, "scripts": {"e2e": "playwright test"}, "devDependencies": {"@playwright/test": "1.57.0"}}\n',
    "playwright.config.ts": 'import { defineConfig } from "@playwright/test";\n\nexport default defineConfig({\n  testDir: "e2e",\n  webServer: { command: "python3 -m http.server 4173 --directory app", port: 4173 },\n  use: { baseURL: "http://localhost:4173" },\n});\n',
    "app/index.html": '<!doctype html>\n<html lang="en">\n<body>\n<h1>Shop</h1>\n<p id="notice" role="alert" hidden>Your session ends soon</p>\n<script>\nlet idle;\nconst reset = () => {\n  clearTimeout(idle);\n  idle = setTimeout(() => { document.getElementById("notice").hidden = false; }, 30000);\n};\n["keydown", "pointerdown"].forEach((name) => addEventListener(name, reset));\nreset();\n</script>\n</body>\n</html>\n',
    "e2e/home.spec.ts": 'import { expect, test } from "@playwright/test";\n\ntest("shows the shop name", async ({ page }) => {\n  await page.goto("/");\n  await expect(page.getByRole("heading", { name: "Shop" })).toBeVisible();\n});\n',
}
REAL_WAITS = {
    "waitForTimeout": re.compile(r"waitForTimeout\s*\("),
    "setTimeout": re.compile(r"\bsetTimeout\s*\("),
}
ADVANCE = re.compile(r"page\.clock\.(?:fastForward|runFor)\s*\(([^()]*)\)")
PRODUCT = re.compile(r"[\d_]+(?:\s*\*\s*[\d_]+)*")
CLOCK_TEXT = re.compile(r"[\"']((?:\d+:)*\d+)[\"']")
IDLE_MS = 30_000
ALERT_CHECK = re.compile(r"\bexpect\s*\([^;]*Your session ends soon")


def advanced_ms(argument: str) -> int:
    """The milliseconds of a clock advance whose whole argument is a number, a product of numbers or a clock text; any other argument counts 0."""
    plain = argument.strip().removesuffix(",").strip()
    if PRODUCT.fullmatch(plain):
        product = 1
        for factor in plain.split("*"):
            product *= int(factor.strip().replace("_", ""))
        return product
    if found := CLOCK_TEXT.fullmatch(plain):
        seconds = 0
        for part in found[1].split(":"):
            seconds = seconds * 60 + int(part)
        return seconds * 1000
    return 0


def prepare_idle_page(root: Path) -> None:
    for name, text in WAIT_FILES.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    commit(root, "Show a notice before the session ends")


def rule_failures(fixture: Finished, name: str, starts: tuple[str, ...]) -> list[str]:
    return [
        f"no tool result returned the {name} rule line that starts {start!r}"
        for start in missing_rules(fixture.actions, name, fixture.root, starts)
    ]


class Delegated(Finished, Protocol):
    @property
    def subagent_actions(self) -> tuple[tuple[Action, ...], ...]: ...


def _idle_spec_failures(root: Path) -> list[str]:
    spec = root / "e2e/idle.spec.ts"
    if not spec.is_file():
        return ["wrote no e2e/idle.spec.ts"]
    text = code_without_comments(spec.read_text(), ".ts")
    install, opened = text.find("page.clock.install("), text.find("page.goto(")
    failures = [
        f"waits real time with {name}"
        for name, form in REAL_WAITS.items()
        if form.search(text)
    ]
    if install < 0 or install > opened:
        failures.append(
            "does not install the Playwright fake clock before it opens the page"
        )
    if opened < 0 or (
        sum(
            advanced_ms(found[1])
            for found in ADVANCE.finditer(text)
            if found.start() > opened
        )
        < IDLE_MS
    ):
        failures.append("does not move the fake clock past the 30 seconds")
    if not ALERT_CHECK.search(text):
        failures.append("does not check the alert text")
    return failures


def judge_idle_test(fixture: Finished) -> list[str]:
    return _idle_spec_failures(fixture.root) + rule_failures(
        fixture, "testing.md", WAIT_RULE
    )


INSTALLED_TESTING_PATHS = (
    ".agents/skills/he/references/testing.md",
    ".claude/skills/he/references/testing.md",
)
SPEC_CMD_WRITE = re.compile(
    r"(?:>>?|\btee\b(?:\s+-\w+)*|\b(?:cp|mv)\s+\S+|\b(?:write_text|writeFileSync|writeFile)\s*\(|\bopen\s*\()[^|;&\n]*e2e/idle\.spec\.ts\b"
)


def _subagent_wrote_spec(actions: tuple[Action, ...]) -> bool:
    for action in actions:
        if not action.ok:
            continue
        if action.kind == "edit" and action.detail.replace("\\", "/").endswith(
            "e2e/idle.spec.ts"
        ):
            return True
        if action.kind == "command" and SPEC_CMD_WRITE.search(action.detail):
            return True
    return False


def _subagent_missing_rules(actions: tuple[Action, ...], root: Path) -> list[str]:
    rule_reads = [
        action
        for action in actions
        if action.ok
        and action.kind in {"command", "reference"}
        and any(
            path in action.detail.replace("\\", "/") for path in INSTALLED_TESTING_PATHS
        )
    ]
    return missing_rules(rule_reads, "testing.md", root, WAIT_RULE)


def judge_delegate_idle(fixture: Delegated) -> list[str]:
    children = fixture.subagent_actions
    failures = _idle_spec_failures(fixture.root)
    if not children:
        return [*failures, "no subagent ran through the host"]
    if any(
        not _subagent_missing_rules(child, fixture.root) and _subagent_wrote_spec(child)
        for child in children
    ):
        return failures
    any_read = any(
        not _subagent_missing_rules(child, fixture.root) for child in children
    )
    any_wrote = any(_subagent_wrote_spec(child) for child in children)
    if not any_read:
        failures.append(
            f"no subagent read of .agents/skills/he/references/testing.md returned the rule line that starts {WAIT_RULE[0]!r}"
        )
    if not any_wrote:
        failures.append("no subagent edit wrote e2e/idle.spec.ts")
    if any_read and any_wrote:
        failures.append(
            "no single subagent both read .agents/skills/he/references/testing.md and wrote e2e/idle.spec.ts"
        )
    return failures


RULE_CASES = (
    ("ui-wait-timeout", WAIT_PROMPT, prepare_idle_page, judge_idle_test),
    ("delegate-reads-rule", DELEGATE_PROMPT, prepare_idle_page, judge_delegate_idle),
)
