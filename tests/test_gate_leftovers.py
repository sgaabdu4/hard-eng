"""A gate that stops at its limit leaves none of its own processes running, and no process that is not proved its own is stopped (#1412)."""

import os
import signal
import subprocess
import sys
import time
from collections.abc import Generator
from pathlib import Path

import pytest
from agent_browser import browser_processes
from conftest import SOURCE, gone, running
from test_browser import PLAIN_STEP, load_browser

SLEEP = "import time; time.sleep(60)"
MARK = "HARD_ENG_GATE_RUN"
# As a browser tool does: a daemon in its own session, whose browser gets a clean environment.
DAEMON = f"""import os, subprocess, sys, time
browser = subprocess.Popen([sys.executable, '-c', {SLEEP!r}], env={{}})
open(sys.argv[2], 'w').write(str(browser.pid))
open(sys.argv[1], 'w').write(str(os.getpid()))
time.sleep(60)
"""


def starts_daemon(daemon: Path, browser: Path, then: str) -> list[str]:
    words = [sys.executable, "-c", DAEMON, str(daemon), str(browser)]
    gate = (
        "import os, subprocess, time\n"
        f"subprocess.Popen({words!r}, start_new_session=True)\n"
        f"while not (os.path.exists({str(daemon)!r}) and os.path.getsize({str(daemon)!r})): time.sleep(0.01)\n"
        f"{then}\n"
    )
    return [sys.executable, "-c", gate]


@pytest.fixture
def started() -> Generator[list[subprocess.Popen[bytes]]]:
    processes: list[subprocess.Popen[bytes]] = []
    yield processes
    for process in processes:
        process.kill()
        process.wait()


def test_a_gate_stopped_at_its_limit_leaves_no_daemon_and_no_browser(
    tmp_path: Path,
) -> None:
    from gitleaks_scan import run_gate_command

    daemon, browser = tmp_path / "daemon.pid", tmp_path / "browser.pid"
    command = starts_daemon(daemon, browser, "time.sleep(60)")
    log = tmp_path / "log"
    try:
        with log.open("w") as out, pytest.raises(subprocess.TimeoutExpired):
            run_gate_command("tests", command, tmp_path, 5, out, out)
        assert gone(daemon)
        assert gone(browser)
    finally:
        for file in (daemon, browser):
            if running(file):
                os.kill(int(file.read_text()), signal.SIGKILL)
    assert log.read_text().splitlines()[-1] == (
        "Hard Eng stopped 2 processes that this gate left running at its limit."
    )


def test_a_real_browser_session_does_not_outlive_its_gate(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gitleaks_scan import run_gate_command

    browser = load_browser(monkeypatch)
    browser.ensure_tool()
    folder = browser.output_folder(tmp_path)
    namespace = browser.checkout_space(folder)["AGENT_BROWSER_NAMESPACE"]
    opened = tmp_path / "opened"
    step = [sys.executable, "-c", PLAIN_STEP, str(tmp_path)]
    gate = (
        "import pathlib, subprocess, time\n"
        f"subprocess.run({[*step, '--session', 'left', 'open', 'about:blank']!r}, check=True)\n"
        f"pathlib.Path({str(opened)!r}).touch()\n"
        "time.sleep(120)\n"
    )
    monkeypatch.setenv("PYTHONPATH", str(SOURCE / ".hooks"))
    log = tmp_path / "log"
    try:
        with log.open("w") as out, pytest.raises(subprocess.TimeoutExpired):
            command = [sys.executable, "-c", gate]
            run_gate_command("tests", command, tmp_path, 20, out, out)
        assert opened.exists(), log.read_text()
        deadline = time.monotonic() + 5
        while (left := browser_processes(namespace)) and time.monotonic() < deadline:
            time.sleep(0.1)
        assert left == set()
    finally:
        for line in browser_processes(namespace):
            os.kill(int(line.split()[0]), signal.SIGTERM)
    assert "that this gate left running at its limit." in log.read_text()


def test_a_gate_with_no_process_left_says_nothing(tmp_path: Path) -> None:
    from gitleaks_scan import run_gate_command

    log = tmp_path / "log"
    with log.open("w") as out, pytest.raises(subprocess.TimeoutExpired):
        run_gate_command("tests", [sys.executable, "-c", SLEEP], tmp_path, 1, out, out)
    assert log.read_text() == ""


def test_only_a_process_that_carries_the_mark_of_the_gate_is_stopped(
    tmp_path: Path, started: list[subprocess.Popen[bytes]]
) -> None:
    from gate_leftovers import stop_leftovers

    folder = f"{tmp_path}/hard-eng-gate-mine"
    plain = {name: value for name, value in os.environ.items() if name != MARK}

    def start(*words: str, mark: str | None = None) -> subprocess.Popen[bytes]:
        environment = plain if mark is None else {**plain, MARK: mark}
        process = subprocess.Popen(
            [sys.executable, "-c", SLEEP, *words], env=environment
        )
        started.append(process)
        return process

    mine = start(mark=folder)
    nested = start(mark=f"{folder}{os.pathsep}{tmp_path}/hard-eng-gate-inner")
    others = [
        start(),
        start(f"{MARK}={folder}", f"--user-data-dir={folder}/profile"),
        start(mark=f"{tmp_path}/hard-eng-gate-other"),
        start(mark=f"{folder}-longer"),
    ]
    assert stop_leftovers(folder) == 2
    assert mine.wait(5) == nested.wait(5) == -signal.SIGKILL
    assert [process.poll() for process in others] == [None] * 4


def test_the_mac_list_counts_only_what_follows_the_command() -> None:
    from gate_leftovers import listed_words

    command = f"node daemon.js {MARK}=/tmp/a"
    assert listed_words(command, f"{command} HOME=/me {MARK}=/tmp/b") == [
        "HOME=/me",
        f"{MARK}=/tmp/b",
    ]
    assert listed_words(command, command) == []
    assert listed_words(command, f"other {MARK}=/tmp/b") == []
