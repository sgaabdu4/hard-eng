"""`browser_engine.py`: the pinned headless shell installs once from a checked archive, and old browser copies go unless a process runs them."""

import hashlib
import stat
import subprocess
import zipfile
from collections.abc import Callable
from pathlib import Path

import browser_engine
import pytest
from tool_setup import SHELL_VERSION, TOOL_VERSIONS


def shell_release(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> list[str]:
    """A home folder in tmp_path and a local release of the shell for this platform; returns each URL that was fetched."""
    monkeypatch.setenv("HOME", str(tmp_path / "home"))
    name = browser_engine.shell_platform()
    archive = tmp_path / "release" / f"{name}.zip"
    archive.parent.mkdir()
    with zipfile.ZipFile(archive, "w") as bundle:
        item = zipfile.ZipInfo(f"{browser_engine.SHELL}-{name}/{browser_engine.SHELL}")
        item.external_attr = (stat.S_IFREG | 0o755) << 16
        bundle.writestr(item, "#!/bin/sh\necho shell\n")
    monkeypatch.setattr(browser_engine, "SHELL_URL", archive.as_uri())
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    monkeypatch.setitem(browser_engine.SHELL_SHA256, name, digest)
    fetched: list[str] = []
    real: Callable[..., subprocess.CompletedProcess[str]] = subprocess.run

    def run(command: list[str], **options: object) -> subprocess.CompletedProcess[str]:
        if browser_engine.FETCH in command:
            fetched.append(command[command.index(browser_engine.FETCH) + 1])
        return real(command, **options)

    monkeypatch.setattr(subprocess, "run", run)
    return fetched


def test_the_shell_installs_once_from_an_archive_with_the_pinned_checksum(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fetched = shell_release(tmp_path, monkeypatch)
    assert browser_engine.install_shell(60) is True
    assert browser_engine.install_shell(60) is False
    path = browser_engine.shell_path()
    assert path.parent.parent.name == f"chrome-headless-shell-{SHELL_VERSION}"
    assert (
        subprocess.run([path], capture_output=True, text=True, check=True).stdout
        == "shell\n"
    )
    assert len(fetched) == 1
    assert sorted(p.name for p in path.parent.parent.parent.iterdir()) == [
        path.parent.parent.name
    ]


def test_an_archive_with_another_checksum_is_refused_and_leaves_nothing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    shell_release(tmp_path, monkeypatch)
    monkeypatch.setitem(
        browser_engine.SHELL_SHA256, browser_engine.shell_platform(), "0" * 64
    )
    with pytest.raises(ValueError, match="not the pinned"):
        browser_engine.install_shell(60)
    assert list(browser_engine.browsers_folder().iterdir()) == []


def test_a_failed_download_is_refused_with_its_reason_and_leaves_nothing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fetched = shell_release(tmp_path, monkeypatch)
    monkeypatch.setattr(
        browser_engine, "SHELL_URL", (tmp_path / "release/missing.zip").as_uri()
    )
    with pytest.raises(ValueError, match="did not download: .*No such file"):
        browser_engine.install_shell(60)
    assert len(fetched) == 1
    assert list(browser_engine.browsers_folder().iterdir()) == []


def test_old_browser_copies_go_unless_pinned_or_in_use(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path / "home"))
    browsers = browser_engine.browsers_folder()
    pinned = browsers / f"chrome-headless-shell-{SHELL_VERSION}"
    old = [
        browsers / "chrome-158.0.8127.91",
        browsers / "chrome-157.0.8000.1",
        browsers / "chrome-headless-shell-157.0.8000.1",
        browsers / "chrome-headless-shell-158.0.8127.91",
    ]
    used = browsers / "chrome-158.0.8127.107"
    versions = tmp_path / "mise/installs/npm-agent-browser"
    kept_tool = versions / TOOL_VERSIONS["agent-browser"] / "bin/agent-browser"
    old_tool, used_tool = versions / "0.44.0", versions / "0.43.0"
    for folder in [pinned, *old, used, kept_tool.parent, old_tool, used_tool]:
        folder.mkdir(parents=True)
    (versions / "latest").symlink_to(versions / TOOL_VERSIONS["agent-browser"])
    (versions / "0.44").symlink_to(old_tool)
    markers = tmp_path / "shared"
    markers.mkdir()
    (markers / "browser-chrome-0123456789ab").touch()
    (markers / "browser-refreshed").touch()
    commands = [
        f"{used}/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing --headless=new",
        f"node {used_tool}/node_modules/agent-browser/bin/daemon.js",
        f"{browsers}/chrome-158.0.8127.910/chrome --headless=new",
    ]

    gone = browser_engine.remove_old_browsers(str(kept_tool), markers, commands)

    assert sorted(gone) == sorted([*old, old_tool])
    assert sorted(p.name for p in browsers.iterdir()) == sorted(
        [pinned.name, used.name]
    )
    assert sorted(p.name for p in versions.iterdir()) == sorted(
        [TOOL_VERSIONS["agent-browser"], "0.43.0", "latest"]
    )
    assert [p.name for p in markers.iterdir()] == ["browser-refreshed"]


@pytest.mark.parametrize(
    ("listing", "removed"),
    [
        (subprocess.CompletedProcess([], 1, "", "ps: not permitted"), False),
        (FileNotFoundError("ps"), False),
        (subprocess.CompletedProcess([], 0, "", ""), True),
    ],
    ids=["ps-fails", "no-ps", "nothing-running"],
)
def test_nothing_goes_when_the_running_processes_cannot_be_listed(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    listing: subprocess.CompletedProcess[str] | OSError,
    removed: bool,
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path / "home"))
    old = browser_engine.browsers_folder() / "chrome-157.0.8000.1"
    old.mkdir(parents=True)

    def ps(*_: object, **__: object) -> subprocess.CompletedProcess[str]:
        if isinstance(listing, OSError):
            raise listing
        return listing

    monkeypatch.setattr(browser_engine.subprocess, "run", ps)
    gone = browser_engine.remove_old_browsers("agent-browser", tmp_path)
    assert (gone == [old], old.is_dir()) == (removed, not removed)


def test_a_copy_in_use_under_its_resolved_path_stays(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path / "home"))
    real = tmp_path / "real-home"
    (real / ".agent-browser/browsers/chrome-1.0.0.0").mkdir(parents=True)
    (tmp_path / "home").symlink_to(real)
    used = browser_engine.browsers_folder() / "chrome-1.0.0.0"
    command = f"{real}/.agent-browser/browsers/chrome-1.0.0.0/chrome --headless"
    assert (
        browser_engine.remove_old_browsers("agent-browser", tmp_path, [command]) == []
    )
    assert used.is_dir()
