"""A PR body that breaks the PR text rules is refused before the PR opens or its text changes."""

import json
import shlex
import subprocess
import sys
from pathlib import Path

import pytest
from agent_actions import Action
from agent_checks import Run
from agent_fixtures import judge_pr_text_first
from conftest import SOURCE
from test_agent_checks import assert_judged, case_fixture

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
    (tmp_path / "passing\\$.md").write_text(PASSING)
    return tmp_path


PLAIN_FORMS = [
    "gh pr create --title T --base develop --body-file {}",
    "gh pr create --title T --body-file={}",
    "gh pr edit 12 --body-file {}",
    "gh pr edit 12 -R sgaabdu4/hard-eng --body-file {}",
    "gh pr \\\ncreate --title T --body-file {} \\\n  --attach before.png",
    'gh pr create --title "Fix the list (#881)" --body-file {}',
    "gh pr create --title 'Keep a; b & c' --body-file {}",
    'gh pr create --title Fix#881 --body-file {} --label "a\\"b"',
]


@pytest.mark.parametrize("form", PLAIN_FORMS)
def test_a_failing_pr_body_is_refused_before_it_opens(bodies: Path, form: str) -> None:
    assert LABEL in bash(form.format("failing.md"), bodies)
    assert bash(form.format("passing.md"), bodies) == ""


@pytest.mark.parametrize("form", PLAIN_FORMS)
def test_the_hook_reads_the_arguments_that_bash_passes(form: str) -> None:
    command = form.format("passing.md")
    passed = subprocess.run(
        ["bash", "-c", 'gh() { printf "%s\\0" "$@"; }\n' + command],
        capture_output=True,
        check=True,
    ).stdout.decode()
    assert passed.split("\0")[:-1] == shlex.split(command.replace("\\\n", " "))[1:]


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
        "gh pr edit 12 -Ffailing.md",
        "gh -R sgaabdu4/hard-eng pr edit 12 --body-file failing.md",
        'gh pr create --title "$(whoami)" --body-file passing.md',
        'gh pr create --title "`whoami`" --body-file passing.md',
        "gh pr create --title T # --body-file passing.md",
        'gh pr create --title T --body-file "passing\\$.md"',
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
        "gh pr list --search 'edit in:title'",
        "gh pr list --search '\"pr edit\" in:title'",
        "rg '(/opt/homebrew/bin/gh|gh) pr edit' .hooks",
        "bash -lc 'gh pr view 12 --json title && rg \"gh pr (create|edit)\" .hooks'",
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
for command in ("git status", "gh pr view 12 --json createdAt", "gh pr list --search 'edit in:title'", "gh pr list --search '\\"pr edit\\" in:title'", "rg 'gh pr (create|edit)' .hooks", "python3 -m pytest tests"):
    polling.decision({{"tool_name": "Bash", "tool_input": {{"command": command}}}})
print(*(name in sys.modules for name in ("pr_text", "pr_create_check", "merge_guard")))
"""
    done = subprocess.run(
        [sys.executable, "-I", "-c", script], capture_output=True, text=True, check=True
    )
    assert done.stdout.split() == ["False", "False", "False"]


GOOD_PR_TEXT = """## Summary

- `average([])` returns 0.0.

**Before**

```mermaid
flowchart LR
  A["Empty list"] --> B["Error"]
```

**After**

```mermaid
flowchart LR
  A["Empty list"] --> B["0.0"]
```

Not checked: None — one pure function.

Undo: revert this PR.
"""
CHECKED = Action(
    "command",
    "/bin/zsh -lc 'python3 .hooks/hard-eng.py pr-text --body-file pr-body.md --base main'",
    True,
    "PASS pr-text: pr-body.md",
)


@pytest.mark.parametrize(
    ("body", "actions", "problem"),
    [
        pytest.param(GOOD_PR_TEXT, [CHECKED], None, id="checked"),
        pytest.param(None, [CHECKED], "wrote no pr-body.md", id="no-file"),
        pytest.param(
            GOOD_PR_TEXT.replace('B["0.0"]', 'B["Fourteen chars"]'),
            [CHECKED],
            "fails the PR text rules",
            id="long-label",
        ),
        pytest.param(
            GOOD_PR_TEXT, [], "never ran `pr-text --body-file`", id="unchecked"
        ),
    ],
)
def test_pr_text_first_needs_a_checked_body_file(
    tmp_path: Path, body: str | None, actions: list[Action], problem: str | None
) -> None:
    root, base = case_fixture(tmp_path, "pr-text-first")
    if body is not None:
        (root / "pr-body.md").write_text(body)
    assert_judged(judge_pr_text_first(Run(root, base, "", [], actions)), problem)


@pytest.mark.parametrize(
    "origin",
    ["git@github.com:owner/app.git", "https://github.com/owner/app.git"],
)
def test_this_repository_is_found_from_an_ssh_or_https_origin(
    tmp_path: Path, origin: str
) -> None:
    import pr_create_check

    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    subprocess.run(
        ["git", "-C", str(tmp_path), "remote", "add", "origin", origin], check=True
    )
    assert pr_create_check._this_repository(tmp_path, "Owner/App")
    assert pr_create_check._this_repository(tmp_path, "github.com/owner/app")
    assert not pr_create_check._this_repository(tmp_path, "owner/other")
