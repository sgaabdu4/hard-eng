"""A capture names a missing local server in one line, before any browser tool starts."""

import socket
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import session


def stub_capture(
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    page: Callable[[str, Path, object, int], Path],
) -> None:
    """Replace the tool and its page steps, so a capture runs with no browser."""

    def tool() -> str:
        return "x"

    def no_limit(*_: object) -> None:
        return None

    def no_run(*_: object, **__: object) -> None:
        return None

    monkeypatch.setattr(browser, "ensure_tool", tool)
    monkeypatch.setattr(browser, "limit_sessions", no_limit)
    monkeypatch.setattr(browser, "run_tool", no_run)
    monkeypatch.setattr(browser, "capture_page", page)


def unused_port() -> int:
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return int(probe.getsockname()[1])


def test_a_capture_with_no_local_server_names_the_address_in_one_line(
    tmp_path: Path, browser: ModuleType, capsys: pytest.CaptureFixture[str]
) -> None:
    url = f"http://127.0.0.1:{unused_port()}/home.html"
    code = browser.browser_command(
        tmp_path, ["capture", url, "--session", session(), "--name", "down"]
    )
    error = capsys.readouterr().err
    assert code == 1
    assert error == f"Hard Eng: no server answers at {url}\n"


def test_a_capture_names_the_address_before_any_browser_tool_starts(
    tmp_path: Path,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    started: list[str] = []

    def tool() -> str:
        started.append("tool")
        return "x"

    monkeypatch.setattr(browser, "ensure_tool", tool)
    url = f"http://localhost:{unused_port()}/"
    assert (
        browser.browser_command(
            tmp_path, ["capture", url, "--session", session(), "--name", "down"]
        )
        == 1
    )
    assert started == []
    assert "no server answers at" in capsys.readouterr().err


def test_a_capture_of_a_page_that_is_not_on_this_machine_is_not_probed(
    tmp_path: Path,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    probed: list[object] = []

    def probe(*args: object, **_: object) -> None:
        probed.append(args)

    def one_image(_tool: str, _root: Path, _args: object, _width: int) -> Path:
        return tmp_path / "a.png"

    monkeypatch.setattr(socket, "create_connection", probe)
    stub_capture(browser, monkeypatch, one_image)
    code = browser.browser_command(
        tmp_path,
        ["capture", "https://example.com/", "--session", session(), "--name", "far"],
    )
    assert code == 0
    assert probed == []
    assert capsys.readouterr().out.count("a.png") == 3


def test_a_capture_of_a_running_local_server_is_not_stopped(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    def one_image(_tool: str, _root: Path, _args: object, _width: int) -> Path:
        return tmp_path / "a.png"

    stub_capture(browser, monkeypatch, one_image)
    code = browser.browser_command(
        tmp_path, ["capture", f"{site}/home", "--session", session(), "--name", "up"]
    )
    assert code == 0
