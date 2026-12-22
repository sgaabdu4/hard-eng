"""The step that `look` prints for two plain captures, run word for word with a real browser."""

import os
import re
import shlex
import shutil
import subprocess
from pathlib import Path
from types import ModuleType

import pytest
from conftest import SOURCE, git
from test_browser import open_sessions, page, plain_step, session
from test_look import good_answer, install_agent, look_project, run_look
from test_look_old_drift import redrawn
from test_look_saved_drift import NONE, step_in

project = pytest.fixture(look_project)
PATH = os.environ["PATH"]
STYLE = (
    "<style>body{margin:0;font:16px/1.5 sans-serif;color:#111;background:#fff}main{padding:24px}"
    "ul{list-style:none;margin:24px 0;padding:0}"
    "li{padding:PADpx;border:1px solid #888;margin-bottom:16px}</style>"
)
LIST = "<main><h1>Orders</h1><ul><li>First order</li><li>Second order</li><li>Third order</li></ul></main>"


def run_printed(root: Path, command: str) -> None:
    done = subprocess.run(
        shlex.split(command),
        cwd=root,
        env=os.environ | {"PATH": PATH},
        capture_output=True,
        text=True,
        check=False,
        timeout=300,
    )
    assert done.returncode == 0, done.stderr


def test_the_printed_commands_of_two_plain_pages_lead_to_a_passing_look(
    tmp_path: Path,
    project: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, _ = redrawn(tmp_path, monkeypatch, NONE, NONE)
    with (root / ".git/info/exclude").open("a") as handle:
        handle.write(".hooks/\n")
    shutil.copytree(
        SOURCE / ".hooks",
        root / ".hooks",
        ignore=shutil.ignore_patterns("__pycache__"),
        dirs_exist_ok=True,
    )
    for name, pad in (("a", "16"), ("b", "8")):
        page(tmp_path, f"{name}.html", STYLE.replace("PAD", pad) + LIST)
    fakes = os.environ["PATH"]
    monkeypatch.setenv("PATH", PATH)
    others = [session() for _ in range(3)]
    for other in others:
        plain_step(root, other, "open", f"{site}/a.html")

    def held() -> list[str]:
        shown = open_sessions(browser, root)
        return [other for other in others if other in shown] + re.findall(
            r"step-\w+", shown
        )

    try:
        for name in ("a", "b"):
            run_printed(
                root,
                f"python3 .hooks/hard-eng.py browser capture '{site}/{name}.html' --session {session()} --name {name}",
            )
        images = sorted((root / ".hard-eng/browser").glob("[ab]-*.png"))
        monkeypatch.setenv("PATH", fakes)
        install_agent(tmp_path, "claude", len(images), good_answer(len(images)))
        capsys.readouterr()
        assert run_look(root, "codex", images)["outcome"] == "findings"
        [step] = step_in(capsys.readouterr().out)
        monkeypatch.setenv("PATH", PATH)
        branch = git(root, "branch", "--show-current").strip()
        commands = re.findall(r"`((?:git|python3) [^`]+)`", step)
        assert [command.split()[0] for command in commands] == [
            "git",
            "python3",
            "python3",
        ]
        for number, command in enumerate(commands):
            fresh = command.replace("<fresh-name>", f"step-{number}")
            run_printed(root, fresh.replace("<url>", site))
            assert held() == others
        git(root, "switch", "-q", branch)
        monkeypatch.setenv("PATH", fakes)
        assert run_look(root, "codex", images)["outcome"] == "clean"
        assert step_in(capsys.readouterr().out) == []
    finally:
        monkeypatch.setenv("PATH", PATH)
        for other in others:
            plain_step(root, other, "close")
