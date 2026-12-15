"""Threads that a test or a capture leaves running."""

import threading
from collections.abc import Callable

HANDLERS = "process_request_thread"


def live_threads() -> set[threading.Thread]:
    """The threads now alive, except the page server's request handlers, which the shared browser's open connections keep alive."""
    return {thread for thread in threading.enumerate() if HANDLERS not in thread.name}


def threads_left_by(run: Callable[[], object]) -> list[str]:
    """The names of the threads that `run` started and left alive."""
    before = live_threads()
    run()
    return sorted(thread.name for thread in live_threads() - before)


def end_sampler() -> None:
    """A gate that ran in the test leaves the memory sampler thread for up to a second after its last gate; wait for it, so no later test sees it end."""
    from gate_memory import SAMPLER

    with SAMPLER.lock:
        thread = SAMPLER.thread
    if thread is not None:
        thread.join(timeout=5)
