"""The capture test asks whether a capture leaves a thread behind; an unrelated thread that ends must not fail it, and a gate sampler must not outlive the test that started it."""

import os
import threading
from contextlib import suppress

import conftest
from gate_memory import SAMPLER
from test_capture_freshness import capture_threads


def test_a_count_of_threads_cannot_tell_a_leak_from_an_unrelated_thread_that_ends() -> (
    None
):
    stop = threading.Event()
    decoy = threading.Thread(target=stop.wait, name="decoy")
    decoy.start()
    before = capture_threads()
    stop.set()
    decoy.join()
    assert capture_threads() == before


def test_the_sampler_thread_of_a_gate_ends_with_the_test_that_started_it() -> None:
    run = conftest.pytest_runtest_protocol()
    next(run)
    SAMPLER.watch(os.getpid(), "a gate")
    SAMPLER.unwatch(os.getpid())
    with suppress(StopIteration):
        run.send(None)
    assert SAMPLER.thread is None
