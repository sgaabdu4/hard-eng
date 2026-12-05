"""A PR body that breaks the PR text rules is refused before the PR opens or its text changes."""

import json
import subprocess
import sys
from pathlib import Path

import pytest
from conftest import SOURCE

HOOK = SOURCE / ".hooks/polling.py"
PASSING = """## Summary

- One change.

**Before**

```mermaid
flowchart LR
  A["Old"] --> B["Flow"]
```

**After**

```mermaid
flowchart LR
  A["New"] --> B["Flow"]
```

Not checked: None — a fixture body.

Undo: revert this PR.
"""
FAILING = PASSING.replace('B["Flow"]', 'B["Fourteen chars"]', 1)
LABEL = '"Fourteen chars" has 14 characters'


def refusal(payload: dict[str, object]) -> str:
    output = subprocess.run(
        [sys.executable, str(HOOK)],
        input=json.dumps(payload),
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    if not output:
        return ""
    return json.loads(output)["hookSpecificOutput"]["permissionDecisionReason"]


def bash(command: str, cwd: Path) -> str:
    return refusal(
        {"tool_name": "Bash", "tool_input": {"command": command}, "cwd": str(cwd)}
    )


@pytest.fixture
def bodies(tmp_path: Path) -> Path:
    (tmp_path / "failing.md").write_text(FAILING)
    (tmp_path / "passing.md").write_text(PASSING)
    return tmp_path


@pytest.mark.parametrize(
    "form",
    [
        "gh pr create --title T --base develop --body-file {}",
        "gh pr create --title T --body-file={}",
        "gh pr edit 12 --body-file {}",
        "gh pr edit 12 -R sgaabdu4/hard-eng --body-file {}",
        "gh pr \\\ncreate --title T --body-file {} \\\n  --attach before.png",
    ],
)
def test_a_failing_pr_body_is_refused_before_it_opens(bodies: Path, form: str) -> None:
    assert LABEL in bash(form.format("failing.md"), bodies)
    assert bash(form.format("passing.md"), bodies) == ""


@pytest.mark.parametrize(
    "command",
    [
        "gh pr create --title T --body 'Summary'",
        "gh pr edit 12 -b 'Summary'",
        "gh pr create --title T -Fpassing.md",
        "gh pr create --title T -F passing.md",
        "gh pr create --body-file passing.md --body-file failing.md",
        "gh pr create --fill",
        "gh pr create --title T --body-file missing.md",
        'gh pr create --title T --body-file "$PWD/passing.md"',
        "cd . && gh pr create --title T --body-file passing.md",
        "gh pr view 12 --json title && gh pr edit 12 --body-file passing.md",
        "gh pr edit 12 --body-file passing.md; git status",
        "gh pr create --title T --body-file passing.md\ngh pr view 12",
        "cp passing.md new.md && gh pr create --title T --body-file new.md",
        "bash -c 'gh pr create --title T --body-file passing.md'",
    ],
)
def test_a_pr_write_in_any_other_form_is_refused(bodies: Path, command: str) -> None:
    assert "one `--body-file <file>` that exists now" in bash(command, bodies)


@pytest.mark.parametrize(
    "command",
    [
        "gh pr create --dry-run --title T --body 'Summary'",
        "gh pr create --repo other/repo --title T --body 'Summary'",
        "gh pr edit 12 --add-label docs",
        "gh pr view 12 --json createdAt,body",
        "git commit -m 'Edit the create step'",
    ],
)
def test_a_command_that_sets_no_body_here_passes(bodies: Path, command: str) -> None:
    assert bash(command, bodies) == ""


def test_a_pr_tool_call_with_a_failing_body_is_refused() -> None:
    def tool(name: str, **tool_input: object) -> str:
        return refusal({"tool_name": name, "tool_input": tool_input})

    create = "mcp__t3-code__pull_request_create"
    assert LABEL in tool(create, title="T", body=FAILING)
    assert tool(create, title="T", body=PASSING) == ""
    update = "mcp__t3-code__pull_request_update"
    assert LABEL in tool(update, number=12, body=FAILING)
    assert tool(update, number=12, title="New title") == ""
    assert tool(update, repository="other/repo", body=FAILING) == ""


def test_other_commands_load_no_pr_text_module() -> None:
    script = f"""
import sys
sys.path.insert(0, {str(SOURCE / ".hooks")!r})
import polling
for command in ("git status", "gh pr view 12 --json createdAt", "python3 -m pytest tests"):
    polling.decision({{"tool_name": "Bash", "tool_input": {{"command": command}}}})
print(*(name in sys.modules for name in ("pr_text", "pr_create_check", "merge_guard")))
"""
    done = subprocess.run(
        [sys.executable, "-I", "-c", script], capture_output=True, text=True, check=True
    )
    assert done.stdout.split() == ["False", "False", "False"]
