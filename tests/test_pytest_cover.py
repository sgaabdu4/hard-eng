"""How the helper that measures the tests of a Python project ends a worker process."""

import importlib.util
import multiprocessing
import signal
import time
from collections.abc import Iterator
from contextlib import contextmanager
from multiprocessing.connection import Connection
from multiprocessing.context import ForkProcess
from multiprocessing.popen_fork import Popen
from pathlib import Path
from unittest.mock import patch

HELPER = Path(__file__).parent.parent / "src/languages/pytest_cover.py"


def lose_the_first_signal(ready: Connection) -> None:
    signal.signal(signal.SIGTERM, lambda *_: signal.signal(signal.SIGTERM, signal.SIG_DFL))
    ready.send("ready")
    while True:
        time.sleep(0.01)


@contextmanager
def loaded_helper() -> Iterator[None]:
    spec = importlib.util.spec_from_file_location("helper_of_the_cover", HELPER)
    assert spec is not None
    assert spec.loader is not None
    helper = importlib.util.module_from_spec(spec)
    with patch.multiple(Popen, terminate=Popen.terminate, wait=Popen.wait):
        spec.loader.exec_module(helper)
        with patch.object(helper, "AGAIN_SECONDS", 0.1):
            yield
    helper.Coverage.save = helper.PLAIN


@contextmanager
def told_to_end() -> Iterator[ForkProcess]:
    fork = multiprocessing.get_context("fork")
    here, there = fork.Pipe()
    worker = fork.Process(target=lose_the_first_signal, args=(there,))
    worker.start()
    try:
        here.recv()
        worker.terminate()
        yield worker
    finally:
        worker.kill()


def test_a_worker_that_lost_the_first_signal_is_told_again() -> None:
    with loaded_helper(), told_to_end() as worker:
        worker.join()
        assert worker.exitcode == -signal.SIGTERM


def test_a_wait_with_a_limit_tells_nobody_again() -> None:
    with loaded_helper(), told_to_end() as worker:
        worker.join(0.5)
        assert worker.is_alive()
