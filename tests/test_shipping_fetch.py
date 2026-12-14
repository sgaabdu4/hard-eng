"""`shipping._fetch_remote_base` when another worktree fetches the same branch at the same moment."""

import os
import shutil
from collections.abc import Callable
from pathlib import Path

import pytest
import shipping
import update_runner
from conftest import commit, git, init

RACE = " ! 75f8c3b..a0e6c43  main -> origin/main  (unable to update local ref)\n"


def remote_and_clone(tmp_path: Path) -> tuple[Path, Path, str, str]:
    remote = tmp_path / "remote"
    init(remote)
    (remote / "one.txt").write_text("one\n")
    older = commit(remote, "one")
    git(remote, "branch", "-M", "main")
    clone = tmp_path / "clone"
    git(tmp_path, "clone", "-q", str(remote), str(clone))
    git(clone, "fetch", "-q", "origin")
    (remote / "two.txt").write_text("two\n")
    return remote, clone, older, commit(remote, "two")


def losing_the_race(root: Path, *, ref_updated: bool) -> Callable[..., str]:
    real = shipping.git

    def git_after_a_lost_race(
        directory: Path, *arguments: str, timeout: float = 30.0
    ) -> str:
        if arguments[0] != "fetch":
            return real(directory, *arguments, timeout=timeout)
        if ref_updated:
            real(root, *arguments, timeout=timeout)
        raise shipping.ShippingError(f"git query failed: {RACE.strip()}")

    return git_after_a_lost_race


def test_a_fetch_that_loses_the_ref_lock_race_passes_when_the_ref_holds_the_advertised_commit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    remote, clone, _older, newest = remote_and_clone(tmp_path)
    monkeypatch.setattr(shipping, "git", losing_the_race(clone, ref_updated=True))
    ref = shipping._fetch_remote_base(clone, "main", str(remote))
    assert ref == "refs/remotes/origin/main"
    assert git(clone, "rev-parse", ref) == newest


def test_a_fetch_that_fails_with_the_ref_at_an_older_commit_still_raises(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    remote, clone, older, _newest = remote_and_clone(tmp_path)
    monkeypatch.setattr(shipping, "git", losing_the_race(clone, ref_updated=False))
    with pytest.raises(shipping.ShippingError, match="unable to update local ref"):
        shipping._fetch_remote_base(clone, "main", str(remote))
    assert git(clone, "rev-parse", "refs/remotes/origin/main") == older


def test_a_stale_ref_below_the_wanted_name_does_not_stand_in_for_it(
    tmp_path: Path,
) -> None:
    remote, clone, _older, newest = remote_and_clone(tmp_path)
    git(remote, "branch", "rel")
    git(clone, "fetch", "-q", str(remote), "main")
    git(clone, "update-ref", "refs/remotes/origin/rel/v1", newest)
    with pytest.raises(shipping.ShippingError):
        shipping._fetch_remote_base(clone, "rel", str(remote))


def test_a_fetch_of_a_missing_remote_branch_keeps_its_own_error(
    tmp_path: Path,
) -> None:
    remote, clone, _older, _newest = remote_and_clone(tmp_path)
    with pytest.raises(shipping.ShippingError, match="couldn't find remote ref"):
        shipping._fetch_remote_base(clone, "nope", str(remote))


def test_a_ref_that_ends_in_the_wanted_name_does_not_stand_in_for_it(
    tmp_path: Path,
) -> None:
    remote, clone, _older, newest = remote_and_clone(tmp_path)
    git(remote, "branch", "archive/refs/heads/rel")
    git(clone, "fetch", "-q", str(remote), "main")
    git(clone, "update-ref", "refs/remotes/origin/rel", newest)
    with pytest.raises(shipping.ShippingError, match="couldn't find remote ref"):
        shipping._fetch_remote_base(clone, "rel", str(remote))


def lose_every_fetch_after_it_updates_the_ref(
    directory: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A git on the path whose fetch updates the ref and then fails, as when another worktree wins the lock."""
    real = shutil.which("git")
    shim = directory / "git"
    shim.write_text(
        f'#!/bin/sh\nif [ "$1" = fetch ]; then {real} "$@" >/dev/null 2>&1\n'
        f'echo "{RACE.strip()}" >&2; exit 1; fi\nexec {real} "$@"\n'
    )
    shim.chmod(0o755)
    monkeypatch.setenv("PATH", f"{directory}{os.pathsep}{os.environ['PATH']}")


def test_the_update_base_fetch_accepts_a_lost_ref_lock_race_the_same_way(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _remote, clone, _older, newest = remote_and_clone(tmp_path)
    shims = tmp_path / "shims"
    shims.mkdir()
    lose_every_fetch_after_it_updates_the_ref(shims, monkeypatch)
    assert update_runner.fetch_base(clone, "main") == newest
