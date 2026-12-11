"""A browser run never reads the native agent-browser file as a script (#1130)."""

import functools
import re
import shutil
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import found_at, no_provision
from test_browser_engine import shell_release


def test_ensure_tool_links_the_native_program_before_any_run(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, browser: ModuleType
) -> None:
    shell_release(tmp_path, monkeypatch)
    no_provision(monkeypatch, tmp_path / "shared")
    native = tmp_path / "agent-browser-native"
    native.write_text("#!/bin/sh\n")
    native.chmod(0o755)
    entry = tmp_path / "bin/agent-browser"
    entry.parent.mkdir()
    launcher = tmp_path / "agent-browser.js"
    launcher.write_text(f'#!/bin/sh\nln -sf "{native}" "{entry}"\n')
    launcher.chmod(0o755)
    entry.symlink_to(launcher)
    monkeypatch.setattr(shutil, "which", functools.partial(found_at, entry))
    assert browser.ensure_tool() == str(entry)
    assert entry.resolve() == native.resolve()


def test_binary_tool_output_names_the_tool(tmp_path: Path, browser: ModuleType) -> None:
    tool = tmp_path / "agent-browser"
    tool.write_text("#!/bin/sh\nprintf '1 | \\317\\372\\355\\376' >&2\nexit 1\n")
    tool.chmod(0o755)
    folder = browser.output_folder(tmp_path)
    browser.limit_sessions(str(tool), folder, "s")
    with pytest.raises(ValueError, match=re.escape("agent-browser failed: 1 | ")):
        browser.require(browser.run_tool(str(tool), folder, "s", "open", "x"))
