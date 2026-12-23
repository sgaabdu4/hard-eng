"""The local `pr-text --body-file` command: text rules always, the UI evidence form only for a PR into the shipping base."""

import io
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from typing import cast

import pytest
from conftest import commit, git
from pr_text import local_body_problems, pr_text_command
from test_pr_text import _GOOD, _VALID, _project
from test_shipping import _SUMMARY, _native
from worktree_guard import guarded_diff_env


@pytest.mark.parametrize("base", [None, "main"])
def test_a_guarded_pr_needs_a_branch_point_for_a_known_base(
    tmp_path: Path, base: str | None
) -> None:
    root = _project(tmp_path, ui_paths=["src/**"])
    git(root, "switch", "--quiet", "main")
    (root / "base.txt").write_text("Base change\n")
    base_tip = commit(root, "Advance main")
    git(root, "switch", "--quiet", "--create", "topic", "main^")
    (root / "src").mkdir()
    (root / "src/ui.ts").write_text("export const visible = true;\n")
    topic = commit(root, "Change UI")
    (root / ".git/shallow").write_text(f"{base_tip}\n{topic}\n")

    assert any(
        "Cannot find a common ancestor" in problem
        for problem in local_body_problems(root, _VALID, base, None, guarded=True)
    )


def test_a_guarded_pr_treats_an_unreadable_patch_like_a_local_pr(
    tmp_path: Path,
) -> None:
    root = _project(tmp_path, ui_paths=["src/**"])
    git(root, "switch", "--quiet", "main")
    (root / "src").mkdir()
    source = root / "src/ui.ts"
    source.write_text("export const visible = true;\n")
    commit(root, "Set the original UI")
    git(root, "switch", "--quiet", "--create", "topic")
    source.write_bytes(b"export const label = '\xff';\n")

    for guarded in (False, True):
        with pytest.raises(UnicodeDecodeError):
            local_body_problems(root, _VALID, "main", None, guarded=guarded)


def test_the_local_pr_diff_disables_configured_working_tree_filters(
    repository: Path,
) -> None:
    for key, value in (("clean", "false"), ("process", "false"), ("required", "true")):
        git(repository, "config", f"filter.local=guard.{key}", value)

    env = guarded_diff_env(repository)
    assert env["GIT_NO_LAZY_FETCH"] == "1"
    assert env["GIT_ALLOW_PROTOCOL"] == ""

    for key, expected in (("clean", ""), ("process", ""), ("required", "false")):
        value = subprocess.check_output(
            ["git", "config", "--get", f"filter.local=guard.{key}"],
            cwd=repository,
            env=env,
            text=True,
        )
        assert value.strip() == expected


def test_local_body_file_for_another_base_checks_text_but_not_ui_evidence(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path, ui_paths=["src/**"])
    subprocess.run(["git", "branch", "develop"], cwd=root, check=True)
    (root / "src").mkdir()
    (root / "src/App.tsx").write_text("export const A = () => <div/>;\n")
    body = tmp_path / "body.md"
    body.write_text(_VALID)
    assert pr_text_command(root, body_file=str(body), base="develop") == 0
    assert "PASS pr-text:" in capsys.readouterr().out
    body.write_text(_GOOD)
    assert pr_text_command(root, body_file=str(body), base="develop") == 1
    assert "Not checked:" in capsys.readouterr().err
    body.write_text(_VALID)
    head = subprocess.run(
        ["git", "rev-parse", "HEAD"],
        cwd=root,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()
    for name in ("origin/develop", "origin/main", "origin/HEAD"):
        subprocess.run(
            ["git", "update-ref", f"refs/remotes/{name}", head], cwd=root, check=True
        )
    subprocess.run(["git", "branch", "-D", "develop"], cwd=root, check=True)
    for remote_only in ("develop", "origin/develop"):
        assert pr_text_command(root, body_file=str(body), base=remote_only) == 0
    capsys.readouterr()
    subprocess.run(["git", "checkout", "-qb", "hotfix/repair"], cwd=root, check=True)
    assert pr_text_command(root, body_file=str(body), base="origin/develop") == 1
    assert "UI changes require distinct Before and After" in capsys.readouterr().err
    subprocess.run(["git", "checkout", "-q", "-"], cwd=root, check=True)
    for shipping_base in (
        "main",
        "HEAD",
        head,
        "origin/main",
        "origin/HEAD",
        "refs/heads/main",
        "refs/remotes/origin/main",
    ):
        assert pr_text_command(root, body_file=str(body), base=shipping_base) == 1
        assert "UI changes require distinct Before and After" in capsys.readouterr().err


@pytest.mark.parametrize("body", ["Ordinary prose.", "/Users/" + "sample/brief.md"])
def test_plain_pr_text_loads_no_plan_modules(body: str) -> None:
    script = """
import sys
sys.path.insert(0, ".hooks")
from pr_text import body_problems
body_problems(sys.argv[1])
print(*sorted(set(sys.modules) & {"plans", "plan_parent", "plan_coverage", "secret_text"}))
"""
    loaded = subprocess.check_output(
        [sys.executable, "-I", "-c", script, body], text=True
    )
    assert loaded.strip() == ("secret_text" if body.startswith("/") else "")


@pytest.mark.parametrize("folder", ["Users", "home"])
def test_home_folder_in_a_pr_body(folder: str) -> None:
    from pr_text import body_problems

    path = f"/{folder}/sample/brief.md"
    line = len(_VALID.splitlines()) + 1
    body = f"{_VALID}Brief: {path}\n\nfile://{path}\n"
    assert body_problems(body) == [
        f"PR body:{number} holds a home-folder path; write the path relative to the project, or as `~/…`"
        for number in (line, line + 2)
    ]
    assert body_problems(body.replace(path, "~/x")) == []


@pytest.mark.parametrize(
    "path", ["~/x", "$HOME/x", "/home/<name>/x", "lib/features/home/x"]
)
def test_a_portable_path_in_a_pr_body_passes(path: str) -> None:
    from pr_text import body_problems

    assert body_problems(f"{_VALID}Brief: {path}\n") == []


def test_a_body_that_does_not_open_with_summary_fails() -> None:
    from pr_text import body_problems

    summary = "## Summary\n\n- One change.\n\n"
    rest = _VALID.removeprefix(_SUMMARY)
    for opening in (summary, f"\n\n{summary}", "## Summary  \n\n- One change.\n\n"):
        assert body_problems(opening + rest) == []
    for opening in (
        "",
        "# Summary\n\n",
        "Intro.\n\n" + summary,
        "## Summary of it\n\n",
        "    ## Summary\n\n",
    ):
        assert any("`## Summary`" in found for found in body_problems(opening + rest))


def _no_block_problem(*_arguments: object) -> None:
    return None


def test_a_local_picture_path_counts_in_a_body_file_not_sent_yet(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    import look
    from test_pr_text import _ui_problem

    monkeypatch.setattr(look, "block_problem", _no_block_problem)
    root = _project(tmp_path, ui_paths=["src/**"])
    (root / "src").mkdir()
    (root / "src/App.ts").write_text("export const a = 2;\n")
    folder = tmp_path / "pictures"
    folder.mkdir()
    for name in ("before.png", "after.png"):
        (folder / name).write_bytes(b"png")
    body = folder / "body.md"
    pair = "Before: ![before](before.png)\n\nAfter: ![after](after.png)\n"
    body.write_text(_VALID + pair)
    assert pr_text_command(root, body_file=str(body), base="HEAD") == 0
    assert "PASS pr-text:" in capsys.readouterr().out
    (folder / "after.png").unlink()
    assert pr_text_command(root, body_file=str(body), base="HEAD") == 1
    assert "after.png" in capsys.readouterr().err
    (tmp_path / "remote").mkdir()
    problem, _ = _ui_problem(
        tmp_path / "remote",
        monkeypatch,
        _VALID + pair,
        [{"filename": "src/App.ts", "patch": "+export const a = 2;"}],
    )
    assert problem is not None
    assert problem.startswith("UI changes require distinct Before and After")
    (folder / "after.png").write_bytes(b"png")
    monkeypatch.chdir(folder)
    monkeypatch.setattr(sys, "stdin", io.StringIO(_VALID + pair))
    assert pr_text_command(root, body_file="-", base="HEAD") == 1
    assert "UI changes require distinct Before and After" in capsys.readouterr().err


def test_a_local_body_check_ignores_screen_changes_made_on_the_base_after_the_fork(
    tmp_path: Path,
) -> None:
    from pr_text import local_body_problems

    root = _project(tmp_path, ui_paths=["src/**"])
    _native(root, "switch", "-q", "main")
    (root / "src").mkdir()
    (root / "src/App.ts").write_text("export const a = 2;\n")
    _native(root, "add", "--all")
    _native(root, "commit", "-qm", "screen on the base")
    _native(root, "switch", "-q", "feature/shipping")
    assert local_body_problems(root, _VALID, "main", None) == []


def guarded_retry_check(root: Path, calls: Path) -> list[str]:
    import local_ui_proof

    local_ui_proof.FORMATTED.clear()
    problems = local_body_problems(root, _VALID, "origin/main", None, guarded=True)
    assert calls.exists(), "the formatter must have run"
    return problems


def test_a_guarded_check_of_a_format_only_ui_file_asks_no_screen_evidence(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from test_format_only_ui import format_only_branch

    root, calls = format_only_branch(tmp_path, monkeypatch)

    assert guarded_retry_check(root, calls) == []


def git_subcommand(command: list[str]) -> str:
    words = iter(command[1:])
    for word in words:
        if word == "-c":
            next(words)
        elif not word.startswith("-"):
            return word
    return ""


def test_every_git_command_the_guarded_retry_starts_carries_the_guarded_environment(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof
    from test_format_only_ui import format_only_branch

    root, calls = format_only_branch(tmp_path, monkeypatch)
    real_start = cast(Callable[..., object], subprocess.Popen)
    real_judge = cast(Callable[..., object], local_ui_proof.without_format_only)
    inside = []
    started: list[tuple[str, dict[str, str] | None]] = []

    def spy(command: list[str], *args: object, **kwargs: object) -> object:
        if inside and command[0] == "git":
            env = cast(dict[str, str] | None, kwargs.get("env"))
            started.append((git_subcommand(command), env))
        return real_start(command, *args, **kwargs)

    def judged(*args: object, **kwargs: object) -> object:
        inside.append(True)
        try:
            return real_judge(*args, **kwargs)
        finally:
            inside.clear()

    monkeypatch.setattr(subprocess, "Popen", spy)
    monkeypatch.setattr(local_ui_proof, "without_format_only", judged)

    assert guarded_retry_check(root, calls) == []
    names = {name for name, _ in started}
    assert names >= {"status", "rev-parse", "cat-file", "ls-tree"}
    assert "worktree" not in names
    assert [
        name for name, env in started if not env or env["GIT_OPTIONAL_LOCKS"] != "0"
    ] == []


def test_a_guarded_retry_starts_no_smudge_filter_program(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof
    from test_format_only_ui import format_only_branch

    root, calls = format_only_branch(tmp_path, monkeypatch)
    marker = tmp_path / "smudged"
    (root / ".git/info/attributes").write_text("*.tsx filter=spy\n")
    git(root, "config", "filter.spy.smudge", f"touch {marker}; cat")

    assert guarded_retry_check(root, calls) == []
    assert not marker.exists()
    local_ui_proof.FORMATTED.clear()
    assert local_body_problems(root, _VALID, "origin/main", None) == []
    assert marker.exists(), "the filter must be able to run when nothing guards it"


def test_a_guarded_retry_starts_no_fsmonitor_program(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof
    from test_format_only_ui import format_only_branch

    root, calls = format_only_branch(tmp_path, monkeypatch)
    marker = tmp_path / "monitored"
    program = tmp_path / "monitor.sh"
    program.write_text(f"#!/bin/sh\ntouch {marker}\n")
    program.chmod(0o755)
    git(root, "config", "core.fsmonitor", str(program))

    assert guarded_retry_check(root, calls) == []
    assert not marker.exists()
    local_ui_proof.FORMATTED.clear()
    assert local_body_problems(root, _VALID, "origin/main", None) == []
    assert marker.exists(), "the program must be able to run when nothing guards it"


def repository_state(root: Path) -> tuple[str, ...]:
    from hashlib import sha256

    folder = root / ".git"
    return (
        git(root, "worktree", "list", "--porcelain"),
        git(root, "for-each-ref"),
        git(root, "config", "--local", "--list"),
        " ".join(sorted(path.name for path in (folder / "worktrees").glob("*"))),
        sha256((folder / "index").read_bytes()).hexdigest(),
    )


def test_a_guarded_retry_leaves_the_repository_as_it_found_it_after_a_pass_and_a_fault(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import local_ui_proof
    import update_gates
    from test_format_only_ui import format_only_branch

    root, calls = format_only_branch(tmp_path, monkeypatch)
    before = repository_state(root)

    assert guarded_retry_check(root, calls) == []
    assert repository_state(root) == before

    attempts = []

    def failing(*_args: object, **_kwargs: object) -> None:
        attempts.append(True)
        raise ValueError("the formatter failed")

    monkeypatch.setattr(update_gates, "run_formatter", failing)
    local_ui_proof.FORMATTED.clear()
    assert local_body_problems(root, _VALID, "origin/main", None, guarded=True)
    assert attempts
    assert repository_state(root) == before


def test_a_guarded_retry_never_starts_the_formatter_of_the_project(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from test_format_only_ui import format_only_branch

    root, calls = format_only_branch(tmp_path, monkeypatch)
    marker = tmp_path / "project-biome-ran"
    biome = root / "node_modules/.bin/biome"
    biome.parent.mkdir(parents=True)
    biome.write_text(f"#!/bin/sh\ntouch {marker}\n")
    biome.chmod(0o755)

    assert guarded_retry_check(root, calls) == []
    assert not marker.exists()
