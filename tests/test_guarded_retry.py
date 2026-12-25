"""The format-only retry of a guarded check starts no Git of its own and keeps the findings before it, and a held check refuses in time (#1440)."""

import json
import os
import shutil
import time
from pathlib import Path

import pytest
from conftest import commit
from test_guarded_git import (
    BROKEN,
    BUDGET_SENTENCE,
    EARLY,
    FAILED_SENTENCE,
    drop_references,
    git_starts,
    guard_run,
    hook_setup,
    in_sibling,
    live_data_sibling,
    pr_sibling,
    recording_git,
    sibling_route,
    started_in,
    subcommands,
)
from test_pr_create_check import PASSING
from test_worktree_guards import git as signed_git
from test_worktree_guards import reason, session

__all__ = ["session"]


@pytest.mark.parametrize("marked", [True, False])
def test_a_guarded_retry_reads_the_generated_marks_with_no_git_in_its_folder(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, marked: bool
) -> None:
    """A gate over the whole project (`biome ci .`) asks which files are generated."""
    import local_ui_proof
    from test_format_only_ui import format_only_branch
    from worktree_guard import guarded_git_env

    root, _ = format_only_branch(tmp_path, monkeypatch)
    gates = json.loads((root / "hard-eng.gates.json").read_text())
    gates["packages"][0]["checks"][0]["command"] = ["biome", "ci", "."]
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))
    if marked:
        (root / "src/.gitattributes").write_text("/App.tsx linguist-generated\n")
    commit(root, "Judge the whole project")
    names = ["src/App.tsx"]
    plain = local_ui_proof.format_only(root, "origin/main", names, "HEAD")
    starts = git_starts(monkeypatch)
    guarded = local_ui_proof.format_only(
        root, "origin/main", names, "HEAD", guarded_git_env()
    )

    assert guarded == plain == (set[str]() if marked else set(names))
    assert set(subcommands(starts)) == {"cat-file", "ls-tree"}


def test_a_refusal_in_the_retry_keeps_the_findings_before_it(
    session: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    sibling, command = pr_sibling(session, tmp_path, "kept-findings")
    signed_git(sibling, "update-ref", "refs/remotes/origin/HEAD", "HEAD")
    monkeypatch.setenv("GITHUB_EVENT_PATH", str(tmp_path / "event.json"))
    event = {"repository": {"default_branch": "main"}}
    (tmp_path / "event.json").write_text(json.dumps(event))
    (sibling / "body.md").write_text(f"{PASSING}\nCloses #12\n")
    broken = in_sibling(sibling, BROKEN, "status")
    log = recording_git(tmp_path, monkeypatch, broken)
    try:
        done = guard_run(session, command, sibling, hook_setup(tmp_path))
    finally:
        drop_references(sibling, ["refs/remotes/origin/HEAD"])
    said = reason(done)

    assert "status" in started_in(log, sibling)
    assert FAILED_SENTENCE in said
    assert EARLY in said
    assert "Closes #12" in said
    assert "UI changes require" in said


@pytest.mark.parametrize("name", ["biome.json", ".gitignore", "src/.gitattributes"])
def test_a_linked_config_keeps_the_screen_file_visible(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, name: str
) -> None:
    import local_ui_proof
    from test_format_only_ui import format_only_branch
    from worktree_guard import guarded_git_env

    root, _ = format_only_branch(tmp_path, monkeypatch)
    (root / "conf").mkdir()
    (root / "conf/kept").write_text("{}\n")
    (root / name).unlink(missing_ok=True)
    (root / name).symlink_to(root / "conf/kept")
    commit(root, "Link a config")
    names, env = ["src/App.tsx"], guarded_git_env()

    assert local_ui_proof.format_only(root, "origin/main", names, "HEAD", env) == set()


def test_a_plan_path_that_is_not_utf8_refuses_a_production_run(
    session: Path, tmp_path: Path
) -> None:
    sibling, exclude, kept = live_data_sibling(session, "odd-plan")
    shutil.rmtree(sibling / "features")
    name = os.fsdecode(b"features/\xff/PLAN.md")
    held = signed_git(sibling, "rev-parse", "HEAD:README.md")
    signed_git(sibling, "update-index", "--add", "--cacheinfo", f"100644,{held},{name}")
    signed_git(sibling, "update-index", "--skip-worktree", name)
    try:
        done = guard_run(session, "npm run report", sibling, hook_setup(tmp_path))
    finally:
        exclude.write_text(kept)

    assert "not UTF-8" in reason(done)


@pytest.mark.parametrize(
    ("route", "held", "wait"),
    [
        ("pr-write", "merge-base", "sleep 8"),
        ("pr-write", "diff", "sleep 8"),
        ("production-run", "merge-base", "sleep 8"),
        ("production-run", "merge-base", "setsid sleep 9 & sleep 8"),
    ],
    ids=["pr-first-call", "pr-later-call", "run", "child-keeps-the-output-open"],
)
def test_a_held_check_refuses_in_time_with_the_numbers_as_shipped(
    session: Path,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    route: str,
    held: str,
    wait: str,
) -> None:
    """No budget is set here, so the hook runs with its own limit beside the clock of the whole hook; the host stops a hook after 5 seconds."""
    sibling, command = sibling_route(
        session, tmp_path, route, f"shipped-{tmp_path.name}"
    )
    recording_git(tmp_path, monkeypatch, in_sibling(sibling, wait, held))
    begun = time.monotonic()
    done = guard_run(
        session, command, sibling, hook_setup(tmp_path, clocks=""), limit=8
    )
    took = time.monotonic() - begun

    assert BUDGET_SENTENCE in reason(done)
    assert took < 5
