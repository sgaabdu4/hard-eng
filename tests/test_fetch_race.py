"""#1658: a fetch that loses the race for the shared remote ref, with the real git and a second real fetch that always starts in the middle of the first."""

import shlex
import subprocess
from pathlib import Path

import pytest
import shipping
from conftest import commit, git, init

MAIN = "refs/remotes/origin/main"


@pytest.fixture
def linked(tmp_path: Path) -> tuple[Path, Path]:
    """A checkout one commit behind its remote, and a linked worktree that shares its refs."""
    remote, root, other = (tmp_path / name for name in ("remote", "root", "other"))
    init(remote)
    git(remote, "checkout", "-q", "-B", "main")
    for text in ("one", "two", "three"):
        (remote / "file").write_text(text)
        commit(remote, text)
    git(tmp_path, "clone", "-q", str(remote), str(root))
    git(root, "worktree", "add", "-q", "--detach", str(other))
    (remote / "file").write_text("four")
    commit(remote, "four")
    return remote, root


def between(monkeypatch: pytest.MonkeyPatch, folder: Path, action: str) -> Path:
    """git runs `action` after the fetch read the old ref value and before it writes the new one; the log gets one line for each fetch."""
    hook, log = folder / "between", folder / "fetches"
    hook.write_text(
        "#!/bin/sh\n"
        f"echo fetch >> {shlex.quote(str(log))}\n"
        "(unset $(git rev-parse --local-env-vars); "
        f"export GIT_CONFIG_GLOBAL=/dev/null; {action}) >&2 || exit 1\n"
        'exec "$@"\n'
    )
    hook.chmod(0o755)
    settings = folder / "gitconfig"
    settings.write_text(f'[uploadpack]\n\tpackObjectsHook = "{hook}"\n')
    monkeypatch.setenv("GIT_CONFIG_GLOBAL", str(settings))
    return log


def test_a_fetch_that_loses_the_ref_race_is_started_again(
    tmp_path: Path, linked: tuple[Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    remote, root = linked
    other = shlex.quote(str(tmp_path / "other"))
    log = between(monkeypatch, tmp_path, f"git -C {other} fetch -q origin")
    assert shipping._remote_base(root, "main", str(remote)) == git(
        remote, "rev-parse", "main"
    )
    assert git(root, "rev-parse", MAIN) == git(remote, "rev-parse", "main")
    assert log.read_text() == "fetch\n"


def test_a_race_lost_two_times_is_refused(
    tmp_path: Path, linked: tuple[Path, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    remote, root = linked
    here, there = (f"git -C {shlex.quote(str(path))}" for path in (root, remote))
    action = (
        f"{here} update-ref {MAIN} {MAIN}~1 && {there} update-ref refs/heads/main "
        f"$({there} commit-tree -p main -m next main^{{tree}})"
    )
    log = between(monkeypatch, tmp_path, action)
    with pytest.raises(
        shipping.ShippingError,
        match="^git query failed: .*(update local ref|incorrect old value)",
    ):
        shipping._remote_base(root, "main", str(remote))
    assert log.read_text() == "fetch\nfetch\n"


@pytest.mark.parametrize("fault", ["no such ref", "no remote"])
def test_another_fetch_failure_keeps_its_words(
    tmp_path: Path, linked: tuple[Path, Path], fault: str
) -> None:
    remote, root = linked
    branch = "gone" if fault == "no such ref" else "main"
    url = str(remote if fault == "no such ref" else tmp_path / "nowhere")
    spec = f"refs/heads/{branch}:refs/remotes/origin/{branch}"
    said = subprocess.run(
        ["git", "fetch", "--no-tags", url, spec],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    ).stderr.strip()
    with pytest.raises(shipping.ShippingError) as refused:
        shipping._fetch_remote_base(root, branch, url)
    assert str(refused.value) == f"git query failed: {said.splitlines()[-1]}"


@pytest.mark.parametrize(
    ("fault", "words"),
    [
        (subprocess.TimeoutExpired(["git"], 120.0), "git timed out after 120 seconds"),
        (FileNotFoundError("git"), "git query unavailable"),
    ],
)
def test_a_fetch_with_no_answer_is_started_one_time(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, fault: Exception, words: str
) -> None:
    starts: list[list[str]] = []

    def no_answer(command: list[str], **_: object) -> subprocess.CompletedProcess[str]:
        starts.append(command)
        raise fault

    monkeypatch.setattr(subprocess, "run", no_answer)
    with pytest.raises(shipping.ShippingError) as refused:
        shipping._fetch_remote_base(tmp_path, "main", "https://example.invalid/r.git")
    assert (str(refused.value), len(starts)) == (words, 1)
