"""A step that started the page again for its init scripts is refused, and a route's init scripts join every step of its session."""

import subprocess
from pathlib import Path
from types import ModuleType

import pytest
from browser_notes import (
    keep_route_scripts,
    record_action,
    route_scripts,
    session_position,
    split_route_scripts,
)
from test_browser import fake_tool


def test_the_environment_init_script_marks_a_manual_open(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    script = tmp_path / "route.js"
    script.write_text("window.archivedOrders = true")
    monkeypatch.setenv("AGENT_BROWSER_INIT_SCRIPTS", str(script))
    record_action(tmp_path, ["--session", "orders", "open", "http://localhost/orders"])
    start, _, context = session_position(tmp_path, "orders", float("inf"))
    assert start == "/orders"
    assert context == ["init-script"]


def test_a_step_that_started_the_page_again_for_its_init_scripts_is_refused(
    browser: ModuleType,
) -> None:
    warning = (
        "⚠ init-scripts: /a.js,/b.js → /a.js (--init-script), relaunched browser\n"
    )
    done = subprocess.CompletedProcess([], 0, stdout='"x"', stderr=warning)
    with pytest.raises(ValueError, match="started the page again") as error:
        browser.require(done)
    assert "/a.js,/b.js" in str(error.value)
    fine = subprocess.CompletedProcess([], 0, stdout='"x"', stderr="")
    assert browser.require(fine) == '"x"'


def test_the_init_scripts_of_a_route_join_every_step_of_its_session(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, browser: ModuleType
) -> None:
    monkeypatch.delenv("AGENT_BROWSER_INIT_SCRIPTS", raising=False)
    folder = browser.output_folder(tmp_path)
    own = tmp_path / "own.js"
    own.write_text("window.x = 1;\n")
    steps, files = split_route_scripts(
        [
            "--session",
            "s1",
            "open",
            "--init-script",
            str(own),
            f"--init-script={own}",
            "http://x",
        ]
    )
    assert steps == ["--session", "s1", "open", "http://x"]
    assert files == [str(own), str(own)]
    keep_route_scripts(folder, "s1", files)
    scripts = browser.checkout_space(folder, "s1")["AGENT_BROWSER_INIT_SCRIPTS"].split(
        ","
    )
    assert scripts[0] == str(own.resolve())
    assert len(scripts) == 2
    assert browser.checkout_space(folder, "s2")[
        "AGENT_BROWSER_INIT_SCRIPTS"
    ] != ",".join(scripts)
    with pytest.raises(ValueError, match="gone.js"):
        keep_route_scripts(folder, "s1", [str(tmp_path / "gone.js")])


def test_a_session_that_the_tool_no_longer_lists_loses_its_saved_init_scripts(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, browser: ModuleType
) -> None:
    monkeypatch.delenv("AGENT_BROWSER_INIT_SCRIPTS", raising=False)
    folder = browser.output_folder(tmp_path)
    own = tmp_path / "own.js"
    own.write_text("window.x = 1;\n")
    keep_route_scripts(folder, "s1", [str(own)])
    open_one = fake_tool(
        tmp_path, monkeypatch, 'echo \'{"data":{"sessions":["s1"]}}\'\n'
    )
    browser.limit_sessions(str(open_one), folder, "s1")
    assert route_scripts(folder, "s1") == [str(own.resolve())]
    none_open = fake_tool(tmp_path, monkeypatch, "echo '{\"sessions\":[]}'\n")
    browser.limit_sessions(str(none_open), folder, "s1")
    assert route_scripts(folder, "s1") == []


def test_the_empty_session_list_of_the_real_tool_clears_saved_init_scripts_and_a_wrapped_one_too(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, browser: ModuleType
) -> None:
    """The real tool prints {"sessions":[]} with no data wrapper for a checkout with no open session."""
    monkeypatch.delenv("AGENT_BROWSER_INIT_SCRIPTS", raising=False)
    folder = browser.output_folder(tmp_path)
    own = tmp_path / "own.js"
    own.write_text("window.x = 1;\n")
    for body in ('{"sessions":[]}', '{"success":true,"data":{"sessions":[]}}'):
        keep_route_scripts(folder, "s1", [str(own)])
        tool = fake_tool(tmp_path, monkeypatch, f"echo '{body}'\n")
        browser.limit_sessions(str(tool), folder, "s1")
        assert route_scripts(folder, "s1") == []


def test_a_session_opened_outside_the_command_still_reaches_the_request_delay_refusal(
    browser: ModuleType,
) -> None:
    outside = "⚠ init-scripts: default → /hold.js (--init-script), relaunched browser\n"
    done = subprocess.CompletedProcess([], 0, stdout='"x"', stderr=outside)
    assert browser.require(done) == '"x"'
