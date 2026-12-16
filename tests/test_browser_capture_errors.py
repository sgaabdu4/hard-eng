"""A capture that fails names a missing local server in one line; a capture that succeeds does no probe."""

import json
import socket
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import session


def stub_capture(
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    page: Callable[[str, Path, object, int, object], tuple[Path, str, str]],
) -> None:
    """Replace the tool and its page steps, so a capture runs with no browser."""
    import browser_states
    import ui_load_frames

    def no_frames(*_: object) -> dict[int, object]:
        return dict.fromkeys(browser.WIDTHS)

    def no_states(*_: object) -> None:
        return None

    def stepped(tool_name: str, root: Path, args: object, width: int) -> Path:
        return page(tool_name, root, args, width, None)[0]

    def tool() -> str:
        return "x"

    def no_limit(*_: object) -> None:
        return None

    def no_run(*_: object, **__: object) -> subprocess.CompletedProcess[str]:
        return subprocess.CompletedProcess([], 0, stdout="", stderr="")

    monkeypatch.setattr(browser, "ensure_tool", tool)
    monkeypatch.setattr(browser, "limit_sessions", no_limit)
    monkeypatch.setattr(browser, "run_tool", no_run)
    monkeypatch.setattr(ui_load_frames, "frames_before_code", no_frames)
    monkeypatch.setattr(browser, "capture_page", page)
    monkeypatch.setattr(browser_states, "capture_stepped_page", stepped)
    monkeypatch.setattr(ui_load_frames, "state_pages", no_states)
    monkeypatch.setattr(ui_load_frames, "add_states", no_states)


def unused_port() -> int:
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return int(probe.getsockname()[1])


def failing(
    _tool: str, _root: Path, _args: object, _width: int, _before: object
) -> tuple[Path, str, str]:
    raise ValueError("the page did not load")


def clean_image(folder: Path, width: int) -> Path:
    """An image path with the clean record that a capture writes beside it."""
    image = folder / f"a-{width}.png"
    record: dict[str, object] = {
        "image": image.name,
        "width": width,
        "findings": [],
        "route": "/",
    }
    image.with_suffix(".json").write_text(json.dumps(record))
    return image


def one_image(
    _tool: str, root: Path, _args: object, width: int, _before: object
) -> tuple[Path, str, str]:
    return clean_image(root, width), "", ""


def capture_code(browser: ModuleType, folder: Path, url: str, name: str) -> int:
    return int(
        browser.browser_command(
            folder, ["capture", url, "--session", session(), "--name", name]
        )
    )


def test_a_failed_capture_with_no_local_server_names_the_address_in_one_line(
    tmp_path: Path,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    stub_capture(browser, monkeypatch, failing)
    url = f"http://127.0.0.1:{unused_port()}/home.html"
    code = capture_code(browser, tmp_path, url, "down")
    assert code == 1
    assert capsys.readouterr().err == f"Hard Eng: no server answers at {url}\n"


def test_a_failed_capture_of_a_running_local_server_keeps_its_own_error(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    stub_capture(browser, monkeypatch, failing)
    code = capture_code(browser, tmp_path, f"{site}/home", "up")
    assert code == 1
    assert capsys.readouterr().err == "Hard Eng: the page did not load\n"


@pytest.mark.parametrize(
    ("url", "name"),
    [("https://example.com/", "far"), ("http://app.localhost:3000/", "sub")],
)
def test_a_failed_capture_of_a_page_that_is_not_on_this_machine_is_not_probed(
    tmp_path: Path,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    url: str,
    name: str,
) -> None:
    probed: list[object] = []

    def probe(*args: object, **_: object) -> None:
        probed.append(args)

    monkeypatch.setattr(socket, "create_connection", probe)
    stub_capture(browser, monkeypatch, failing)
    code = capture_code(browser, tmp_path, url, name)
    assert code == 1
    assert probed == []
    assert capsys.readouterr().err == "Hard Eng: the page did not load\n"


def test_a_capture_whose_server_answers_imports_no_address_module_and_opens_no_socket(
    tmp_path: Path, site: str, browser: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    opened: list[object] = []

    def connect(*args: object, **_: object) -> None:
        opened.append(args)

    monkeypatch.delitem(sys.modules, "ipaddress", raising=False)
    monkeypatch.setattr(socket, "create_connection", connect)
    stub_capture(browser, monkeypatch, one_image)
    code = capture_code(browser, tmp_path, f"{site}/home", "up")
    assert code == 0
    assert opened == []
    assert "ipaddress" not in sys.modules
