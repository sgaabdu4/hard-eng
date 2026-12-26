"""Lets coverage finish its file when a process is told to end at the same moment, as each worker of a pool is.

Python loses a signal with a handler that comes just before the process starts to wait for a lock. Coverage sets
such a handler, so a worker that is told to end is told again while the one who waits for its end still waits."""

from __future__ import annotations

import os
import signal
import threading
from multiprocessing.popen_fork import Popen
from weakref import WeakSet

from coverage import Coverage

PLAIN = Coverage.save
PLAIN_TERMINATE = Popen.terminate
PLAIN_WAIT = Popen.wait
# A worker of the project can need some seconds to clean up, and a second signal would break that.
AGAIN_SECONDS = 20
TOLD_TO_END: WeakSet[Popen] = WeakSet()


def save(self):
    if threading.current_thread() is not threading.main_thread():
        PLAIN(self)
        return
    late = []
    before = signal.signal(signal.SIGTERM, lambda *_: late.append(True))
    try:
        PLAIN(self)
    finally:
        signal.signal(signal.SIGTERM, before or signal.SIG_DFL)
    if late:
        os.kill(os.getpid(), signal.SIGTERM)


Coverage.save = save


def terminate(process: Popen) -> None:
    TOLD_TO_END.add(process)
    PLAIN_TERMINATE(process)


def wait(process: Popen, timeout: float | None = None) -> int | None:
    if timeout is not None or process not in TOLD_TO_END:
        return PLAIN_WAIT(process, timeout)
    while (code := PLAIN_WAIT(process, AGAIN_SECONDS)) is None:
        PLAIN_TERMINATE(process)
    return code


for name, instead in {"terminate": terminate, "wait": wait}.items():
    setattr(Popen, name, instead)
