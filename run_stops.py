"""How a measuring tool of this repository ends when a signal stops it: through its exit path, with its cleanup done."""

import contextlib
import signal
import subprocess
import sys
import time
from collections.abc import Generator
from pathlib import Path

# Long enough for the callback that dropped a stop to end.
ASK_AGAIN_SECONDS = 0.05


class Stopped(SystemExit):
    """The exit that a stop signal asks for."""


def stop_signals() -> list[signal.Signals]:
    """The signals that ask for an end; an interrupt that the shell ignores or a caller handles stays as it is."""
    asks = [signal.SIGTERM, signal.SIGHUP, signal.SIGALRM]
    if signal.getsignal(signal.SIGINT) is signal.default_int_handler:
        asks.append(signal.SIGINT)
    return asks


@contextlib.contextmanager
def stops_exit() -> Generator[None]:
    """A timeout, a hang-up or a kill that the process can catch ends the run through its exit path; the caller's handlers and deadline come back after. Python drops an exception that leaves a `__del__` or a callback, so such a stop is raised again until it gets through. After that one, a further stop changes nothing: the run is ending."""
    asked: list[int] = []
    dropped: list[BaseException] = []
    deadline: list[tuple[float, float, float]] = []
    report = sys.unraisablehook

    def stop(number: int, _frame: object) -> None:
        if dropped:
            raise dropped.pop()
        if asked:
            return
        asked.append(number)
        raise KeyboardInterrupt if number == signal.SIGINT else Stopped(128 + number)

    def keep(unraisable: "sys.UnraisableHookArgs") -> None:
        lost = unraisable.exc_value
        if not isinstance(lost, Stopped | KeyboardInterrupt):
            report(unraisable)
            return
        dropped[:] = dropped or [lost]
        outer = signal.setitimer(signal.ITIMER_REAL, ASK_AGAIN_SECONDS)
        if not deadline:
            deadline.append((*outer, time.monotonic()))

    held = {number: signal.signal(number, stop) for number in stop_signals()}
    sys.unraisablehook = keep
    try:
        yield
    finally:
        for left, again, armed in deadline:
            rest = left and max(left - (time.monotonic() - armed), 0.001)
            signal.setitimer(signal.ITIMER_REAL, rest, again)
        sys.unraisablehook = report
        for number, handler in held.items():
            signal.signal(number, handler)
    if dropped:
        raise dropped.pop()


@contextlib.contextmanager
def stops_wait() -> Generator[None]:
    """A cleanup ends first; a stop that arrives meanwhile ends the run after it."""
    asked: list[int] = []
    held = {
        number: signal.signal(number, lambda number, _frame: asked.append(number))
        for number in (signal.SIGTERM, signal.SIGHUP, signal.SIGALRM, signal.SIGINT)
    }
    try:
        yield
    finally:
        for number, handler in held.items():
            signal.signal(number, handler)
        for number in asked:
            signal.raise_signal(number)


# A signal that lands just before a wait does not break it, so the wait for a hook ends by itself.
WAKE_SECONDS = 1.0


def run_hook(
    command: list[str], cwd: Path, data: str, env: dict[str, str]
) -> subprocess.CompletedProcess[str]:
    """A hook run with `data` on standard input; a stop that was asked for ends the wait and kills the hook."""
    pipe = subprocess.PIPE
    with subprocess.Popen(
        command,
        cwd=cwd,
        stdin=pipe,
        stdout=pipe,
        stderr=pipe,
        text=True,
        env=env,
    ) as hook:
        try:
            unsent: str | None = data
            while True:
                try:
                    said = hook.communicate(unsent, timeout=WAKE_SECONDS)
                    break
                except subprocess.TimeoutExpired:
                    unsent = None
        finally:
            hook.kill()
    return subprocess.CompletedProcess(command, hook.returncode, *said)
