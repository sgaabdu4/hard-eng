"""A step that started the page again for its init scripts is refused, and a route's init scripts join every step of its session."""

import json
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
from test_browser import fake_tool, page, plain_step, session
from test_browser_capture_errors import one_image, stub_capture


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


HELD = ["own.js", "second one.js"]


def capture_source(root: Path, source: str) -> list[str]:
    """The source words of a capture: a states file, a record to take again, with or without steps, or a URL."""
    url = "http://127.0.0.1:9/a"
    steps = [["wait", "30"]] if source.endswith("with-steps") else list[list[str]]()
    entry: dict[str, object] = {"url": url, "steps": steps}
    if source == "url":
        return [url]
    path = root / "source.json"
    if source.startswith("states"):
        names = ["a", "b"] if source == "states-two-pages" else ["a"]
        path.write_text(json.dumps([{"name": name, **entry} for name in names]))
        return ["--states", str(path)]
    path.write_text(json.dumps({"image": "a-390.png", "replay": entry}))
    return ["--again", str(path)]


def capture_calls(
    browser: ModuleType,
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    source: str,
    held: bool,
    own: str = "",
    state: str = "",
) -> tuple[int, list[tuple[str, ...]]]:
    """The exit code and the tool steps of a capture of session `s1`, which holds a route start script or not, with the start scripts of the environment."""
    monkeypatch.setenv("AGENT_BROWSER_INIT_SCRIPTS", own)
    stub_capture(browser, monkeypatch, one_image)
    calls: list[tuple[str, ...]] = []

    def record(
        _tool: str, _folder: Path, _name: str, *arguments: str, text: str | None = None
    ) -> subprocess.CompletedProcess[str]:
        del text
        calls.append(arguments)
        return subprocess.CompletedProcess([], 0, stdout="", stderr="")

    monkeypatch.setattr(browser, "run_tool", record)
    if held:
        for name in HELD:
            (root / name).write_text("window.x = 1;\n")
        with monkeypatch.context() as there:
            there.chdir(root)
            keep_route_scripts(browser.output_folder(root), "s1", HELD)
    words = ["capture", *capture_source(root, source), "--session", "s1"]
    if state:
        words += ["--state", state]
    return int(browser.browser_command(root, words)), calls


@pytest.mark.parametrize(
    "source", ["states-with-steps", "states-two-pages", "again-with-steps"]
)
def test_a_capture_that_closes_its_session_refuses_route_start_scripts(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
    source: str,
) -> None:
    code, calls = capture_calls(browser, tmp_path, monkeypatch, source, held=True)
    assert (code, calls) == (1, [])
    held = [str((tmp_path / name).resolve()) for name in HELD]
    ready = f"AGENT_BROWSER_INIT_SCRIPTS='{','.join(held)}'"
    assert (
        "session s1 holds start scripts from --init-script. This capture closes the "
        "session between pages or widths, and the first close ends them, so nothing was "
        f"captured. Set {ready} and capture with another session name; then they run at "
        "every width and page."
    ) in capsys.readouterr().err
    assert route_scripts(browser.output_folder(tmp_path), "s1") == held


def test_the_ready_start_script_value_keeps_the_scripts_of_the_environment(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
) -> None:
    held = [str((tmp_path / name).resolve()) for name in HELD]
    own = f"/own/first.js,{held[0]}"
    capture_calls(browser, tmp_path, monkeypatch, "again-with-steps", True, own)
    ready = ",".join(["/own/first.js", *held])
    assert f"Set AGENT_BROWSER_INIT_SCRIPTS='{ready}' and" in capsys.readouterr().err


@pytest.mark.parametrize(
    ("source", "held"),
    [
        ("url", True),
        ("states-no-steps", True),
        ("again-no-steps", True),
        ("states-with-steps", False),
        ("states-no-steps", False),
        ("states-two-pages", False),
        ("again-with-steps", False),
    ],
)
def test_a_capture_that_keeps_its_session_or_has_no_route_start_scripts_goes_on(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    browser: ModuleType,
    source: str,
    held: bool,
) -> None:
    code, calls = capture_calls(browser, tmp_path, monkeypatch, source, held)
    closes = 2 if source == "states-two-pages" else 1
    assert (code, calls) == (0, [("close",)] * closes)


def saved_state(root: Path, origin: str, indexed: bool) -> str:
    """A saved sign-in state file, with or without a copy of IndexedDB."""
    saved: dict[str, object] = {"cookies": [], "origins": []}
    if indexed:
        stores = list[str]()
        databases = [{"name": "account", "version": 1, "stores": stores}]
        saved["hardEngIndexedDB"] = {"origin": origin, "databases": databases}
    path = root / "role.json"
    path.write_text(json.dumps(saved))
    return str(path)


@pytest.mark.parametrize("source", ["url", "states-no-steps", "again-no-steps"])
def test_a_capture_that_restores_indexed_db_refuses_route_start_scripts(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
    source: str,
) -> None:
    """Regression #1435: the close that restores IndexedDB ended the route start scripts before the first width."""
    state = saved_state(tmp_path, "http://127.0.0.1:9", indexed=True)
    code, calls = capture_calls(
        browser, tmp_path, monkeypatch, source, held=True, state=state
    )
    assert (code, calls) == (1, [])
    held = [str((tmp_path / name).resolve()) for name in HELD]
    ready = f"AGENT_BROWSER_INIT_SCRIPTS='{','.join(held)}'"
    assert (
        "session s1 holds start scripts from --init-script. This capture closes the "
        "session to restore the IndexedDB of the saved state, and that close ends them, "
        f"so nothing was captured. Set {ready} and capture with another session name; "
        "then they run at every width and page."
    ) in capsys.readouterr().err
    assert route_scripts(browser.output_folder(tmp_path), "s1") == held


@pytest.mark.parametrize(("held", "indexed"), [(True, False), (False, True)])
def test_a_capture_with_a_saved_state_and_no_loss_is_not_refused(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
    held: bool,
    indexed: bool,
) -> None:
    state = saved_state(tmp_path, "http://127.0.0.1:9", indexed)
    code, _ = capture_calls(
        browser, tmp_path, monkeypatch, "url", held=held, state=state
    )
    assert code == 0, capsys.readouterr().err


def mark_script(root: Path) -> Path:
    """A start script that adds an element for `--ring`, so a width without the script keeps no image."""
    script = root / "own.js"
    script.write_text(
        "addEventListener('DOMContentLoaded', () => "
        "document.body.insertAdjacentHTML('beforeend', '<p id=mark>Mark</p>'));\n"
    )
    return script


def opened_with_mark(
    root: Path, site: str, monkeypatch: pytest.MonkeyPatch
) -> tuple[str, str]:
    """A session that opened one page with the mark script as its route start script; its name and the page's address."""
    monkeypatch.delenv("AGENT_BROWSER_INIT_SCRIPTS", raising=False)
    page(root, "a.html", "<p>Text</p>")
    name, url = session(), f"{site}/a.html"
    script = str(mark_script(root))
    plain_step(root, name, "open", "--init-script", script, url)
    return name, url


def test_a_route_start_script_runs_at_each_width_of_one_page_with_no_steps(
    tmp_path: Path, site: str, monkeypatch: pytest.MonkeyPatch, browser: ModuleType
) -> None:
    name, url = opened_with_mark(tmp_path, site, monkeypatch)
    states = tmp_path / "states.json"
    states.write_text(json.dumps([{"name": "a", "url": url, "steps": []}]))
    words = ["--states", str(states), "--session", name, "--ring", "#mark"]
    browser.browser_command(tmp_path, ["capture", *words])
    images = (tmp_path / ".hard-eng/browser").glob("*.png")
    assert sorted(image.name for image in images) == [
        "a-1280.png",
        "a-390.png",
        "a-768.png",
    ]


def test_a_route_start_script_runs_at_each_width_of_a_url_capture_with_a_saved_state(
    tmp_path: Path, site: str, monkeypatch: pytest.MonkeyPatch, browser: ModuleType
) -> None:
    name, url = opened_with_mark(tmp_path, site, monkeypatch)
    state = saved_state(tmp_path, site, indexed=False)
    words = [url, "--state", state, "--session", name, "--ring", "#mark"]
    browser.browser_command(tmp_path, ["capture", *words])
    images = (tmp_path / ".hard-eng/browser").glob("*.png")
    assert len(list(images)) == 3


def test_start_scripts_of_the_environment_run_at_each_width_and_page(
    tmp_path: Path, site: str, monkeypatch: pytest.MonkeyPatch, browser: ModuleType
) -> None:
    script = mark_script(tmp_path)
    monkeypatch.setenv("AGENT_BROWSER_INIT_SCRIPTS", str(script))
    page(tmp_path, "a.html", "<button id=show>Show</button>")
    steps: dict[str, list[list[str]]] = {
        "plain": [],
        "waits": [["wait", "30"]],
        "clicks": [["click", "#show"]],
    }
    states = tmp_path / "states.json"
    states.write_text(
        json.dumps(
            [
                {"name": name, "url": f"{site}/a.html", "steps": taken}
                for name, taken in steps.items()
            ]
        )
    )
    words = ["--states", str(states), "--session", session(), "--ring", "#mark"]
    browser.browser_command(tmp_path, ["capture", *words])
    images = (tmp_path / ".hard-eng/browser").glob("*.png")
    assert sorted(image.name for image in images) == sorted(
        f"{name}-{width}.png" for name in steps for width in (390, 768, 1280)
    )
