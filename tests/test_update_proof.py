"""The update proof: what it costs before any fetch, and what an error in it means."""

import subprocess
from collections.abc import Callable
from pathlib import Path
from unittest.mock import Mock

import pytest
import update
import update_pr
from conftest import commit, git
from test_updates import select_release


def test_an_update_beside_a_project_file_fetches_nothing_and_plans_no_tree(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    import change_size
    import ci_setup

    source, target, _ = release
    base = git(target, "rev-parse", "HEAD")
    select_release(source, monkeypatch)
    update.update(target)
    (target / "src").mkdir()
    (target / "src/app.py").write_text("print('app')\n")
    commit(target, "a project file beside the update")
    names = set(git(target, "diff", "--name-only", base).splitlines())
    work = Mock(side_effect=AssertionError("fetched or planned"))
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    monkeypatch.setattr(update, "fetch_sources", work)
    monkeypatch.setattr(ci_setup, "base_plan", work)
    monkeypatch.setattr(update, "update_plan", work)
    scans: list[tuple[str, ...]] = []
    lines = update_pr.git_lines

    def counted(root: Path, *args: str) -> list[str] | None:
        if "--name-only" in args:
            scans.append(args)
        return lines(root, *args)

    monkeypatch.setattr(update_pr, "git_lines", counted)
    assert update.check_scaffold_update(target, base) is False
    assert not scans
    assert not change_size.update_only(target, base, names)
    assert work.call_count == 0


@pytest.mark.parametrize(
    "error", [subprocess.TimeoutExpired("git", 120), OSError("git is gone")]
)
def test_an_environment_error_in_the_update_proof_runs_every_gate(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    error: Exception,
) -> None:
    source, target, _ = release
    base = git(target, "rev-parse", "HEAD")
    select_release(source, monkeypatch)
    update.update(target)
    fetch = Mock(side_effect=error)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    monkeypatch.setattr(update, "fetch_sources", fetch)
    assert update.check_scaffold_update(target, base) is False
    assert fetch.call_count == 1


def test_an_unverified_revision_refuses_before_any_upstream_setup_plan(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    import ci_setup
    from test_scaffold_replay import start_script_update

    target, base, _ = start_script_update(release, monkeypatch)
    upstream = Mock(side_effect=AssertionError("ran an unverified setup plan"))
    monkeypatch.setattr(update, "fetch_sources", upstream)
    monkeypatch.setattr(ci_setup, "base_plan", upstream)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=False))
    with pytest.raises(ValueError, match="successful upstream"):
        update.check_scaffold_update(target, base)
    assert upstream.call_count == 0


WRITE_SITES = [
    "scripts/local-stack.sh",
    "hard-eng.gates.json",
    ".gitignore",
    ".gitattributes",
    ".mcp.json",
    ".codex/config.toml",
    ".claude/settings.json",
    ".agents/hooks.json",
    ".agents/mcp_config.json",
    ".agents/plugins/app/mcp_config.json",
    ".github/workflows/deploy.yml",
    ".github/workflows/pr-text.yml",
    ".gitlab-ci.yml",
    "AGENTS.md",
    ".hooks/update.py",
    ".claude/skills/he/SKILL.md",
    "web/package.json",
    "web/tsconfig.json",
    "web/tsconfig.app.json",
    "web/biome.jsonc",
    "web/.fallowrc.json",
    "web/.semgrepignore",
    "deno.json",
    "api/pyproject.toml",
    "app/analysis_options.yaml",
    "app/test/support/shared_test_options.yaml",
    "app/.dart-decimaterc.json",
    ".githooks/pre-push",
    ".githooks/post-checkout",
    ".githooks/post-checkout.project",
    ".githooks/post-merge",
    ".githooks/post-rewrite.project",
    ".hard-eng/bootstrap.sh",
    ".hard-eng/hook.sh",
    ".github/instructions/hard-eng.instructions.md",
    ".github/hooks/hard-eng.json",
    ".claude/CLAUDE.md",
    "CLAUDE.local.md",
    "app/CLAUDE.md",
]


@pytest.mark.parametrize("name", WRITE_SITES)
def test_every_name_setup_can_write_passes_the_cheap_exit(name: str) -> None:
    from local_edits import setup_may_write

    assert setup_may_write(name)


@pytest.mark.parametrize(
    "name",
    [
        "src/app.py",
        "project.txt",
        "README.md",
        ".hard-eng/notes.txt",
        ".github/instructions/project.instructions.md",
        ".github/hooks/notes.md",
        "api/pyrefly.toml",
        ".githooks/pre-push.project",
        ".githooks/post-commit",
        ".githooks/post-commit.project",
    ],
)
def test_a_project_file_fails_the_cheap_exit(name: str) -> None:
    from local_edits import setup_may_write

    assert not setup_may_write(name)


def test_an_update_that_retires_a_claude_wrapper_stays_update_only(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    import change_size

    source, target, _ = release
    (target / ".claude/CLAUDE.md").write_text("@AGENTS.md\n")
    base = commit(target, "a Claude wrapper that imports AGENTS.md")
    select_release(source, monkeypatch)
    update.update(target)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    names = set(git(target, "diff", "--name-only", base).splitlines())
    assert ".claude/CLAUDE.md" in names
    assert change_size.update_only(target, base, names)
    assert update.check_scaffold_update(target, base)


def test_a_setup_refusal_on_the_base_runs_every_gate(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    import change_size
    import ci_setup
    from test_scaffold_replay import start_script_update

    target, base, changed = start_script_update(release, monkeypatch)
    refused = Mock(side_effect=ValueError("setup refused the update: hooks = false"))
    monkeypatch.setattr(ci_setup, "base_plan", refused)
    assert update.check_scaffold_update(target, base) is False
    assert not change_size.update_only(target, base, changed)
    assert refused.called


def test_a_plan_step_past_its_time_limit_refuses_the_update_and_commits_nothing(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = release
    head = git(target, "rev-parse", "HEAD")
    select_release(source, monkeypatch)
    monkeypatch.setattr("os.getloadavg", lambda: (0.0, 0.0, 0.0))
    run: Callable[..., subprocess.CompletedProcess[str]] = subprocess.run

    def slow(command: list[str], **options: object) -> subprocess.CompletedProcess[str]:
        if "--plan" in command:
            raise subprocess.TimeoutExpired(command, 60)
        return run(command, **options)

    monkeypatch.setattr(update.subprocess, "run", slow)
    with pytest.raises(
        ValueError, match="setup refused the update: its plan step ran past 60 seconds"
    ):
        update.update(target)
    assert git(target, "rev-parse", "HEAD") == head
    assert not git(target, "status", "--porcelain")


@pytest.mark.parametrize("project_file", ["package.json", "hard-eng.gates.json"])
def test_a_mixed_change_asks_for_no_release(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    project_file: str,
) -> None:
    source, target, _ = release
    base = git(target, "rev-parse", "HEAD")
    select_release(source, monkeypatch)
    update.update(target)
    git(target, "reset", "-q", "--soft", base)
    (target / project_file).write_text('{"name": "app"}\n')
    commit(target, "a project change beside the update")
    lookup = Mock(side_effect=AssertionError("asked for the release"))
    monkeypatch.setattr(update, "verified_revision", lookup)
    assert update.check_scaffold_update(target, base) is False
    assert lookup.call_count == 0
