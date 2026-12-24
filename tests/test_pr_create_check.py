"""A PR body that breaks the PR text rules is refused before the PR opens or its text changes."""

import json
import os
import shlex
import subprocess
import sys
from pathlib import Path
from unittest.mock import Mock

import pytest
from agent_actions import Action
from agent_checks import Run
from agent_fixtures import judge_pr_text_first
from conftest import SOURCE, commit, default_policy, git
from gate_config import JsonObject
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


def bash_arguments(command: str) -> list[str]:
    passed = subprocess.run(
        ["bash", "-c", 'gh() { printf "%s\\0" "$@"; }\n' + command],
        capture_output=True,
        check=True,
    ).stdout.decode()
    return passed.split("\0")[:-1]


@pytest.mark.parametrize(
    "form",
    [
        'gh pr create --title "Fix the list (#881)" --body-file {}',
        "gh pr create --title 'Keep a; b & c' --body-file {}",
        'gh pr edit 12 --title "-R other/repo (#881)" --body-file {}',
        'gh pr create --title "-b loses input" \\\n  --body-file {}',
    ],
)
@pytest.mark.parametrize("body", ["failing.md", "passing.md"])
def test_a_quoted_title_is_checked_on_the_body_file_that_bash_passes(
    bodies: Path, form: str, body: str
) -> None:
    command = form.format(body)
    passed = bash_arguments(command)
    assert passed[passed.index("--body-file") + 1] == body
    refusal = bash(command, bodies)
    assert LABEL in refusal if body == "failing.md" else refusal == ""


@pytest.mark.parametrize(
    "form",
    [
        'gh pr create --title "-R other/repo (#881)" --body-file {}',
        'gh pr edit 12 --title "-R other/repo" --body-file {}',
        'gh pr create --title "-b loses input" --body-file {}',
        "gh pr create --draft --body-file {} --base develop",
        "gh pr create -t T -B develop --body-file={}",
    ],
)
def test_the_hook_reads_the_body_file_that_gh_opens(tmp_path: Path, form: str) -> None:
    import pr_create_check

    missing = str(tmp_path / "missing" / "body.md")
    command = form.format(missing)
    subprocess.run(["git", "init", "-q"], cwd=tmp_path, check=True)
    remote = ["git", "remote", "add", "origin", "https://github.com/o/r.git"]
    subprocess.run(remote, cwd=tmp_path, check=True)
    real = os.pathsep.join(
        part
        for part in os.environ["PATH"].split(os.pathsep)
        if not Path(part).name.startswith("hard-eng-seal-")
    )
    environment = {"PATH": real, "HOME": str(tmp_path)}
    environment |= {"GH_TOKEN": "unused", "GH_PROMPT_DISABLED": "1"}
    shown = subprocess.run(
        ["bash", "-c", command],
        cwd=tmp_path,
        env=environment,
        capture_output=True,
        text=True,
        check=False,
    ).stderr
    arguments = shlex.split(command)[3:]
    flags = pr_create_check._flag_positions(arguments)
    read = pr_create_check._body_file(arguments, flags, "create" in command)
    assert f"open {missing}: no such file" in shown
    assert read == missing


@pytest.mark.parametrize(
    "command",
    [
        "gh pr create --title T # --body-file passing.md",
        'gh pr create --title T --body-file "passing\\$.md"',
        "gh pr create --title 'a\\\nb' --body-file passing.md",
        "gh pr edit 12 --title Fix#881 --body-file failing.md",
        "gh pr create --title T --body-file failing.md # --dry-run",
    ],
)
def test_a_form_that_shlex_reads_unlike_bash_is_refused(
    bodies: Path, command: str
) -> None:
    joined = command.replace("\\\n", "")
    readings = (shlex.split(joined)[1:], shlex.split(joined, comments=True)[1:])
    assert any(reading != bash_arguments(command) for reading in readings)
    assert "one `--body-file <file>` that exists now" in bash(command, bodies)


@pytest.mark.parametrize(
    "command",
    [
        "cat > n.md <<'EOF'\n# don't\nEOF\ngh pr edit 12 --body-file failing.md",
        "echo $# ; gh pr edit 12 --body-file failing.md",
        "echo hi >out#x; gh pr create --title T --body-file failing.md",
        "gh pr create --title T --body-file failing.md # --dry-run",
        "gh pr create --title T --body-file failing.md \\\n# --dry-run",
        "gh pr create --title $'a\\'' --body-file failing.md # ' --dry-run",
        "gh pr create --title --dry-run --body-file failing.md",
        "gh pr edit 12 --title Fix#881 --body-file failing.md",
        "echo $'\\'' ; gh pr edit 12 --body-file failing.md\necho '",
        "gh pr $'edit' 12 --body-file failing.md",
        "$'\\x67'h pr edit 12 --body-file failing.md",
        'echo "$(gh pr edit 12 --body-file failing.md)"',
        'echo "`gh pr edit 12 --body-file failing.md`"',
        "bash <<'EOF'\ngh pr edit 12 --body-file failing.md\nEOF",
        "cat <<EOF\n$(gh pr edit 12 --body-file failing.md)\nEOF",
        "cat <<EOF\n`gh pr edit 12 --body-file failing.md`\nEOF",
        "bash <<-EOF\n\tgh pr edit 12 --body-file failing.md\n\tEOF",
        "bash <<< 'gh pr edit 12 --body-file failing.md'",
        "echo \"$($'\\x67h' pr edit 12 --body-file failing.md)\"",
        "echo \"`$'\\x67h' pr edit 12 --body-file failing.md`\"",
        "cat <<EOF\n$($'\\x67h' pr edit 12 --body-file failing.md)\nEOF",
        'echo "$(echo \\) ; gh pr edit 12 --body-file failing.md)"',
        'echo "$(case x in x) gh pr edit 12 --body-file failing.md;; esac)"',
        'echo "$(echo hi # )\ngh pr edit 12 --body-file failing.md)"',
        'x=a; echo "$(echo ${x%)} ; gh pr edit 12 --body-file failing.md)"',
        "echo \"$(echo $'\\')' ; gh pr edit 12 --body-file failing.md)\"",
        'echo "`echo \\"q\\" \\`gh pr edit 12 --body-file failing.md\\``"',
        "cat <<EOF\n\\\"'$(gh pr edit 12 --body-file failing.md)'\\\"\nEOF",
        "cat <<EOF\nx\\\\\nEOF\ngh pr edit 12 --body-file failing.md",
    ],
)
def test_the_hook_refuses_each_command_where_bash_runs_a_pr_body_write(
    bodies: Path, command: str
) -> None:
    assert bash_writes(command, bodies)
    assert bash(command, bodies) != ""


def bash_writes(command: str, cwd: Path) -> bool:
    """Whether bash, with a `gh` function that each shell it starts records, runs a PR open or a body write."""
    recorder = 'gh() { printf "%s\\0" "$@" >&2; echo >&2; }; export -f gh\n'
    shown = subprocess.run(
        ["bash", "-c", recorder + command],
        cwd=cwd,
        capture_output=True,
        text=True,
        check=False,
    )
    calls = [line.split("\0") for line in shown.stderr.splitlines() if "\0" in line]
    return any(call[:2] == ["pr", "create"] or "--body-file" in call for call in calls)


@pytest.mark.parametrize(
    "command",
    [
        "cat > note.md <<'EOF'\nRun gh pr edit 12 --body-file b.md; don't wait.\nEOF",
        "cat > note.md <<EOF\ngh pr edit 12 --body-file b.md, don't\nEOF",
        "cat > note.md <<-'EOF'\n\tgh pr create, don't\n\tEOF\necho done",
        "gh pr edit 12 --add-label docs \\\n# don't",
        'cat > n.json <<EOF\n{"run": "gh pr edit 12 --body-file b.md", "say": "6\\" wide"}\nEOF',
        "cat > note.md <<EOF\nnever gh pr edit 12 --body-file b.md \\\nEOF",
        "echo \"$(cat <<'EOF'\nRefuse gh pr edit 12 --body-file b.md; don't.\nEOF\n)\"",
    ],
)
def test_the_hook_passes_each_command_where_bash_runs_no_pr_body_write(
    bodies: Path, command: str
) -> None:
    assert not bash_writes(command, bodies)
    assert bash(command, bodies) == ""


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
        "gh pr create --title 'a\\\nb' --body-file passing.md",
        "gh pr edit 12 --title Fix#881 --body-file failing.md",
        "gh pr create --title Fix\\ 881 --body-file passing.md",
        "gh pr create --title --dry-run --body Summary",
        "cd . && gh pr create --dry-run --title T --body Summary",
        'gh pr create --dry-run --title T --body "$(gh pr edit 12 -F failing.md)"',
        "gh pr edit 12 --attach a.png",
        "gh pr create --title T --body-file passing.md --recover saved.json",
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
        "gh pr edit 12 --add-label docs # don't",
        "true ; # gh pr edit 12 --body-file failing.md",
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


@pytest.mark.parametrize(
    ("command", "refused"),
    [
        ("gh pr create --draft --title T --body-file passing.md", True),
        ("gh pr create -d --title T --body-file passing.md", True),
        ("gh pr create --draft=true --title T --body-file passing.md", True),
        ("gh pr create --draft=false --title T --body-file passing.md", False),
        ("gh pr create --title --draft --body-file passing.md", False),
        ("gh pr create --title T --body-file passing.md", False),
    ],
)
def test_a_draft_pr_is_refused_when_it_opens(
    bodies: Path, command: str, refused: bool
) -> None:
    assert ("open it ready" in bash(command, bodies)) is refused
    create = "mcp__t3-code__pull_request_create"
    tool: dict[str, object] = {
        "tool_name": create,
        "tool_input": {"title": "T", "body": PASSING},
    }
    assert refusal(tool) == ""
    tool["tool_input"] = {"title": "T", "body": PASSING, "draft": True}
    assert "open it ready" in refusal(tool)


def test_other_commands_load_no_pr_text_module() -> None:
    script = f"""
import sys
sys.path.insert(0, {str(SOURCE / ".hooks")!r})
import polling
for command in ("git status", "gh pr view 12 --json createdAt", "gh pr list --search 'edit in:title'", "gh pr list --search '\\"pr edit\\" in:title'", "rg 'gh pr (create|edit)' .hooks", "python3 -m pytest tests", "git submodule update --init", "git commit -m 'update the create step'"):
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


def test_a_named_pr_edit_accepts_the_session_repository_match(
    bodies: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import pr_create_check

    session = bodies / "session"
    session.mkdir()

    def match(root: Path, named: str, env: dict[str, str] | None = None) -> bool:
        return root == session and named == "owner/project"

    monkeypatch.setattr(pr_create_check, "_this_repository", match)
    command = "gh pr edit 12 --repo owner/project --body-file failing.md"
    problem = pr_create_check.pr_write_problem(
        command, str(bodies), bodies, session=session
    )
    assert problem is not None and LABEL in problem


@pytest.fixture
def branch_on_develop(repository: Path) -> Path:
    policy = {**default_policy(), "base": "develop"}
    (repository / "hard-eng.gates.json").write_text(json.dumps({"shipping": policy}))
    git(
        repository,
        "update-ref",
        "refs/remotes/origin/main",
        commit(repository, "gates"),
    )
    git(
        repository,
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    )
    for number in range(300):
        (repository / f"develop-{number}.txt").write_text(f"{number}\n")
    develop = commit(repository, "develop is 300 files ahead of main")
    git(repository, "update-ref", "refs/remotes/origin/develop", develop)
    git(repository, "checkout", "-qb", "feature")
    (repository / "feature.txt").write_text("one file\n")
    commit(repository, "the branch's own file")
    (repository / "body.md").write_text(PASSING)
    return repository


@pytest.mark.parametrize("target", ["--base main ", "-B main ", "", "host tool"])
def test_a_pr_into_a_base_that_inflates_its_files_is_refused(
    branch_on_develop: Path, target: str
) -> None:
    import pr_create_check

    root = branch_on_develop
    problem = (
        pr_create_check.pr_tool_problem(
            "mcp__t3-code__pull_request_create",
            {"title": "T", "body": PASSING, "base": "main"},
            root,
            str(root),
        )
        if target == "host tool"
        else pr_create_check.pr_write_problem(
            f"gh pr create {target}--title T --body-file body.md", str(root), root
        )
    )
    assert (
        problem is not None and "301 files" in problem and "--base develop" in problem
    )


@pytest.mark.parametrize(
    "command",
    [
        "gh pr create --base develop --title T --body-file body.md",
        "gh pr create --base main --head develop --title T --body-file body.md",
        "gh pr create --base main --head owner:feature --title T --body-file body.md",
    ],
)
def test_a_pr_into_its_own_base_or_from_another_head_passes(
    branch_on_develop: Path, command: str
) -> None:
    import pr_create_check

    root = branch_on_develop
    assert pr_create_check.pr_write_problem(command, str(root), root) is None


def test_a_release_or_hotfix_into_the_default_branch_passes(
    branch_on_develop: Path,
) -> None:
    import pr_create_check

    root, command = (
        branch_on_develop,
        "gh pr create --base main --title T --body-file body.md",
    )
    git(root, "checkout", "-qb", "develop", "refs/remotes/origin/develop")
    assert pr_create_check.pr_write_problem(command, str(root), root) is None
    git(root, "checkout", "-qb", "hotfix/login", "refs/remotes/origin/main")
    (root / "login.txt").write_text("fixed\n")
    commit(root, "the hotfix")
    assert pr_create_check.pr_write_problem(command, str(root), root) is None


def test_a_pr_from_a_named_head_is_measured_from_that_branch(
    branch_on_develop: Path,
) -> None:
    import pr_create_check

    root = branch_on_develop
    git(root, "checkout", "-qb", "other", "refs/remotes/origin/main")
    command = "gh pr create --base main --head feature --title T --body-file body.md"
    problem = pr_create_check.pr_write_problem(command, str(root), root)
    assert problem is not None and "301 files" in problem
    tool = pr_create_check.pr_tool_problem(
        "mcp__t3-code__pull_request_create",
        {"title": "T", "body": PASSING, "base": "main", "head": "feature"},
        root,
        str(root),
    )
    assert tool is not None and "301 files" in tool


@pytest.mark.parametrize("session_base", ["develop", "main"])
def test_a_sibling_pr_checks_both_shipping_bases(
    branch_on_develop: Path, session_base: str
) -> None:
    import pr_create_check

    root = branch_on_develop
    sibling = root.with_name("old-base")
    git(root, "worktree", "add", "-qb", "old-policy", str(sibling))
    sibling_base = "main" if session_base == "develop" else "develop"
    for checkout, base in ((root, session_base), (sibling, sibling_base)):
        policy = {**default_policy(), "base": base}
        (checkout / "hard-eng.gates.json").write_text(json.dumps({"shipping": policy}))
    (sibling / "body.md").write_text(PASSING)
    for head in ("--head feature ", ""):
        command = f"gh pr create --base main {head}--body-file body.md"
        problem = pr_create_check.pr_write_problem(
            command, str(sibling), sibling, session=root
        )
        assert problem is not None and "--base develop" in problem


def _no_block_problem(*_arguments: object) -> None:
    return None


def test_a_guarded_base_check_reads_the_session_checkout_without_the_guarded_runner(
    branch_on_develop: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import pr_create_check
    import worktree_guard

    root = branch_on_develop
    runner = Mock(wraps=worktree_guard.guarded_run)
    monkeypatch.setattr(worktree_guard, "guarded_run", runner)
    env = worktree_guard.guarded_git_env()
    plain = pr_create_check.base_problem(root, str(root), "main", None)
    own = pr_create_check.base_problem(
        root, str(root), "main", None, env=env, session=root
    )
    assert plain and own == plain
    assert runner.call_count == 0
    other = pr_create_check.base_problem(root, str(root), "main", None, env=env)
    assert other == plain
    assert runner.call_count > 0, (
        "a guarded read of another checkout goes through the runner"
    )


def test_two_worktrees_with_the_same_shipping_base_compare_a_pr_once(
    branch_on_develop: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import pr_create_check
    import shipping

    root = branch_on_develop
    sibling = root.with_name("same-policy")
    git(root, "worktree", "add", "-qb", "same-policy", str(sibling))
    git(root, "update-ref", "refs/remotes/origin/nearby", "refs/remotes/origin/develop")
    (sibling / "body.md").write_text(PASSING)
    policies: list[Path] = []
    lines, read = Mock(wraps=pr_create_check._lines), shipping.kept_text

    def read_policy(path: Path) -> str:
        policies.append(path.parent)
        return read(path)

    monkeypatch.setattr(pr_create_check, "_lines", lines)
    monkeypatch.setattr(shipping, "kept_text", read_policy)
    command = "gh pr create --base nearby --body-file body.md"
    assert (
        pr_create_check.pr_write_problem(command, str(sibling), sibling, session=root)
        is None
    )
    assert set(policies) == {root, sibling}
    asked = [call.args for call in lines.call_args_list]
    assert [words[-1] for words in asked if words[1] == "diff"] == [
        "refs/remotes/origin/nearby...HEAD",
        "refs/remotes/origin/develop...HEAD",
    ]


def _screen_change(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, Path]:
    """A project with a changed screen file, and a body folder that holds a Before and an After picture."""
    import look
    from test_pr_text import _project

    monkeypatch.setattr(look, "block_problem", _no_block_problem)
    root = _project(tmp_path, ui_paths=["src/**"])
    (root / "src").mkdir()
    (root / "src/App.ts").write_text("export const a = 2;\n")
    folder = tmp_path / "body"
    folder.mkdir()
    (folder / "before.png").write_bytes(b"png")
    (folder / "after.png").write_bytes(b"png")
    return root, folder


def test_the_create_hook_refuses_a_screen_change_without_pictures(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import pr_create_check
    from test_pr_text import _VALID

    root, folder = _screen_change(tmp_path, monkeypatch)
    command = "gh pr create --title T --base HEAD --body-file body.md"
    (folder / "body.md").write_text(_VALID)
    problem = pr_create_check.pr_write_problem(command, str(folder), root)
    assert problem is not None
    assert problem.startswith("UI changes require distinct Before and After")
    pair = "Before: ![before](before.png)\n\nAfter: ![after](after.png)\n"
    (folder / "body.md").write_text(_VALID + pair)
    attached = f"{command} --attach before.png --attach after.png"
    assert pr_create_check.pr_write_problem(attached, str(folder), root) is None
    (folder / "body.md").write_text(_VALID)
    edit = "gh pr edit 12 --body-file body.md"
    assert pr_create_check.pr_write_problem(edit, str(folder), root) is not None


def test_a_sibling_screen_create_loads_its_policy_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import pr_create_check
    import shipping
    from test_pr_text import _VALID

    root, folder = _screen_change(tmp_path, monkeypatch)
    session = tmp_path / "session"
    git(root, "worktree", "add", "-qb", "session", str(session), "main")
    pair = "Before: ![before](before.png)\n\nAfter: ![after](after.png)\n"
    (folder / "body.md").write_text(_VALID + pair)
    checked: list[Path] = []
    read_text = shipping.kept_text

    def read(path: Path) -> str:
        checked.append(path.parent)
        return read_text(path)

    monkeypatch.setattr(shipping, "kept_text", read)
    command = "gh pr create --body-file body.md --attach before.png --attach after.png"
    assert (
        pr_create_check.pr_write_problem(command, str(folder), root, session=session)
        is None
    )
    assert checked.count(root) == 1


def test_a_create_command_counts_a_local_picture_only_with_attach(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import pr_create_check
    from test_pr_text import _VALID

    root, folder = _screen_change(tmp_path, monkeypatch)
    pair = "Before: ![before](before.png)\n\nAfter: ![after](after.png)\n"
    (folder / "body.md").write_text(_VALID + pair)
    create = "gh pr create --title T --base HEAD --body-file body.md"
    unsent = pr_create_check.pr_write_problem(create, str(folder), root)
    assert unsent is not None
    assert "--attach before.png" in unsent
    one = pr_create_check.pr_write_problem(
        f"{create} --attach before.png", str(folder), root
    )
    assert one is not None
    assert "--attach after.png" in one
    both = f"{create} --attach before.png --attach=after.png"
    assert pr_create_check.pr_write_problem(both, str(folder), root) is None
    alt = f"{create} --attach 'before.png#Old screen' --attach after.png"
    assert pr_create_check.pr_write_problem(alt, str(folder), root) is None
    glab = "glab mr create --title T --target-branch HEAD --description-file body.md"
    refused = pr_create_check.pr_write_problem(glab, str(folder), root)
    assert refused is not None
    assert "uploads" in refused


@pytest.mark.parametrize(
    ("command", "refused"),
    [
        ("glab mr create --title T --description-file failing.md", LABEL),
        ("glab mr create --title T --description-file=failing.md", LABEL),
        ("glab mr update 12 --description-file failing.md", LABEL),
        ("glab mr update 12 -R group/app --description-file failing.md", ""),
        ("glab mr create --title T --draft --description-file passing.md", "ready"),
        ("glab mr create --title T -d 'Summary'", "--description-file"),
        ("glab mr update 12 --description 'Summary'", "--description-file"),
        ("glab mr create --title T --description-file passing.md", ""),
        ("glab mr update 12 --description-file passing.md --attach a.png", ""),
        ("glab mr update 12 --attach a.png", "--description-file"),
        (
            "glab mr create --title T --description-file passing.md --recover",
            "--description-file",
        ),
        ("glab mr update 12 --title New", ""),
        ("glab mr view 12", ""),
    ],
)
def test_a_glab_mr_write_with_a_failing_description_is_refused(
    bodies: Path, command: str, refused: str
) -> None:
    problem = bash(command, bodies)
    assert (refused in problem) if refused else (problem == "")


def test_a_glab_command_that_writes_no_mr_loads_no_pr_text_module() -> None:
    script = f"""
import sys
sys.path.insert(0, {str(SOURCE / ".hooks")!r})
import polling
for command in ("glab mr view 12", "glab mr list --search 'update in:title'", "glab issue create --title T"):
    polling.decision({{"tool_name": "Bash", "tool_input": {{"command": command}}}})
print(*(name in sys.modules for name in ("pr_text", "pr_create_check")))
"""
    done = subprocess.run(
        [sys.executable, "-I", "-c", script], capture_output=True, text=True, check=True
    )
    assert done.stdout.split() == ["False", "False"]


def test_the_create_hook_ignores_a_base_that_names_no_branch_here(
    tmp_path: Path,
) -> None:
    import pr_create_check
    from test_pr_text import _VALID, _project

    root = _project(tmp_path, ui_paths=["src/**"])
    (tmp_path / "body.md").write_text(_VALID)
    for command in (
        "gh pr create --title T --base nowhere --body-file body.md",
        "glab mr create --title T --target-branch nowhere --description-file body.md",
    ):
        assert pr_create_check.pr_write_problem(command, str(tmp_path), root) is None


def test_the_pr_tool_runs_the_screen_check(tmp_path: Path) -> None:
    import pr_create_check
    from test_pr_text import _VALID, _project

    root = _project(tmp_path, ui_paths=["src/**"])
    (root / "src").mkdir()
    (root / "src/App.ts").write_text("export const a = 2;\n")
    tool = "mcp__t3-code__pull_request_create"
    problem = pr_create_check.pr_tool_problem(tool, {"body": _VALID}, root, None)
    assert problem is not None
    assert problem.startswith("UI changes require distinct Before and After")


def test_the_create_hook_checks_only_the_text_of_a_pr_this_checkout_does_not_hold(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import pr_create_check
    from test_pr_text import _VALID

    root, folder = _screen_change(tmp_path, monkeypatch)
    (folder / "body.md").write_text(_VALID)
    for command in (
        "gh pr create --title T --base main --head other --body-file body.md",
        "gh pr create --title T --base nowhere --body-file body.md",
        "gh pr edit other --body-file body.md",
        "glab mr create --title T --target-branch main --source-branch other --description-file body.md",
        "glab mr update other --description-file body.md",
    ):
        assert pr_create_check.pr_write_problem(command, str(folder), root) is None
    tool = "mcp__t3-code__pull_request_create"
    other: JsonObject = {"body": _VALID, "base": "main", "head": "other"}
    assert pr_create_check.pr_tool_problem(tool, other, root, None) is None
    own = (
        "gh pr create --title T --base main --head feature/shipping --body-file body.md"
    )
    assert pr_create_check.pr_write_problem(own, str(folder), root) is not None
    held: JsonObject = {**other, "head": "feature/shipping"}
    assert pr_create_check.pr_tool_problem(tool, held, root, None) is not None
    subprocess.run(["git", "branch", "release"], cwd=root, check=True)
    for retarget in (
        "gh pr edit 12 --base release --body-file body.md",
        "glab mr update 12 --target-branch release --description-file body.md",
    ):
        assert pr_create_check.pr_write_problem(retarget, str(folder), root) is None


def test_the_create_hook_starts_no_git_process_without_screen_paths(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import pr_create_check
    from test_pr_text import _VALID, _project

    root = _project(tmp_path)
    (tmp_path / "body.md").write_text(_VALID)

    def refused(command: list[str], *_: object, **__: object) -> None:
        raise AssertionError(f"the hook started {command}")

    monkeypatch.setattr(pr_create_check.subprocess, "run", refused)
    command = "gh pr create --title T --base main --head other --body-file body.md"
    assert pr_create_check.pr_write_problem(command, str(tmp_path), root) is None
