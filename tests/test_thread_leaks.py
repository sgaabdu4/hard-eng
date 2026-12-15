"""The capture test asks whether a capture leaves a thread behind; an unrelated thread that ends must not fail it, and a gate sampler must not outlive the test that started it."""

import os
import threading
from contextlib import suppress

import conftest
import pytest
from gate_memory import SAMPLER
from thread_leaks import HANDLERS, threads_left_by


def held_thread(name: str) -> tuple[threading.Thread, threading.Event]:
    stop = threading.Event()
    thread = threading.Thread(target=stop.wait, name=name)
    thread.start()
    return thread, stop


def test_an_unrelated_thread_that_ends_during_the_run_is_not_a_leak() -> None:
    decoy, stop = held_thread("decoy")

    def run() -> None:
        stop.set()
        decoy.join()

    assert threads_left_by(run) == []


def test_a_thread_that_the_run_starts_is_a_leak_even_when_another_thread_ends() -> None:
    decoy, stop = held_thread("decoy")
    leaks: list[tuple[threading.Thread, threading.Event]] = []

    def run() -> None:
        leaks.append(held_thread("leak"))
        stop.set()
        decoy.join()

    try:
        assert threads_left_by(run) == ["leak"]
    finally:
        leaks[0][1].set()
        leaks[0][0].join()


def test_a_request_handler_that_the_run_starts_is_not_a_leak() -> None:
    handlers: list[tuple[threading.Thread, threading.Event]] = []

    def run() -> None:
        handlers.append(held_thread(f"Thread-1 ({HANDLERS})"))

    try:
        assert threads_left_by(run) == []
    finally:
        handlers[0][1].set()
        handlers[0][0].join()


def test_the_sampler_thread_of_a_gate_ends_with_the_test_that_started_it(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    sampling = threading.Event()
    release = threading.Event()

    def sample(_watched: dict[int, str]) -> None:
        sampling.set()
        release.wait(5)

    monkeypatch.setattr(SAMPLER, "sample", sample)
    run = conftest.pytest_runtest_protocol()
    next(run)
    SAMPLER.watch(os.getpid(), "a gate")
    thread = SAMPLER.thread
    assert thread is not None
    assert sampling.wait(5)
    SAMPLER.unwatch(os.getpid())
    real_join = thread.join

    def join(timeout: float | None = None) -> None:
        release.set()
        real_join(timeout)

    monkeypatch.setattr(thread, "join", join)
    try:
        with suppress(StopIteration):
            run.send(None)
        assert not thread.is_alive()
    finally:
        release.set()
