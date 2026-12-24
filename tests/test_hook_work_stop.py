"""A `hook-work` run that a signal stops removes its folder; one that does not end says what it waits on."""

import gc
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import weakref
from collections.abc import Generator
from pathlib import Path

import pytest
from conftest import SOURCE
from test_hook_work import (
    case_repository,
    command_line,
    hooks_repository,
    temp_folders,
)

import hook_work


@pytest.fixture
def interrupt_is_heard() -> Generator[None]:
    """A shell starts a background job with the interrupt ignored, and each program that it starts inherits that."""
    earlier = signal.signal(signal.SIGINT, signal.default_int_handler)
    yield
    signal.signal(signal.SIGINT, earlier)


interrupt_heard = pytest.mark.usefixtures(interrupt_is_heard.__name__)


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


@interrupt_heard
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


# The hook of head then runs until it is stopped.
SLEEPS = "import time; time.sleep(600)"
# Python drops the exit that the handler raises in a `__del__`, here while the head clone is built.
DROPPED_STOP = """
import signal, sys

import hook_work


class Gone:
    def __del__(self):
        signal.raise_signal(signal.SIGALRM)


build = hook_work.build_clone


def build_and_stop(case, tree, clone, *words):
    build(case, tree, clone, *words)
    if clone.name == "session-head-case":
        Gone()


hook_work.build_clone = build_and_stop
raise SystemExit(hook_work.main(sys.argv[1:]))
"""
# A signal that another thread takes breaks no wait of the main thread, as one that comes just before the wait.
QUIET_STOP = """
import signal, sys, threading, time
from pathlib import Path

import hook_work

marker = Path(sys.argv[1])


def stop_quietly():
    while not marker.exists():
        time.sleep(0.1)
    time.sleep(1)
    signal.pthread_kill(threading.get_ident(), signal.SIGTERM)


threading.Thread(target=stop_quietly, daemon=True).start()
raise SystemExit(hook_work.main(sys.argv[2:]))
"""


def stopped_run(tmp_path: Path, script: str, body: str, *words: str) -> int:
    """The exit of a `hook-work` run that `script` stops; it must end soon and leave no temp folder."""
    temp = tmp_path / "temp"
    temp.mkdir()
    source, base, head = hooks_repository(tmp_path, body=body)
    line = command_line(
        source, case_repository(tmp_path), base, head, "--entry", "session"
    )
    stack = tmp_path / "stack"
    with stack.open("w") as errors:
        run = subprocess.Popen(
            [sys.executable, "-c", script, *words, *line],
            cwd=SOURCE,
            env={**os.environ, "TMPDIR": str(temp), "PYTHONFAULTHANDLER": "1"},
            stdout=subprocess.DEVNULL,
            stderr=errors,
        )
    ended(run, stack, 60)
    assert temp_folders(temp) == []
    return run.returncode


def test_a_run_whose_stop_python_dropped_ends_and_leaves_no_temp_folder(
    tmp_path: Path,
) -> None:
    assert stopped_run(tmp_path, DROPPED_STOP, SLEEPS) == 128 + signal.SIGALRM


def test_a_stop_that_breaks_no_wait_ends_a_run_that_waits_for_a_hook(
    tmp_path: Path,
) -> None:
    marker = tmp_path / "hook-started"
    body = f"import time; Path({str(marker)!r}).touch(); time.sleep(600)"
    code = stopped_run(tmp_path, QUIET_STOP, body, str(marker))
    assert code == 128 + signal.SIGTERM


def stop_in(callback: str, number: signal.Signals) -> None:
    """Send the signal from a callback whose exception Python drops."""

    class Held:
        def __del__(self) -> None:
            if callback == "del":
                signal.raise_signal(number)

    def collected(_phase: str, _info: dict[str, int]) -> None:
        gc.callbacks.remove(collected)
        signal.raise_signal(number)

    if callback == "gc":
        gc.callbacks.append(collected)
        gc.collect()
        return
    held = Held()
    kept = (
        weakref.ref(held, lambda _: signal.raise_signal(number))
        if callback == "weakref"
        else None
    )
    del held, kept


@interrupt_heard
@pytest.mark.parametrize(
    ("callback", "number"),
    [
        ("del", signal.SIGTERM),
        ("weakref", signal.SIGHUP),
        ("gc", signal.SIGALRM),
        ("del", signal.SIGINT),
    ],
)
def test_a_stop_that_python_drops_in_a_callback_still_ends_the_run(
    callback: str, number: signal.Signals
) -> None:
    raised = KeyboardInterrupt if number == signal.SIGINT else SystemExit
    with pytest.raises(raised) as stop, hook_work.stops_exit():
        stop_in(callback, number)
        time.sleep(5)
    if raised is SystemExit:
        assert stop.value.args == (128 + number,)


def test_a_dropped_stop_gives_back_the_deadline_and_ends_even_at_the_last_line() -> (
    None
):
    """The test runner's own alarm deadline and hook for dropped errors come back."""

    def deadline_passed(_number: int, _frame: object) -> None:
        raise AssertionError("deadline passed")

    earlier = signal.signal(signal.SIGALRM, deadline_passed)
    runner = signal.setitimer(signal.ITIMER_REAL, 600)
    dropped = sys.unraisablehook
    try:
        with pytest.raises(SystemExit), hook_work.stops_exit():
            stop_in("del", signal.SIGTERM)
        left, _ = signal.getitimer(signal.ITIMER_REAL)
        assert signal.getsignal(signal.SIGALRM) is deadline_passed
        assert sys.unraisablehook is dropped
    finally:
        signal.setitimer(signal.ITIMER_REAL, *runner)
        signal.signal(signal.SIGALRM, earlier)
    assert 500 < left <= 600


@interrupt_heard
@pytest.mark.parametrize("number", [signal.SIGTERM, signal.SIGINT])
def test_a_stop_during_the_cleanup_ends_the_run_after_the_folder_is_removed(
    number: signal.Signals, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(tempfile, "tempdir", str(tmp_path))
    remove = shutil.rmtree

    def stop_then_remove(path: Path, ignore_errors: bool) -> None:
        signal.raise_signal(number)
        remove(path, ignore_errors=ignore_errors)

    raised = KeyboardInterrupt if number == signal.SIGINT else SystemExit
    with (
        pytest.raises(raised),
        hook_work.stops_exit(),
        hook_work.scratch_folder(),
    ):
        monkeypatch.setattr(shutil, "rmtree", stop_then_remove)
    monkeypatch.undo()
    assert list(tmp_path.iterdir()) == []


@interrupt_heard
@pytest.mark.parametrize(
    ("first", "second"),
    [
        (signal.SIGTERM, signal.SIGHUP),
        (signal.SIGHUP, signal.SIGTERM),
        (signal.SIGINT, signal.SIGTERM),
        (signal.SIGTERM, signal.SIGINT),
        (signal.SIGINT, signal.SIGINT),
    ],
)
def test_a_second_stop_while_the_run_ends_does_not_keep_the_hook_alive(
    first: signal.Signals, second: signal.Signals, monkeypatch: pytest.MonkeyPatch
) -> None:
    kill = subprocess.Popen.kill
    hooks: list[subprocess.Popen[str]] = []

    def stop_again(hook: subprocess.Popen[str]) -> None:
        hooks.append(hook)
        signal.raise_signal(second)
        kill(hook)

    monkeypatch.setattr(subprocess.Popen, "kill", stop_again)
    alarm = threading.Timer(1, signal.pthread_kill, (threading.get_ident(), first))
    raised = KeyboardInterrupt if first == signal.SIGINT else SystemExit
    began = time.monotonic()
    with pytest.raises(raised) as stop, hook_work.stops_exit():
        alarm.start()
        hook_work.run_hook(["sleep", "8"], Path.cwd(), "", dict(os.environ))
    assert time.monotonic() - began < 6
    assert [hook.wait(timeout=5) for hook in hooks] == [-signal.SIGKILL]
    if raised is SystemExit:
        assert stop.value.args == (128 + first,)


def test_a_stop_that_got_through_ends_a_cleanup_with_a_waiting_repeat() -> None:
    """The repeat that a dropped stop asked for does not cut the cleanup after a second stop."""
    cleaned = False
    with pytest.raises(SystemExit), hook_work.stops_exit():
        try:
            stop_in("del", signal.SIGTERM)
            signal.raise_signal(signal.SIGHUP)
        finally:
            time.sleep(0.3)
            cleaned = True
    assert cleaned


def test_a_stop_in_the_cleanup_counts_after_an_ignored_interrupt() -> None:
    """A shell starts a background job with the interrupt ignored."""
    earlier = signal.signal(signal.SIGINT, signal.SIG_IGN)
    try:
        with (
            pytest.raises(SystemExit) as stop,
            hook_work.stops_exit(),
            hook_work.stops_wait(),
        ):
            signal.raise_signal(signal.SIGINT)
            signal.raise_signal(signal.SIGTERM)
        assert signal.getsignal(signal.SIGINT) is signal.SIG_IGN
    finally:
        signal.signal(signal.SIGINT, earlier)
    assert stop.value.args == (128 + signal.SIGTERM,)
