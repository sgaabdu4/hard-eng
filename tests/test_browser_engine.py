"""`browser_engine.py`: the pinned headless shell installs once from a checked archive, and old browser copies go unless a process runs them."""

import hashlib
import json
import os
import stat
import subprocess
import zipfile
from collections.abc import Callable
from pathlib import Path
from types import ModuleType
from unittest.mock import Mock

import browser_engine
import browser_notes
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


def namespace_folder(browser: ModuleType, tool: str, folder: Path) -> Path:
    done = subprocess.run(
        [tool, "session", "info", "--json"],
        env=browser.checkout_space(folder),
        capture_output=True,
        text=True,
        check=True,
    )
    return Path(json.loads(done.stdout)["data"]["socketDir"]).parent


def test_closing_the_last_session_of_a_checkout_removes_its_namespace_and_keeps_another_checkout_working(
    tmp_path: Path, browser: ModuleType
) -> None:
    from test_browser import plain_step, session

    tool = browser.ensure_tool()
    mine, other = (browser.output_folder(tmp_path / name) for name in ("a", "b"))
    opened = [(mine, session()), (mine, session()), (other, session())]
    try:
        for folder, name in opened:
            browser.require(browser.run_tool(tool, folder, name, "open", "about:blank"))
        space = namespace_folder(browser, tool, mine)
        shot = mine / "kept.png"
        plain_step(tmp_path / "a", opened[1][1], "screenshot", str(shot))
        plain_step(tmp_path / "a", opened[1][1], "click", "body")
        browser.run_tool(tool, mine, opened[0][1], "close")
        assert space.is_dir()
        plain_step(tmp_path / "a", opened[1][1], "close")
        assert not space.exists()
        assert shot.is_file()
        assert browser_notes.actions_file(mine, opened[1][1]).is_file()
        answer = browser.run_tool(tool, other, opened[2][1], "eval", "1 + 1")
        assert browser.require(answer).strip() == "2"
    finally:
        for folder, name in opened:
            browser.run_tool(tool, folder, name, "close")
    assert not namespace_folder(browser, tool, other).exists()


def test_a_test_run_keeps_every_browser_namespace_in_its_seal_folder(
    tmp_path: Path, browser: ModuleType
) -> None:
    import conftest

    space = namespace_folder(browser, browser.ensure_tool(), tmp_path / "checkout")
    assert not space.is_relative_to(Path.home() / ".agent-browser")
    assert space.resolve().is_relative_to(conftest.BROWSER_SEAL.resolve())


@pytest.mark.parametrize(
    ("sessions", "socket", "kept"),
    [(["open"], "run", True), ([], "elsewhere", True), ([], "run", False)],
    ids=["open-session", "other-folder", "last-closed"],
)
def test_the_namespace_goes_only_when_no_session_is_open_and_the_tool_names_its_own_folder(
    tmp_path: Path, sessions: list[str], socket: str, kept: bool
) -> None:
    space = tmp_path / "namespaces/he-mine"
    (space / "run").mkdir(parents=True)
    listing = json.dumps({"data": {"sessions": sessions}})
    info = json.dumps({"data": {"socketDir": str(space / socket)}})
    tool = tmp_path / "agent-browser"
    tool.write_text(
        f"#!/bin/sh\ncase $2 in list) echo '{listing}';; info) echo '{info}';; esac\n"
    )
    tool.chmod(0o755)
    env = {**os.environ, "AGENT_BROWSER_NAMESPACE": "he-mine"}
    browser_engine.drop_namespace(str(tool), tmp_path, env)
    assert space.is_dir() is kept


def quiet_tool(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    browser: ModuleType,
    script: str = "exit 0",
) -> Mock:
    tool = tmp_path / "agent-browser"
    tool.write_text(f"#!/bin/sh\n{script}\n")
    tool.chmod(0o755)
    monkeypatch.setattr(browser, "ensure_tool", lambda: str(tool))
    monkeypatch.chdir(tmp_path)
    started = Mock()
    monkeypatch.setattr(os, "execve", started)
    return started


@pytest.mark.parametrize(
    "flags", [["--json"], ["--state", "state.json"], ["--ignore-https-errors"]]
)
def test_a_close_after_a_global_flag_still_removes_the_namespace(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    browser: ModuleType,
    flags: list[str],
) -> None:
    started = quiet_tool(tmp_path, monkeypatch, browser)
    dropped: list[str] = []

    def drop(_tool: str, _folder: Path, env: dict[str, str]) -> list[str]:
        dropped.append(env["AGENT_BROWSER_NAMESPACE"])
        return []

    monkeypatch.setattr(browser_engine, "drop_namespace", drop)
    assert browser.browser_command(tmp_path, ["--session", "s", *flags, "close"]) == 0
    space = browser.checkout_space(browser.output_folder(tmp_path))
    assert dropped == [space["AGENT_BROWSER_NAMESPACE"]]
    started.assert_not_called()


def test_a_step_that_types_the_word_close_keeps_the_session_records(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, browser: ModuleType
) -> None:
    calls = tmp_path / "calls.txt"
    listed = '{"success":true,"data":{"sessions":["s"]}}'
    quiet_tool(
        tmp_path, monkeypatch, browser, f"echo \"$*\" >> '{calls}'\necho '{listed}'"
    )
    records = browser_notes.route_file(browser.output_folder(tmp_path), "s")
    records.write_text("route.js\n")
    step = ["--session", "s", "fill", "#status", "close"]
    assert browser.browser_command(tmp_path, step) == 0
    assert " ".join(step) in calls.read_text().splitlines()
    assert records.read_text() == "route.js\n"


def test_a_close_whose_session_listing_fails_keeps_the_session_records(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, browser: ModuleType
) -> None:
    calls = tmp_path / "calls.txt"
    quiet_tool(tmp_path, monkeypatch, browser, f"echo \"$*\" >> '{calls}'\necho no")
    records = browser_notes.route_file(browser.output_folder(tmp_path), "s")
    records.write_text("route.js\n")
    assert browser.browser_command(tmp_path, ["--session", "s", "close"]) == 0
    assert calls.read_text().splitlines()[-2:] == [
        "--session s close",
        "session list --json",
    ]
    assert records.read_text() == "route.js\n"


def test_a_session_file_that_is_not_text_names_the_read_that_failed(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
) -> None:
    quiet_tool(tmp_path, monkeypatch, browser)
    folder = browser.output_folder(tmp_path)
    browser_notes.route_file(folder, "s").write_bytes(
        b"\xcf\xfa\xed\xfe\x07\x00\x00\x01"
    )
    assert browser.browser_command(tmp_path, ["--session", "s", "close"]) == 1
    shown = capsys.readouterr().err
    assert "can't decode byte 0xcf" in shown
    assert "browser_notes.py:" in shown
    assert "route_file(folder, session).read_text()" in shown
