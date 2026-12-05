"""A PR body that breaks the PR text rules is refused before the PR opens."""

import json
import shlex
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


def refusal(command: str, cwd: Path) -> str:
    payload = {
        "tool_name": "Bash",
        "tool_input": {"command": command},
        "cwd": str(cwd),
    }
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


@pytest.mark.parametrize(
    "form",
    [
        "gh pr create --title T --body-file {file}",
        "gh pr create --title T --body-file={file}",
        "gh pr create -F {file} --base develop",
        "cd /tmp && gh pr edit 12 --body-file {file}",
        "gh pr create --title T --body {text}",
        "gh pr edit 12 -b {text}",
    ],
)
def test_a_failing_pr_body_is_refused_before_it_opens(
    tmp_path: Path, form: str
) -> None:
    failing, passing = tmp_path / "failing.md", tmp_path / "passing.md"
    failing.write_text(FAILING)
    passing.write_text(PASSING)

    def command(body: Path) -> str:
        return form.format(file=body, text=shlex.quote(body.read_text()))

    reason = refusal(command(failing), tmp_path)
    assert reason.startswith("PR text refused before the PR opens:")
    assert '"Fourteen chars" has 14 characters' in reason
    assert refusal(command(passing), tmp_path) == ""


@pytest.mark.parametrize(
    "command",
    [
        "gh pr create --title T --body-file - < {file}",
        "gh pr create --title T --body-file missing.md",
        'gh pr create --title T --body "$(cat {file})"',
        "gh pr create --repo other/repo --body-file {file}",
        "gh pr create -R other/repo --body-file {file}",
        "gh pr create --base main --body-file {file}",
        "gh pr edit 12 --add-label docs",
        "gh pr view 12 --json body",
    ],
)
def test_a_body_ci_does_not_check_passes(tmp_path: Path, command: str) -> None:
    failing = tmp_path / "failing.md"
    failing.write_text(FAILING)
    assert refusal(command.format(file=failing), tmp_path) == ""


def test_other_commands_load_no_pr_text_module() -> None:
    script = f"""
import sys
sys.path.insert(0, {str(SOURCE / ".hooks")!r})
import polling
for command in ("git status", "gh pr view 12 --json body", "python3 -m pytest tests"):
    polling.decision({{"tool_name": "Bash", "tool_input": {{"command": command}}}})
print("pr_text" in sys.modules, "pr_create_check" in sys.modules)
"""
    done = subprocess.run(
        [sys.executable, "-I", "-c", script], capture_output=True, text=True, check=True
    )
    assert done.stdout.split() == ["False", "False"]
