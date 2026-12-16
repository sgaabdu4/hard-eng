"""A capture goes stale when a pin of the browser engine moves, and stays current when any other pin or part of the tool setup changes."""

import json
import threading
from pathlib import Path

import capture_fresh
import pytest
import tool_setup
import ui_measure
from conftest import commit
from test_capture_freshness import (
    after_problem,
    capture_threads,
    change,
    ui_repo,
    write_capture,
)


def test_capture_thread_check_detects_a_thread_that_replaces_another() -> None:
    retire = threading.Event()
    finish = threading.Event()
    before = threading.Thread(target=retire.wait, name="capture-worker")
    after = threading.Thread(target=finish.wait, name="capture-worker")
    before.start()
    try:
        seen = capture_threads()
        retire.set()
        before.join(timeout=5)
        assert not before.is_alive()
        after.start()
        assert capture_threads(seen) == {after}
    finally:
        retire.set()
        finish.set()
        before.join(timeout=5)
        if after.ident is not None:
            after.join(timeout=5)


def captured(tmp_path: Path) -> Path:
    root = ui_repo(tmp_path)
    write_capture(root)
    change(root, {".hooks/tool_setup.py": "x = 2\n"})
    return root


def test_a_record_names_the_engine_pins_it_was_taken_with(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    write_capture(root)
    record = json.loads((root / ".hard-eng/browser/after-390.json").read_text())
    assert record["engine"] == capture_fresh.engine_pins()
    assert set(record["engine"]) == {"shell", "shell_sha256", "tool"}


def test_a_scratch_pin_bump_keeps_the_capture_current(tmp_path: Path) -> None:
    root = ui_repo(tmp_path)
    setup = root / ".hooks/tool_setup.py"
    setup.write_text('TOOL_VERSIONS = {"skylos": "5.10.0"}\n')
    first = commit(root, "pin")
    setup.write_text('TOOL_VERSIONS = {"skylos": "5.10.1"}\n')
    second = commit(root, "bump")
    assert capture_fresh.screen_neutral(".hooks/tool_setup.py", [], set())
    record = {"commit": first, "dirty": False, "engine": capture_fresh.engine_pins()}
    assert capture_fresh.capture_current(root, record, second)


def test_a_change_to_the_tool_setup_keeps_the_capture_current(tmp_path: Path) -> None:
    assert after_problem(captured(tmp_path)) is None


@pytest.mark.parametrize(
    ("owner", "name", "value"),
    [
        ("pins", "SHELL_VERSION", "999.0.0.0"),
        ("tools", "agent-browser", "9.9.9"),
        ("packages", "agent-browser", "npm:another-browser"),
        ("hashes", "mac-arm64", "0" * 64),
    ],
    ids=[
        "the-headless-shell",
        "agent-browser",
        "the-agent-browser-package",
        "a-headless-shell-hash",
    ],
)
def test_a_move_of_an_engine_pin_makes_the_capture_stale(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    owner: str,
    name: str,
    value: str,
) -> None:
    root = ui_repo(tmp_path)
    write_capture(root)
    change(root, {".hooks/tool_setup.py": "x = 3\n"})
    assert after_problem(root) is None
    if owner == "pins":
        monkeypatch.setattr(tool_setup, name, value)
    else:
        table = {
            "tools": tool_setup.TOOL_VERSIONS,
            "packages": tool_setup.PACKAGES,
            "hashes": tool_setup.SHELL_SHA256,
        }
        monkeypatch.setitem(table[owner], name, value)
    problem = after_problem(root)
    assert problem is not None and "browser engine" in problem


@pytest.mark.parametrize(
    ("table", "name", "value"),
    [
        ("TOOL_VERSIONS", "skylos", "9.9.9"),
        ("TOOL_VERSIONS", "semgrep", "9.9.9"),
        ("PACKAGES", "biome", "npm:another-biome"),
    ],
)
def test_a_move_of_a_pin_that_no_capture_reads_keeps_the_capture_current(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    table: str,
    name: str,
    value: str,
) -> None:
    root = ui_repo(tmp_path)
    write_capture(root)
    change(root, {".hooks/tool_setup.py": "x = 3\n"})
    monkeypatch.setitem(getattr(tool_setup, table), name, value)
    monkeypatch.setattr(tool_setup, "RELEASE_AGE_SECONDS", 1)
    assert after_problem(root) is None


def drop_engine(root: Path) -> None:
    for path in (root / ".hard-eng/browser").glob("after-*.json"):
        data = json.loads(path.read_text())
        del data["engine"]
        path.write_text(json.dumps(data))


def test_a_record_with_no_engine_pins_is_judged_by_its_files_only(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    write_capture(root)
    drop_engine(root)
    change(root, {"README.md": "# App again\n"})
    assert after_problem(root) is None
    assert ui_measure.checkout_state(root)["dirty"] is False


def test_a_record_with_no_engine_pins_goes_stale_when_the_tool_setup_changed(
    tmp_path: Path,
) -> None:
    root = ui_repo(tmp_path)
    write_capture(root)
    drop_engine(root)
    change(root, {".hooks/tool_setup.py": "x = 3\n"})
    problem = after_problem(root)
    assert problem is not None and "browser engine" in problem


def test_the_pins_are_read_only_when_the_tool_setup_changed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = ui_repo(tmp_path)
    write_capture(root)
    change(root, {"README.md": "# App again\n"})
    reads: list[str] = []
    monkeypatch.setattr(
        capture_fresh, "engine_pins", lambda: reads.append("read") or {}
    )
    assert after_problem(root) is None
    assert reads == []
