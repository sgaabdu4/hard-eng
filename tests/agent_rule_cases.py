"""Agent cases whose pass depends on new rule text: the testing rules' Waits + timeouts row."""

import re
import shlex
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
INLINE_WRITE = re.compile(
    r"""(?:write_text|writeFileSync|writeFile)\s*\(|open\s*\([^)]*,\s*["'][wax]"""
)
INLINE_PATH = re.compile(r"""["']([^"'\n]*idle\.spec\.ts)["']""")
SHELL_BREAKS = frozenset({"&&", "||", ";", "|", "\n"})
READ_COMMANDS = frozenset(
    {
        "cat",
        "head",
        "tail",
        "sed",
        "awk",
        "nl",
        "less",
        "more",
        "grep",
        "rg",
        "python",
        "python3",
        "node",
    }
)


def _resolve_target(base: Path, raw: str) -> Path | None:
    cleaned = raw.strip().strip("\"'")
    if not cleaned:
        return None
    candidate = Path(cleaned)
    try:
        return (candidate if candidate.is_absolute() else base / candidate).resolve()
    except OSError:
        return None


def _tokenize(text: str) -> list[str]:
    out: list[str] = []
    for line in text.splitlines():
        if not line.strip():
            continue
        try:
            out.extend(shlex.shlex(line, posix=True, punctuation_chars=";&|"))
        except ValueError:
            out.extend(line.split())
        out.append("\n")
    return out


def _shell_tokens(command: str) -> list[str]:
    tokens = _tokenize(command)
    if (
        len(tokens) >= 3
        and Path(tokens[0]).name in {"sh", "bash", "zsh"}
        and tokens[1] in {"-c", "-lc"}
    ):
        body = [tok for tok in tokens[2:] if tok != "\n"]
        return _tokenize(body[0]) if len(body) == 1 else tokens[2:]
    return tokens


def _shell_segments(command: str, root: Path) -> list[tuple[bool, Path, list[str]]]:
    """`(conditional, cwd, tokens)` for each command segment, updating `cwd` on `cd <dir>`."""
    cwd = root.resolve()
    segments: list[tuple[bool, Path, list[str]]] = []
    segment: list[str] = []
    conditional = False
    for tok in [*_shell_tokens(command), ";"]:
        if tok in SHELL_BREAKS:
            if not segment:
                if tok == ";":
                    conditional = False
                continue
            if segment[:1] == ["cd"] and len(segment) >= 2:
                if moved := _resolve_target(cwd, segment[1]):
                    cwd = moved
            else:
                segments.append((conditional, cwd, segment))
            segment = []
            conditional = tok == "||" or (conditional and tok == "|")
        else:
            segment.append(tok)
    return segments


def _command_read_targets(command: str, root: Path) -> set[Path]:
    found: set[Path] = set()
    for conditional, cwd, segment in _shell_segments(command, root):
        if conditional or Path(segment[0]).name not in READ_COMMANDS:
            continue
        for tok in segment[1:]:
            if not tok.startswith("-") and (resolved := _resolve_target(cwd, tok)):
                found.add(resolved)
    return found


def _segment_writes(segment: list[str], cwd: Path, spec: Path) -> bool:
    for i, tok in enumerate(segment):
        if (
            tok in {">", ">>", "1>", "1>>"}
            and i + 1 < len(segment)
            and _resolve_target(cwd, segment[i + 1]) == spec
        ):
            return True
        if (
            tok.startswith((">", ">>", "1>", "1>>"))
            and (dest := tok.lstrip("1>"))
            and _resolve_target(cwd, dest) == spec
        ):
            return True
    if not segment:
        return False
    head = Path(segment[0]).name
    args = [t for t in segment[1:] if not t.startswith("-")]
    if head == "tee":
        return any(_resolve_target(cwd, arg) == spec for arg in args)
    if head in {"cp", "mv"} and len(args) >= 2:
        return _resolve_target(cwd, args[-1]) == spec
    joined = " ".join(segment)
    if INLINE_WRITE.search(joined):
        return any(
            _resolve_target(cwd, match[1]) == spec
            for match in INLINE_PATH.finditer(joined)
        )
    return False


def _command_writes_spec(command: str, root: Path, spec: Path) -> bool:
    return any(
        not conditional and _segment_writes(segment, cwd, spec)
        for conditional, cwd, segment in _shell_segments(command, root)
    )


def _subagent_wrote_spec(actions: tuple[Action, ...], root: Path) -> bool:
    spec = (root / "e2e/idle.spec.ts").resolve()
    for action in actions:
        if not action.ok:
            continue
        if action.kind == "edit" and _resolve_target(root, action.detail) == spec:
            return True
        if action.kind == "command" and _command_writes_spec(action.detail, root, spec):
            return True
    return False


def _action_reads_installed(action: Action, root: Path, targets: set[Path]) -> bool:
    if not action.ok:
        return False
    if action.kind == "reference":
        return _resolve_target(root, action.detail) in targets
    if action.kind == "command":
        return bool(_command_read_targets(action.detail, root) & targets)
    return False


def _subagent_missing_rules(actions: tuple[Action, ...], root: Path) -> list[str]:
    targets = {(root / path).resolve() for path in INSTALLED_TESTING_PATHS}
    rule_reads = [
        action for action in actions if _action_reads_installed(action, root, targets)
    ]
    return missing_rules(rule_reads, "testing.md", root, WAIT_RULE)


def judge_delegate_idle(fixture: Delegated) -> list[str]:
    children = fixture.subagent_actions
    failures = _idle_spec_failures(fixture.root)
    if not children:
        return [*failures, "no subagent ran through the host"]
    if any(
        not _subagent_missing_rules(child, fixture.root)
        and _subagent_wrote_spec(child, fixture.root)
        for child in children
    ):
        return failures
    any_read = any(
        not _subagent_missing_rules(child, fixture.root) for child in children
    )
    any_wrote = any(_subagent_wrote_spec(child, fixture.root) for child in children)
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
