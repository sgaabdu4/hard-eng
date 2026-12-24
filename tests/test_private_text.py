"""An added line that holds a private path or ID is refused in documents, commit messages and plans (#1618, #1399)."""

import json
import subprocess
from collections.abc import Callable
from pathlib import Path
from typing import cast

import pytest
from comments import validate_suppressions
from conftest import commit, default_policy, git
from test_comments import switch_root

HOME = "/home/" + "sample/brief.md"
HOME_WORDS = (
    "holds a home-folder path; write the path relative to the project, or as `~/…`"
)


DOCUMENT_WORDS = f"{HOME_WORDS} or `/home/user/…`, and a web route with its host, as `example.com/home/…`"


def plan_refusal(root: Path, name: str, text: str, base: str = "HEAD") -> list[str]:
    path = root / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    with pytest.raises(ValueError) as error:
        validate_suppressions(root, base)
    return str(error.value).splitlines()


@pytest.mark.parametrize("name", ["README.md", "docs/a.markdown", "docs/page.MDX"])
def test_a_home_path_in_a_markdown_document_is_refused(
    tmp_path: Path, name: str
) -> None:
    root = switch_root(tmp_path, "PLAN.md", "Title\n")
    text = f"Title\nBrief: {HOME}\n"
    assert plan_refusal(root, name, text) == [f"{name}:2 {DOCUMENT_WORDS}"]


@pytest.mark.parametrize("account", ["user", "username", "you", "yourname", "name"])
def test_a_placeholder_account_passes_in_a_document(
    tmp_path: Path, account: str
) -> None:
    root = switch_root(tmp_path, "README.md", "")
    lines = [
        f"/home/{account}/x",
        f"/Users/{account}.",
        "C:\\Users\\" + account,
        "/Users/<name>/x",
    ]
    (root / "README.md").write_text("\n".join(lines) + "\n")
    validate_suppressions(root, "HEAD")
    longer = "/Users/" + account + "-sample/x"
    assert plan_refusal(root, "README.md", f"{longer}\n") == [
        f"README.md:1 {DOCUMENT_WORDS}"
    ]


def test_only_added_lines_of_the_projects_own_documents_are_judged(
    tmp_path: Path,
) -> None:
    root = switch_root(tmp_path, "docs/old.md", f"Brief: {HOME}\n")
    (root / "docs/old.md").write_text(f"Brief: {HOME}\nA new line.\n")
    for name in (
        "app/main.py",
        "Dockerfile",
        "notes.txt",
        ".agents/skills/x/SKILL.md",
        ".claude/rules/x.md",
        ".hooks/notes.md",
    ):
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(f"# {HOME}\n")
    validate_suppressions(root, "HEAD")


@pytest.mark.parametrize("slash", ["\\", "\\\\", "/"])
def test_the_windows_home_form_is_refused(tmp_path: Path, slash: str) -> None:
    from pr_text import body_problems
    from test_pr_text import _VALID

    path = slash.join(["C:", "Users", "sample", "brief.md"])
    root = switch_root(tmp_path, "PLAN.md", "Title\n")
    (root / "PLAN.md").write_text(f"Title\n{path}\n")
    assert plan_refusal(root, "README.md", f"Brief: {path}\n") == [
        f"PLAN.md:2 {HOME_WORDS}",
        f"README.md:1 {DOCUMENT_WORDS}",
    ]
    line = len(_VALID.splitlines()) + 1
    assert body_problems(f"{_VALID}Brief: {path}\n") == [f"PR body:{line} {HOME_WORDS}"]
    assert body_problems(f"{_VALID}The {slash}Users{slash} folder.\n") == []
    mixed = f"C:{slash}Users{slash}user and {path}"
    assert plan_refusal(root, "README.md", f"{mixed}\n")[1:] == [
        f"README.md:1 {DOCUMENT_WORDS}"
    ]


def test_a_home_path_in_a_commit_message_is_refused(tmp_path: Path) -> None:
    from commit_attribution import validate_attribution

    root = switch_root(tmp_path, ".claude/settings.json", "{}\n")
    base = commit_message(root, f"Before the branch\n\nBrief: {HOME}")
    commit_message(root, "Change\n\nBrief: /home/user/brief.md")
    settings = root / ".claude/settings.json"
    settings.write_text('{"attribution": {"commit": ""}}\n')
    commit(root, "Turn attribution off")
    validate_attribution(root, base)
    revision = commit_message(root, f"Change\n\nBrief: {HOME}")[:7]
    windows = "C:\\Users\\sample\\brief.md"
    second = commit_message(root, f"Change {windows}")[:7]
    with pytest.raises(ValueError) as error:
        validate_attribution(root, base)
    assert str(error.value).splitlines() == [
        f"Commit {second} message:1 {DOCUMENT_WORDS}; reword the commit to fix it",
        f"Commit {revision} message:3 {DOCUMENT_WORDS}; reword the commit to fix it",
    ]
    settings.write_text("{}\n")
    validate_attribution(root, base)


def commit_message(root: Path, message: str) -> str:
    git(root, "commit", "--allow-empty", "-qm", message)
    return git(root, "rev-parse", "HEAD")


@pytest.mark.parametrize(
    "path",
    [
        "/tmp/build-7/run.log",
        "/private/tmp/build-7",
        "/var/tmp/build-7",
        "/private/var/tmp/build-7",
        "/var/folders/ab/T/x",
        "file:///private/var/folders/ab",
    ],
)
def test_a_temp_folder_path_in_a_plan_is_refused(tmp_path: Path, path: str) -> None:
    root = switch_root(tmp_path, "PLAN.md", "Title\n")
    words = "holds a temp-folder path; write the path relative to the project, or as `$TMPDIR/…`"
    assert plan_refusal(root, "PLAN.md", f"Title\nLog: `{path}`\n") == [
        f"PLAN.md:2 {words}"
    ]
    portable = "/tmp `/tmp/` /tmp/<name> $TMPDIR/x ~/tmp/x app/var/tmp/x /tmpfs/x"
    (root / "PLAN.md").write_text(f"Title\n{portable}\n")
    (root / "README.md").write_text(f"Log: {path}\n")
    validate_suppressions(root, "HEAD")


UUID = "0199a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"


@pytest.mark.parametrize(
    "line",
    [
        "Built in session_" + "01" + "Ab1" * 7,
        "https://claude.ai/code/session_" + "01" + "x" * 22,
        "https://chatgpt.com/codex/tasks/task_e_" + "0a" * 16,
        f"Task {UUID} built it",
        f"thread id: `{UUID}`",
        f'"session_id": "{UUID}"',
        f"codex://threads/{UUID.upper()}",
    ],
)
def test_an_agent_id_in_a_plan_is_refused(tmp_path: Path, line: str) -> None:
    root = switch_root(tmp_path, "PLAN.md", "Title\n")
    words = "holds an agent task, thread or session ID; remove it, or name the work in words"
    assert plan_refusal(root, "PLAN.md", f"Title\n{line}\n") == [f"PLAN.md:2 {words}"]
    other = f"Order {UUID}; subtask {UUID}; session_start; task_id; a task and {UUID}"
    (root / "PLAN.md").write_text(f"Title\n{other}\n")
    (root / "README.md").write_text(f"{line}\n")
    validate_suppressions(root, "HEAD")


def test_a_replaced_commit_id_in_a_plan_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = switch_root(tmp_path, "PLAN.md", "Title\n")
    start = git(root, "rev-parse", "HEAD")
    replaced = commit_message(root, "Before the rebase")
    git(root, "reset", "-q", "--soft", start)
    head = commit_message(root, "After the rebase")
    git(root, "switch", "-qc", "trunk", start)
    base_only = commit_message(root, "Only on the base branch")
    git(root, "switch", "-q", "-")
    blob = git(root, "rev-parse", "HEAD:PLAN.md")
    calls = git_calls(monkeypatch)

    kept = f"Title\n{start} {base_only[:12]} {blob[:9]} deadbeef99 1234567\n"
    (root / "PLAN.md").write_text(kept)
    validate_suppressions(root, "trunk")
    assert calls.count("rev-list") == 1

    for word in (replaced[:7], replaced, head[:7]):
        lines = plan_refusal(root, "PLAN.md", f"{kept}Red at `{word}`.\n", "trunk")
        assert lines == [
            (
                f"PLAN.md:3 names commit {word}, which no base branch, release branch or tag in this clone holds; "
                "cite a commit that one of them holds, or name the change in words, as `on the final code, 212 tests passed`"
            )
        ]

    calls.clear()
    (root / "PLAN.md").write_text(f"Title\nNo ID: {replaced[:6]} x{replaced[:8]}\n")
    (root / "README.md").write_text(f"{replaced}\n")
    validate_suppressions(root, "trunk")
    assert "rev-list" not in calls

    commit(root, "Keep the plan")
    (root / "PLAN.md").write_text(f"Title\nRed at {replaced}.\n")
    commit(root, "Cite it")
    (root / "PLAN.md").write_text(f"Title\nRed at {replaced}.\nMore.\n")
    validate_suppressions(root, "HEAD")


def test_only_a_shipping_block_adds_a_release_branch_to_the_commit_rule(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from plan_private import plan_refusals

    root = switch_root(tmp_path, "PLAN.md", "Title\n")
    start = git(root, "rev-parse", "HEAD")
    git(root, "switch", "-qc", "trunk")
    released = commit_message(root, "Only on the release branch")
    git(root, "switch", "-q", "-")
    git(root, "update-ref", "refs/remotes/origin/trunk", released)
    plans = {"PLAN.md": [(2, f"Red at {released}.")]}
    refused = [
        (
            f"PLAN.md:2 names commit {released}, which no base branch, release branch or tag in this clone holds; "
            "cite a commit that one of them holds, or name the change in words, as `on the final code, 212 tests passed`"
        )
    ]
    starts = git_starts(monkeypatch)
    assert plan_refusals(root, plans, start) == refused
    assert starts == ["rev-list"]

    config = root / "hard-eng.gates.json"
    config.write_text(json.dumps({"shipping": {**default_policy(), "base": "trunk"}}))
    starts.clear()
    assert plan_refusals(root, plans, start) == []
    assert starts == ["rev-list"]

    git(root, "update-ref", "refs/remotes/origin/trunk", start)
    git(root, "branch", "-f", "trunk", start)
    assert plan_refusals(root, plans, start) == refused


@pytest.mark.parametrize("missing", ["base", "release branch", "readable block"])
def test_the_commit_rule_says_nothing_when_a_reference_is_unknown(
    tmp_path: Path, missing: str
) -> None:
    from plan_private import plan_refusals

    root = switch_root(tmp_path, "PLAN.md", "Title\n")
    start = git(root, "rev-parse", "HEAD")
    lost = commit_message(root, "Before the rebase")
    git(root, "reset", "-q", "--soft", start)
    plans = {"PLAN.md": [(2, f"Red at {lost}.")]}
    assert len(plan_refusals(root, plans, start)) == 1
    if missing != "base":
        block = {**default_policy(), "base": "trunk"} if "branch" in missing else 1
        (root / "hard-eng.gates.json").write_text(json.dumps({"shipping": block}))
    assert plan_refusals(root, plans, "gone" if missing == "base" else start) == []


def test_a_missing_commit_in_a_partial_clone_starts_no_fetch(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from plan_private import plan_refusals

    monkeypatch.setenv("GIT_ALLOW_PROTOCOL", "file")
    source = switch_root(tmp_path, "PLAN.md", "Title\n")
    start = git(source, "rev-parse", "HEAD")
    lost = commit_message(source, "Before the rebase")
    git(source, "reset", "-q", "--soft", start)
    git(source, "config", "uploadpack.allowFilter", "true")
    git(source, "config", "uploadpack.allowAnySHA1InWant", "true")
    clone = tmp_path / "clone"
    git(source, "clone", "-q", "--filter=blob:none", source.as_uri(), str(clone))
    assert plan_refusals(clone, {"PLAN.md": [(2, lost)]}, "HEAD") == []
    assert lost not in git(
        clone, "cat-file", "--batch-all-objects", "--batch-check=%(objectname)"
    )
    git(clone, "cat-file", "-e", lost)


def git_starts(monkeypatch: pytest.MonkeyPatch) -> list[str]:
    """The Git command of each process that starts through `subprocess.run`."""
    starts: list[str] = []
    real = cast(Callable[..., object], subprocess.run)

    def spy(command: list[str], *args: object, **kwargs: object) -> object:
        starts.append(command[1] if command[0] == "git" else command[0])
        return real(command, *args, **kwargs)

    monkeypatch.setattr(subprocess, "run", spy)
    return starts


@pytest.mark.parametrize(
    ("line", "words"),
    [
        ("Log: /tmp/build-7/run.log", "temp"),
        (f"Built in thread {UUID}", "agent"),
        ("See https://claude.ai/code/session_" + "01" + "x" * 22, "agent"),
    ],
)
def test_a_temp_path_or_agent_id_in_a_pr_body_is_refused(line: str, words: str) -> None:
    from pr_text import body_problems
    from test_pr_text import _VALID

    refusal = {
        "temp": "holds a temp-folder path; write the path relative to the project, or as `$TMPDIR/…`",
        "agent": "holds an agent task, thread or session ID; remove it, or name the work in words",
    }[words]
    number = len(_VALID.splitlines()) + 1
    assert body_problems(f"{_VALID}{line}\nMore.\n") == [f"PR body:{number} {refusal}"]
    assert body_problems(f"{_VALID}Commit {'0a' * 20} in /tmp/<name>.\n") == []


@pytest.mark.parametrize(
    "footer",
    [
        "---\n_Generated by [Claude Code](https://claude.ai/code/{})_\n",
        "🤖 Generated with [Claude Code](https://claude.com/claude-code)\n\nhttps://claude.ai/code/{}\n",
        "🤖 Generated with [Claude Code](https://claude.com/claude-code)\n\nhttps://claude.ai/code/{}\n\n<!-- made-by: x -->\n",
    ],
)
def test_the_session_link_of_the_claude_footer_passes_in_a_pr_body(footer: str) -> None:
    from pr_text import body_problems
    from test_pr_text import _VALID

    session = "session_" + "01" + "x" * 22
    body = f"{_VALID}\n{footer.format(session)}"
    assert body_problems(body) == []
    (number,) = (n for n, line in enumerate(body.splitlines(), 1) if session in line)
    assert body_problems(f"{body}Text after it.\n") == [
        f"PR body:{number} holds an agent task, thread or session ID; remove it, or name the work in words"
    ]


def git_calls(monkeypatch: pytest.MonkeyPatch) -> list[str]:
    """One entry for each Git `rev-list` process that starts through `subprocess.run`."""
    calls: list[str] = []
    real = cast(Callable[..., object], subprocess.run)

    def spy(command: list[str], *args: object, **kwargs: object) -> object:
        if command[0] == "git":
            calls.extend(word for word in command if word == "rev-list")
        return real(command, *args, **kwargs)

    monkeypatch.setattr(subprocess, "run", spy)
    return calls
