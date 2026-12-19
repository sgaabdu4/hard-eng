"""A plain `challenge` after a clean review reviews only the commits since it, as `--base` does; the clean base survives a rebase that leaves the branch change as it was."""

import json
from pathlib import Path

import challenge
import pytest
from conftest import commit, fake_cli, git
from test_challenge import first_review
from test_ship_review_findings import declined_plan

CLEAN = "VERDICT: clean"
FINDING = "src/a.py:3 breaks when the list is empty\nVERDICT: findings"


def head(branch: Path) -> str:
    return git(branch, "rev-parse", "HEAD")


def point(branch: Path) -> str:
    return git(branch, "merge-base", "HEAD", "main")


def run_after(branch: Path, tmp_path: Path, name: str, output: str = CLEAN) -> str:
    """One more commit on the branch, then a plain review of it; the prompt that the reviewer got."""
    (branch / f"{name}.py").write_text(f"{name} = 1\n")
    commit(branch, name)
    return review_now(branch, tmp_path, output)


def review_now(branch: Path, tmp_path: Path, output: str = CLEAN) -> str:
    """Review HEAD with a stand-in reviewer that prints `output`; the prompt it got."""
    log = fake_cli(tmp_path / "bin", "codex", output)
    log.unlink(missing_ok=True)
    assert challenge.challenge(branch, None, None) == 0
    return str(json.loads(log.read_text())["argv"][-1])


def on_main(branch: Path, name: str, text: str) -> None:
    git(branch, "checkout", "-q", "main")
    (branch / name).write_text(text)
    commit(branch, f"main {name}")
    git(branch, "checkout", "-q", "feature")


def diff_line(start: str, end: str) -> str:
    return f"review the change on this branch: `git diff {start} {end}`"


def delta_line(start: str, end: str) -> str:
    return f"review the change since the last review: `git diff --no-ext-diff --no-textconv --no-renames --diff-algorithm=myers --indent-heuristic {start} {end}`"


def test_a_plain_run_after_a_clean_review_reviews_only_the_new_commits(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed = first_review(branch, tmp_path, monkeypatch, CLEAN)
    prompt = run_after(branch, tmp_path, "later")
    assert delta_line(reviewed, head(branch)) in prompt
    assert challenge.shipping_note(branch, head(branch)) == (
        "Independent review by codex: clean, closing round"
    )
    assert json.loads(
        challenge.store(branch, head(branch)).with_suffix(".json").read_text()
    )["covers"] == point(branch)


def test_a_plain_run_after_a_review_with_findings_reviews_the_whole_branch(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed = first_review(branch, tmp_path, monkeypatch, FINDING)
    prompt = run_after(branch, tmp_path, "later")
    assert (
        f"since the last review: `git diff --no-ext-diff --no-textconv --no-renames --diff-algorithm=myers --indent-heuristic {reviewed} {head(branch)}`"
        in prompt
    )


def test_a_plain_run_with_no_review_reviews_the_whole_branch(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("CLAUDECODE", "1")
    prompt = run_after(branch, tmp_path, "first")
    assert diff_line(point(branch), head(branch)) in prompt


def test_the_decisions_recorded_before_the_clean_review_still_reach_the_reviewer(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    declined_plan(branch, "src/a.py:3 empty list :: the caller never passes one")
    first_review(branch, tmp_path, monkeypatch, CLEAN)
    prompt = run_after(branch, tmp_path, "later")
    assert "src/a.py:3 empty list :: the caller never passes one" in prompt


def test_the_clean_base_survives_a_rebase_that_leaves_the_branch_change_as_it_was(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    first_review(branch, tmp_path, monkeypatch, CLEAN)
    on_main(branch, "base.py", "base = 1\n")
    git(branch, "rebase", "-q", "main")
    rebased = head(branch)
    prompt = run_after(branch, tmp_path, "later")
    assert delta_line(rebased, head(branch)) in prompt
    assert challenge.shipping_note(branch, head(branch)) == (
        "Independent review by codex: clean, closing round"
    )


def test_a_rebase_that_changes_a_blob_of_the_branch_change_reviews_the_whole_branch(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (branch / "app.py").write_text("value = 1\nextra = 2\n")
    commit(branch, "app")
    reviewed = first_review(branch, tmp_path, monkeypatch, CLEAN)
    on_main(branch, "app.py", "header = 0\nvalue = 1\n")
    git(branch, "rebase", "-q", "main")
    prompt = run_after(branch, tmp_path, "later")
    assert f"since the last review at {reviewed}" in prompt
    assert "later.py:1: later = 1" in prompt
    assert "header = 0" not in prompt


def test_a_rebase_with_no_new_commit_onto_a_base_with_a_project_file_runs_a_full_review(
    branch: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    reviewed = first_review(branch, tmp_path, monkeypatch, CLEAN)
    on_main(branch, "base.py", "base = 1\n")
    git(branch, "rebase", "-q", "main")
    log = fake_cli(tmp_path / "bin", "codex", CLEAN)
    log.unlink(missing_ok=True)
    assert challenge.challenge(branch, None, None) == 0
    prompt = str(json.loads(log.read_text())["argv"][-1])
    assert f"since the last review at {reviewed}" in prompt
    assert "No branch line is new since the last review" in prompt
    assert "base = 1" not in prompt
