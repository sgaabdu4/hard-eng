"""`browser_engine.remove_old_browsers`: old browser copies and older agent-browser versions go unless pinned, newer or in use."""

import subprocess
from pathlib import Path

import browser_engine
import pytest
from tool_setup import SHELL_VERSION, TOOL_VERSIONS


def test_old_browser_copies_go_unless_pinned_or_in_use(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for key in ("HARD_ENG_NATIVE_DATA_DIR", "MISE_DATA_DIR", "RUNNER_TEMP"):
        monkeypatch.delenv(key, raising=False)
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
    markers = tmp_path / "shared"
    markers.mkdir()
    versions = markers / "shared/mise/data/installs/npm-agent-browser"
    kept_tool = versions / TOOL_VERSIONS["agent-browser"] / "bin/agent-browser"
    old_tool, used_tool = versions / "0.44.0", versions / "0.43.0"
    for folder in [pinned, *old, used, kept_tool.parent, old_tool, used_tool]:
        folder.mkdir(parents=True)
    (versions / "latest").symlink_to(versions / TOOL_VERSIONS["agent-browser"])
    (versions / "0.44").symlink_to(old_tool)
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
    assert (markers / "browser-refreshed").is_file()
    assert not list(markers.glob("browser-chrome-*"))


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


def test_cleanup_keeps_the_pinned_and_newer_shells(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("HOME", str(tmp_path / "home"))
    major, _, rest = SHELL_VERSION.partition(".")
    head, _, last = SHELL_VERSION.rpartition(".")
    # Text order puts this newer version before the pinned one.
    newer = f"{head}.1{'0' * len(last)}"
    browsers = browser_engine.browsers_folder()
    older, pinned, newest, other, unnumbered = names = [
        f"chrome-headless-shell-{int(major) - 1}.{rest}",
        f"chrome-headless-shell-{SHELL_VERSION}",
        f"chrome-headless-shell-{newer}",
        f"chrome-{newer}",
        f"chrome-headless-shell-{newer}-partial",
    ]
    for name in names:
        (browsers / name).mkdir(parents=True)

    gone = browser_engine.remove_old_browsers("agent-browser", tmp_path, [])

    assert sorted(path.name for path in gone) == sorted([older, other, unnumbered])
    assert sorted(path.name for path in browsers.iterdir()) == sorted([pinned, newest])
