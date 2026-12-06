"""`browser_engine.py`: the pinned headless shell installs once from a checked archive."""

import hashlib
import stat
import subprocess
import zipfile
from collections.abc import Callable
from pathlib import Path

import browser_engine
import pytest
from tool_setup import SHELL_VERSION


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
