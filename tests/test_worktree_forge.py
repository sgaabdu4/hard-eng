"""The background tidy removes a worktree when the forge reports a merged pull request whose head equals the worktree's HEAD, into a long-lived branch only."""

from __future__ import annotations

import json
import os
import subprocess
from pathlib import Path

import pytest
from conftest import OLD, age_branch, commit, git, git_path
from test_tidy import age, branches, fake_gh, linked, tidy

LINES = "a\nb\nc\nd\ne\n"


def idle(work: Path) -> None:
    """The worktree's files, HEAD log and branch log are old, and so are the marks that the cleanup reads for a recent session."""
    age(work)
    for mark in ("index", "logs/HEAD"):
        os.utime(git_path(work, mark), (OLD, OLD))


def squash_merged(primary: Path, name: str) -> tuple[Path, str]:
    """A worktree whose branch the base took by squash, then edited, so the patches differ and merging the branch back conflicts."""
    work = linked(primary, name)
    for number in (1, 2):
        (work / f"s{number}.txt").write_text("s\n")
        commit(work, f"step {number}")
    head = git(work, "rev-parse", "HEAD")
    git(primary, "merge", "-q", "--squash", name)
    git(primary, "commit", "-qm", f"squash of {name}")
    (primary / "s1.txt").write_text("later edit on the base\n")
    commit(primary, "later edit")
    git(primary, "push", "-q", "origin", "main")
    idle(work)
    age_branch(primary, name)
    return work, head


def conflict_changed_rebase(primary: Path, name: str) -> tuple[Path, str]:
    """A rebase merge in which a conflict changed the landed patch, so `git cherry` shows a plus line and merging the branch back conflicts."""
    (primary / "f.txt").write_text(LINES)
    commit(primary, "lines")
    git(primary, "push", "-q", "origin", "main")
    work = linked(primary, name)
    (work / "f.txt").write_text(LINES.replace("c", "C"))
    commit(work, "change c")
    head = git(work, "rev-parse", "HEAD")
    (primary / "f.txt").write_text(LINES.replace("b", "B"))
    commit(primary, "change b")
    picked = subprocess.run(
        ["git", "cherry-pick", "-x", head],
        check=False,
        cwd=primary,
        capture_output=True,
    )
    assert picked.returncode != 0
    (primary / "f.txt").write_text(LINES.replace("b", "B").replace("c", "C"))
    git(primary, "add", "f.txt")
    subprocess.run(
        ["git", "-c", "core.editor=true", "cherry-pick", "--continue"],
        cwd=primary,
        check=True,
        capture_output=True,
    )
    git(primary, "push", "-q", "origin", "main")
    assert "+" in git(primary, "cherry", "main", name).split()[0]
    tree = subprocess.run(
        ["git", "merge-tree", "--write-tree", "main", name],
        check=False,
        cwd=primary,
        capture_output=True,
    )
    assert tree.returncode == 1
    idle(work)
    age_branch(primary, name)
    return work, head


def answers(name: str, head: str, base: str = "main") -> dict[str, object]:
    return {"merged": {f"{name}|": [{"headRefOid": head, "baseRefName": base}]}}


def test_a_branch_whose_merged_pull_request_head_equals_head_is_removed(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    work, head = squash_merged(primary, "squashed")
    fake_gh(tmp_path, monkeypatch, answers("squashed", head))
    tidy(linked(primary, "session"))
    assert not work.exists()


def test_a_detached_worktree_whose_head_is_the_head_of_a_merged_pull_request_is_removed(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    work, head = squash_merged(primary, "squashed")
    git(work, "switch", "-q", "--detach", "HEAD")
    idle(work)
    fake_gh(tmp_path, monkeypatch, answers(head, head))
    tidy(linked(primary, "session"))
    assert not work.exists()


def test_a_conflict_changed_rebase_merge_is_removed(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    work, head = conflict_changed_rebase(primary, "task")
    fake_gh(tmp_path, monkeypatch, answers("task", head))
    tidy(linked(primary, "session"))
    assert not work.exists()


def test_with_no_forge_answer_a_conflict_changed_rebase_merge_stays(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    work, _ = conflict_changed_rebase(primary, "task")
    fake_gh(tmp_path, monkeypatch, {})
    tidy(linked(primary, "session"))
    assert work.is_dir()


def test_a_pull_request_merged_into_another_branch_keeps_the_worktree(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    work, head = squash_merged(primary, "squashed")
    fake_gh(tmp_path, monkeypatch, answers("squashed", head, base="release"))
    tidy(linked(primary, "session"))
    assert work.is_dir()


def test_a_pull_request_merged_into_the_update_branch_keeps_the_worktree(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    work, head = squash_merged(primary, "squashed")
    fake_gh(tmp_path, monkeypatch, answers("squashed", head, base="hard-eng/update"))
    tidy(linked(primary, "session"))
    assert work.is_dir()


def test_a_pull_request_merged_into_the_default_branch_alone_keeps_the_branch(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    git(primary, "switch", "-qc", "squashed", "main")
    (primary / "s1.txt").write_text("s\n")
    commit(primary, "s1")
    head = git(primary, "rev-parse", "squashed")
    git(primary, "switch", "-q", "main")
    git(primary, "push", "-q", "origin", "main:develop")
    git(primary, "fetch", "-q", "origin")
    git(
        primary,
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/develop",
    )
    age_branch(primary, "squashed")
    age(primary)
    fake_gh(tmp_path, monkeypatch, answers("squashed", head, base="develop"))
    tidy(linked(primary, "session"))
    assert "squashed" in branches(primary)


def fake_glab(
    folder: Path, monkeypatch: pytest.MonkeyPatch, answers: dict[str, object]
) -> Path:
    """A glab that answers each merged merge request list with the reply stored for its source branch."""
    folder.mkdir()
    (folder / "answers.json").write_text(json.dumps(answers))
    script = folder / "glab"
    script.write_text(
        "#!/usr/bin/env python3\n"
        "import json, sys\n"
        "from urllib.parse import parse_qs, urlsplit\n"
        "here = __file__.rsplit('/', 1)[0]\n"
        "open(here + '/calls', 'a').write(' '.join(sys.argv[1:]) + '\\n')\n"
        "endpoint = next(a for a in sys.argv[1:] if a.startswith('projects/'))\n"
        "query = parse_qs(urlsplit(endpoint).query)\n"
        "config = json.load(open(here + '/answers.json'))\n"
        "state = query['state'][0]\n"
        "print(json.dumps(config.get(state, {}).get(query['source_branch'][0], [])))\n"
    )
    script.chmod(0o755)
    monkeypatch.setenv("PATH", f"{folder}{os.pathsep}{os.environ['PATH']}")
    return folder / "calls"


def on_gitlab(primary: Path) -> None:
    """The origin URL names a GitLab host, and Git reads it from the local bare repository."""
    local = git(primary, "remote", "get-url", "origin")
    url = "https://gitlab.example.com/group/project.git"
    git(primary, "config", f"url.{local}.insteadOf", url)
    git(primary, "remote", "set-url", "origin", url)


def test_a_gitlab_merge_request_whose_head_equals_head_removes_the_worktree(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    work, head = squash_merged(primary, "squashed")
    on_gitlab(primary)
    fake_glab(
        tmp_path / "fake-glab", monkeypatch, {"merged": {"squashed": [{"sha": head}]}}
    )
    tidy(linked(primary, "session"))
    assert not work.exists()


def test_a_gitlab_merge_request_with_another_head_keeps_the_worktree(
    primary: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    work, _ = squash_merged(primary, "squashed")
    on_gitlab(primary)
    fake_glab(
        tmp_path / "fake-glab",
        monkeypatch,
        {"merged": {"squashed": [{"sha": "0" * 40}]}},
    )
    tidy(linked(primary, "session"))
    assert work.is_dir()
