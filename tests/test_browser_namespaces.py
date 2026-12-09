"""A browser namespace folder goes when its last session closes, a live session keeps it, and the test run leaves the home folder's namespaces alone."""

import os
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import fake_tool


def namespace(browser: ModuleType, folder: Path) -> Path:
    name = browser.checkout_space(folder)["AGENT_BROWSER_NAMESPACE"]
    return Path(os.environ["AGENT_BROWSER_SOCKET_DIR"]) / "namespaces" / name


def leave_session(space: Path, name: str, live: bool) -> None:
    run = space / "run"
    run.mkdir(parents=True, exist_ok=True)
    kept = ("lock", "target", "pid", "sock") if live else ("lock", "target")
    for suffix in kept:
        (run / f"{name}.{suffix}").write_text("")


@pytest.fixture
def sockets(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    folder = tmp_path / "sockets"
    folder.mkdir()
    monkeypatch.setenv("AGENT_BROWSER_SOCKET_DIR", str(folder))
    return folder


def test_closing_the_last_session_removes_the_namespace_folder(
    tmp_path: Path,
    sockets: Path,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    del sockets
    tool = fake_tool(tmp_path, monkeypatch, "exit 0\n")
    folder = browser.output_folder(tmp_path)
    space = namespace(browser, folder)
    leave_session(space, "one", live=False)
    browser.run_tool(str(tool), folder, "one", "close")
    assert not space.exists()


def test_a_live_session_of_the_same_namespace_keeps_the_folder(
    tmp_path: Path,
    sockets: Path,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    del sockets
    tool = fake_tool(tmp_path, monkeypatch, "exit 0\n")
    folder = browser.output_folder(tmp_path)
    space = namespace(browser, folder)
    leave_session(space, "one", live=False)
    leave_session(space, "two", live=True)
    browser.run_tool(str(tool), folder, "one", "close")
    assert sorted(path.name for path in (space / "run").iterdir()) == [
        "one.lock",
        "one.target",
        "two.lock",
        "two.pid",
        "two.sock",
        "two.target",
    ]


def test_a_step_that_is_not_a_close_leaves_the_folder(
    tmp_path: Path,
    sockets: Path,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    del sockets
    tool = fake_tool(tmp_path, monkeypatch, "exit 0\n")
    folder = browser.output_folder(tmp_path)
    space = namespace(browser, folder)
    leave_session(space, "one", live=False)
    browser.run_tool(str(tool), folder, "one", "open", "about:blank")
    assert space.exists()


def test_another_checkouts_namespace_is_never_removed(
    tmp_path: Path,
    sockets: Path,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    del sockets
    tool = fake_tool(tmp_path, monkeypatch, "exit 0\n")
    mine, other = tmp_path / "mine", tmp_path / "other"
    mine.mkdir()
    other.mkdir()
    theirs = namespace(browser, browser.output_folder(other))
    leave_session(theirs, "one", live=False)
    browser.run_tool(str(tool), browser.output_folder(mine), "one", "close")
    assert theirs.exists()


def test_the_test_run_keeps_the_browser_sockets_out_of_the_home_folder(
    tmp_path: Path, browser: ModuleType
) -> None:
    sockets = Path(os.environ["AGENT_BROWSER_SOCKET_DIR"])
    assert not sockets.is_relative_to(Path.home() / ".agent-browser")
    env = browser.checkout_space(browser.output_folder(tmp_path))
    assert env["AGENT_BROWSER_SOCKET_DIR"] == str(sockets)
