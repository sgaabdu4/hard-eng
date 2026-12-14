"""A capture tries once more after a no-reply error of the browser tool."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import session
from test_browser_capture_errors import clean_image, stub_capture

NO_REPLY = (
    "agent-browser failed: Resource temporarily unavailable (os error 35) "
    "(the command reached the daemon but no response came back; it may or may not "
    "have run, so it was not retried)"
)


def stubbed(
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
    replies: list[str],
) -> list[int]:
    """Replace the page steps: each call takes the next reply, an error text or an empty text for an image."""
    widths: list[int] = []

    def page(
        tool: str, root: Path, args: object, width: int, _before: object
    ) -> tuple[Path, str, str]:
        widths.append(width)
        reply = replies.pop(0)
        if reply:
            raise ValueError(reply)
        return clean_image(tmp_path, width), "", ""

    stub_capture(browser, monkeypatch, page)
    return widths


def run_capture(browser: ModuleType, tmp_path: Path) -> int:
    return int(
        browser.browser_command(
            tmp_path,
            ["capture", "https://example.com/", "--session", session(), "--name", "r"],
        )
    )


def test_one_no_reply_error_retries_the_capture_once_with_one_line(
    tmp_path: Path,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    widths = stubbed(browser, monkeypatch, tmp_path, [NO_REPLY, "", "", ""])
    assert run_capture(browser, tmp_path) == 0
    seen = capsys.readouterr()
    assert seen.err.count("browser: retried") == 1
    assert seen.err.count("\n") == 2
    assert "browser: r at /: clean" in seen.err
    assert seen.out.count(".png") == 3
    assert len(widths) == 4


def test_a_no_reply_error_on_a_page_with_a_click_is_not_retried(
    tmp_path: Path,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    widths = stubbed(browser, monkeypatch, tmp_path, [NO_REPLY])
    states = tmp_path / "states.json"
    page = {"name": "r", "url": "https://example.com/", "steps": [["click", "#send"]]}
    states.write_text(json.dumps([page]))
    code = browser.browser_command(
        tmp_path, ["capture", "--states", str(states), "--session", session()]
    )
    assert code == 1
    assert "browser: retried" not in capsys.readouterr().err
    assert len(widths) == 1


def test_a_no_reply_error_on_a_wait_only_state_is_retried(
    tmp_path: Path,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    widths = stubbed(browser, monkeypatch, tmp_path, [NO_REPLY, "", "", ""])
    states = tmp_path / "states.json"
    page = {
        "name": "r",
        "url": "https://example.com/",
        "steps": [["wait", "#results"]],
    }
    states.write_text(json.dumps([page]))
    code = browser.browser_command(
        tmp_path, ["capture", "--states", str(states), "--session", session()]
    )
    assert code == 0
    assert capsys.readouterr().err.count("browser: retried") == 1
    assert len(widths) == 4


def test_a_second_no_reply_error_exits_one(
    tmp_path: Path,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    widths = stubbed(browser, monkeypatch, tmp_path, [NO_REPLY, NO_REPLY])
    assert run_capture(browser, tmp_path) == 1
    seen = capsys.readouterr()
    assert seen.err.count("browser: retried") == 1
    assert "no response came back" in seen.err
    assert seen.out == ""
    assert len(widths) == 2


def test_any_other_error_is_not_retried(
    tmp_path: Path,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    widths = stubbed(
        browser, monkeypatch, tmp_path, ["agent-browser failed: net::ERR_ABORTED"]
    )
    assert run_capture(browser, tmp_path) == 1
    assert "browser: retried" not in capsys.readouterr().err
    assert len(widths) == 1
