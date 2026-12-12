"""What a `hook-work` run sets up: its clones and remotes, shared where entries install the same tree, and a folder that the next run removes when its owner ended."""

import os
import subprocess
import sys
from pathlib import Path
from unittest import mock

import pytest
from conftest import git
from test_hook_work import (
    case_repository,
    hooks_repository,
    own_temp,
    run_command,
    temp_folders,
)

import hook_work


def test_a_folder_of_an_ended_run_is_removed_when_the_next_run_starts(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    temp = own_temp(tmp_path, monkeypatch)
    ended = subprocess.Popen([sys.executable, "-c", "pass"])
    ended.wait()
    removed = temp / f"hook-work-{ended.pid}-abcd1234"
    kept = [temp / f"hook-work-{os.getpid()}-abcd1234", temp / "hook-work-abcd1234"]
    for folder in (removed, *kept):
        folder.mkdir()
    source, base, head = hooks_repository(tmp_path)
    run_command(
        capsys, source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    assert temp_folders(temp) == sorted(kept)


def test_a_clone_remote_borrows_the_clone_objects_and_holds_no_pack(
    tmp_path: Path,
) -> None:
    source, base, _ = hooks_repository(tmp_path)
    case = case_repository(tmp_path)
    tree, clone = tmp_path / "tree", tmp_path / "clone"
    hook_work.extract_tree(source, base, tree)
    hook_work.build_clone(
        case,
        tree,
        clone,
        "develop",
        git(case, "rev-parse", "develop"),
        git(case, "rev-parse", "work"),
        None,
    )
    remote = tmp_path / "clone-remote.git"
    own = dict(
        line.split(": ") for line in git(remote, "count-objects", "-v").splitlines()
    )
    assert (own["count"], own["in-pack"]) == ("0", "0"), own
    assert git(remote, "rev-parse", "develop") == git(clone, "rev-parse", "develop")


def test_entries_with_the_same_install_share_their_clones(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    built = mock.Mock(wraps=hook_work.build_clone)
    monkeypatch.setattr(hook_work, "build_clone", built)
    source, base, head = hooks_repository(tmp_path)
    lines = run_command(
        capsys,
        source,
        case_repository(tmp_path),
        base,
        head,
        "--entry",
        "pre-push",
        "--entry",
        "guard",
    )
    assert built.call_count == len(hook_work.SIDES)
    assert "guard: exit codes base 0 head 0 control 0" in lines, lines
