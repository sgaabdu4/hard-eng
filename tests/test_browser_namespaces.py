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
def closed(
    tmp_path: Path, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> tuple[str, Path, Path]:
    """The fake tool, the output folder and the namespace folder, which holds one closed session `one`; the sockets sit in the test's own folder."""
    sockets = tmp_path / "sockets"
    sockets.mkdir()
    monkeypatch.setenv("AGENT_BROWSER_SOCKET_DIR", str(sockets))
    tool = fake_tool(
        tmp_path, monkeypatch, 'case "$*" in *close*) exit 3;; esac\nexit 0\n'
    )
    monkeypatch.setattr(browser, "ensure_tool", lambda: str(tool))
    folder = browser.output_folder(tmp_path)
    space = namespace(browser, folder)
    leave_session(space, "one", live=False)
    return str(tool), folder, space


def test_closing_the_last_session_removes_the_namespace_folder(
    closed: tuple[str, Path, Path], browser: ModuleType
) -> None:
    tool, folder, space = closed
    browser.run_tool(tool, folder, "one", "close")
    assert not space.exists()


def test_the_plain_close_step_removes_the_namespace_folder_and_gives_the_tool_exit_code(
    closed: tuple[str, Path, Path],
    browser: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    _, _, space = closed
    monkeypatch.chdir(tmp_path)
    assert browser.browser_command(tmp_path, ["--session", "one", "close"]) == 3
    assert not space.exists()


def test_a_close_after_a_global_json_flag_is_still_a_close(
    browser: ModuleType,
) -> None:
    assert browser.step_verb(["--session", "one", "--json", "close"]) == "close"
    assert browser.step_verb(["--json", "--session=one", "close"]) == "close"
    assert browser.step_verb(["--session", "one", "open", "--json"]) == "open"


def test_a_folder_with_a_file_beyond_the_closed_session_files_is_kept(
    closed: tuple[str, Path, Path], browser: ModuleType
) -> None:
    tool, folder, space = closed
    (space / "run" / "next.config").write_text("")
    browser.run_tool(tool, folder, "one", "close")
    assert (space / "run" / "one.lock").exists()


def test_a_live_session_of_the_same_namespace_keeps_the_folder(
    closed: tuple[str, Path, Path], browser: ModuleType
) -> None:
    tool, folder, space = closed
    leave_session(space, "two", live=True)
    browser.run_tool(tool, folder, "one", "close")
    assert sorted(path.name for path in (space / "run").iterdir()) == [
        "one.lock",
        "one.target",
        "two.lock",
        "two.pid",
        "two.sock",
        "two.target",
    ]


def test_a_step_that_is_not_a_close_leaves_the_folder(
    closed: tuple[str, Path, Path], browser: ModuleType
) -> None:
    tool, folder, space = closed
    browser.run_tool(tool, folder, "one", "open", "about:blank")
    assert space.exists()


def test_another_checkouts_namespace_is_never_removed(
    closed: tuple[str, Path, Path], browser: ModuleType, tmp_path: Path
) -> None:
    tool, folder, _ = closed
    other = tmp_path / "other"
    other.mkdir()
    theirs = namespace(browser, browser.output_folder(other))
    leave_session(theirs, "one", live=False)
    browser.run_tool(tool, folder, "one", "close")
    assert theirs.exists()


def test_the_test_run_keeps_the_browser_sockets_out_of_the_home_folder(
    tmp_path: Path, browser: ModuleType
) -> None:
    sockets = Path(os.environ["AGENT_BROWSER_SOCKET_DIR"])
    assert not sockets.is_relative_to(Path.home() / ".agent-browser")
    env = browser.checkout_space(browser.output_folder(tmp_path))
    assert env["AGENT_BROWSER_SOCKET_DIR"] == str(sockets)
