"""Lets coverage finish its file when a process is told to end at the same moment, as each worker of a pool is."""

import os
import signal
import threading

from coverage import Coverage

PLAIN = Coverage.save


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
