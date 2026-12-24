"""A `hook-work` run that a signal stops removes its folder; one that does not end says what it waits on."""

import os
import signal
import subprocess
import sys
import time
from pathlib import Path

import pytest
from conftest import SOURCE
from test_hook_work import (
    case_repository,
    command_line,
    hooks_repository,
    temp_folders,
)


def ended(run: subprocess.Popen[bytes], stack: Path, seconds: float) -> None:
    """Wait for a stopped run; if it does not end, fail with its process tree and Python stack, which `PYTHONFAULTHANDLER` writes to `stack`."""
    try:
        run.wait(timeout=seconds)
    except subprocess.TimeoutExpired:
        listed = subprocess.run(
            ["ps", "-A", "-o", "pid=,ppid=,stat=,command="],
            capture_output=True,
            text=True,
            check=True,
        ).stdout.splitlines()
        family = {run.pid}
        tree: list[str] = []
        for line in sorted(listed, key=lambda line: int(line.split()[0])):
            process, parent = (int(word) for word in line.split()[:2])
            if process == run.pid or parent in family:
                family.add(process)
                tree.append(line)
        run.send_signal(signal.SIGABRT)
        run.wait(timeout=30)
        for process in family - {run.pid}:
            try:
                os.kill(process, signal.SIGKILL)
            except ProcessLookupError:
                pass
        pytest.fail(
            "\n".join([f"the run did not end in {seconds} s", *tree, stack.read_text()])
        )


@pytest.mark.parametrize(
    "stopper", [signal.SIGTERM, signal.SIGHUP, signal.SIGALRM, signal.SIGINT]
)
def test_a_run_that_is_stopped_by_a_signal_leaves_no_temp_folder(
    stopper: signal.Signals, tmp_path: Path
) -> None:
    temp = tmp_path / "temp"
    temp.mkdir()
    source, base, head = hooks_repository(tmp_path, body="import time; time.sleep(600)")
    stack = tmp_path / "stack"
    with stack.open("w") as errors:
        run = subprocess.Popen(
            [
                sys.executable,
                "hook_work.py",
                *command_line(
                    source, case_repository(tmp_path), base, head, "--entry", "session"
                ),
            ],
            cwd=SOURCE,
            env={**os.environ, "TMPDIR": str(temp), "PYTHONFAULTHANDLER": "1"},
            stdout=subprocess.DEVNULL,
            stderr=errors,
        )
    deadline = time.monotonic() + 120
    while not list(temp.glob("hook-work-*/session-head-case")):
        assert run.poll() is None and time.monotonic() < deadline
        time.sleep(0.2)
    os.kill(run.pid, stopper)
    ended(run, stack, 60)
    assert run.returncode != 0
    assert temp_folders(temp) == []


def test_a_stopped_run_that_does_not_end_names_the_waiting_call(tmp_path: Path) -> None:
    script = "import time\ndef stuck_in_a_wait():\n    print(flush=True)\n    time.sleep(600)\nstuck_in_a_wait()"
    stack = tmp_path / "stack"
    with stack.open("w") as errors:
        run = subprocess.Popen(
            [sys.executable, "-c", script],
            env={**os.environ, "PYTHONFAULTHANDLER": "1"},
            stdout=subprocess.PIPE,
            stderr=errors,
        )
    assert run.stdout is not None
    run.stdout.readline()
    run.stdout.close()
    with pytest.raises(pytest.fail.Exception) as failure:
        ended(run, stack, 0.5)
    said = str(failure.value)
    assert "stuck_in_a_wait" in said
    assert f"{run.pid}" in said
