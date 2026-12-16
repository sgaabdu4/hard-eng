import threading
from pathlib import Path
from typing import override
from unittest.mock import Mock

import change_size
import gate_times
import gitleaks_scan
import project_files
import push_text
import pytest
from conftest import git


def note(root: Path) -> str:
    return change_size.count_note(change_size.branch_commits(root))


def add_commits(root: Path, count: int) -> None:
    branch = git(root, "branch", "--show-current")
    for number in range(count):
        git(root, "commit", "--allow-empty", "-qm", f"{branch} step {number}")


def test_a_full_check_warns_from_80_commits_and_never_refuses(repository: Path) -> None:
    """HE-PR-COMMITS: 79 commits are silent; 80 and 101 warn; the base and no base stay silent."""
    git(repository, "branch", "-M", "main")
    git(repository, "switch", "-qc", "work")
    add_commits(repository, 79)
    assert note(repository) == ""
    add_commits(repository, 1)
    assert note(repository) == (
        "Hard Eng warning: this branch has 80 commits; ship refuses a PR with more "
        "than 100 (HE-PR-COMMITS). Ship this work soon, or run "
        "`python3 .hooks/hard-eng.py fold`, then continue on a new branch."
    )
    add_commits(repository, 21)
    assert note(repository) == (
        "Hard Eng warning: this branch has 101 commits; ship refuses a PR with more "
        "than 100 (HE-PR-COMMITS). Move the oldest finished commits to a PR of their own "
        "and merge it first. Or run `python3 .hooks/hard-eng.py fold`, which joins "
        "commits and keeps the tree; push with `--force-with-lease` and never pull "
        "the old commits back in."
    )
    git(repository, "switch", "-q", "main")
    git(repository, "merge", "-q", "--ff-only", "work")
    assert note(repository) == ""
    git(repository, "branch", "-M", "odd-name")
    assert note(repository) == ""


def test_pre_push_refuses_a_branch_over_the_commit_cap(
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """HE-PR-COMMITS at pre-push: 79 commits are silent, 80 warn, 101 are refused with ship's split steps, also on a follow-up push whose diff base is the earlier tip."""
    monkeypatch.setattr(push_text, "push_text_checks", Mock(return_value=0))
    monkeypatch.setattr(gitleaks_scan, "commit_secret_scan", Mock(return_value=0))
    monkeypatch.setattr(gate_times, "gate_budget", Mock(return_value=60.0))
    monkeypatch.delenv(push_text.PUSH_TARGET, raising=False)
    git(repository, "branch", "-M", "main")
    git(repository, "switch", "-qc", "work")
    add_commits(repository, 79)
    assert push_text.commit_secrets_check(repository, None) == 0
    assert capsys.readouterr().out == ""
    add_commits(repository, 1)
    assert push_text.commit_secrets_check(repository, None) == 0
    assert "this branch has 80 commits" in capsys.readouterr().out
    earlier = git(repository, "rev-parse", "HEAD").strip()
    add_commits(repository, 21)
    assert push_text.commit_secrets_check(repository, None) == 1
    refused = capsys.readouterr().out
    assert f"Hard Eng: {change_size.commits_problem(101)}" in refused
    assert f"allows at most {change_size.MAX_PR_COMMITS}" in refused
    monkeypatch.setenv(push_text.PUSH_TARGET, "main")
    assert push_text.commit_secrets_check(repository, earlier) == 1
    assert f"Hard Eng: {change_size.commits_problem(101)}" in capsys.readouterr().out


def test_pre_push_worker_shares_cached_records_until_join(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    files = [tmp_path / name for name in ("hard-eng.gates.json", "ship.json")]
    for file in files:
        file.write_text(file.name)
    scopes = {"references", "listings", "records"}
    seen: list[set[str]] = []
    reads: list[Path] = []
    worker_can_read = threading.Event()
    read_text = Path.read_text

    class Worker(threading.Thread):
        @override
        def start(self) -> None:
            seen.append(scopes & project_files.KEPT.keys())
            super().start()

        @override
        def join(self, timeout: float | None = None) -> None:
            seen.append(scopes & project_files.KEPT.keys())
            worker_can_read.set()
            super().join(timeout)

    def read(file: Path) -> str:
        reads.append(file)
        return read_text(file)

    def read_records() -> None:
        assert [project_files.kept_text(file) for file in files] == [
            file.name for file in files
        ]

    def count(_root: Path, _base: str | None) -> int:
        assert worker_can_read.wait(timeout=5)
        read_records()
        return 2

    def budget(_root: Path) -> float:
        read_records()
        return 15.0

    monkeypatch.setattr(threading, "Thread", Worker)
    monkeypatch.setattr(Path, "read_text", read)
    monkeypatch.setattr(change_size, "branch_commits", count)
    monkeypatch.setattr(gate_times, "gate_budget", budget)
    monkeypatch.setattr(push_text, "push_text_checks", Mock(return_value=0))
    monkeypatch.setattr(gitleaks_scan, "commit_secret_scan", Mock(return_value=0))

    assert push_text.commit_secrets_check(tmp_path, None) == 0
    assert seen == [scopes, scopes]
    assert reads == files


def test_released_commits_on_the_default_branch_never_count(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-PR-COMMITS counts what the default branch does not hold, as ship counts a PR's own commits: a hotfix or a join counts its own; 101 commits of a branch's own still count 101, also when every commit has the same date."""
    monkeypatch.setattr(change_size, "default_branch_point", Mock(return_value=None))
    monkeypatch.setenv("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
    monkeypatch.setenv("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
    git(repository, "branch", "-M", "main")
    git(repository, "branch", "develop")
    add_commits(repository, 102)
    remote = tmp_path / "remote.git"
    git(tmp_path, "init", "-q", "--bare", str(remote))
    git(repository, "remote", "add", "origin", str(remote))
    git(repository, "push", "-q", "origin", "main", "develop")
    git(repository, "remote", "set-head", "origin", "main")
    git(repository, "switch", "-qc", "hotfix/one", "origin/main")
    add_commits(repository, 1)
    assert change_size.branch_commits(repository, "origin/develop") == 1
    git(repository, "switch", "-qc", "join/main", "origin/develop")
    git(repository, "merge", "-q", "--no-ff", "-m", "Join main", "origin/main")
    assert change_size.branch_commits(repository, "origin/develop") == 1
    git(repository, "switch", "-qc", "task", "origin/develop")
    add_commits(repository, 101)
    assert change_size.branch_commits(repository, "origin/develop") == 101
    assert change_size.branch_commits(repository, "origin/missing") is None


def test_the_commit_warning_counts_a_merge_commit_as_github_does(
    repository: Path,
) -> None:
    git(repository, "branch", "-M", "main")
    git(repository, "switch", "-qc", "work")
    add_commits(repository, 78)
    git(repository, "switch", "-qc", "side", "HEAD~1")
    add_commits(repository, 1)
    git(repository, "switch", "-q", "work")
    git(repository, "merge", "-q", "--no-ff", "-m", "Merge the side branch", "side")
    assert "this branch has 80 commits" in note(repository)
