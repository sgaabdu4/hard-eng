"""Check output that gates running at the same time write: each thread's text waits for its newline, so no line joins another."""

import io
import sys
import threading
from collections.abc import Iterator
from contextlib import contextmanager
from typing import TextIO, override


class WholeLines(io.TextIOBase):
    """A stream that writes whole lines only: `print` writes a text and its newline apart, so threads that print at once would join their lines."""

    def __init__(self, target: TextIO) -> None:
        super().__init__()
        self.target = target
        self.lock = threading.Lock()
        self.held: dict[int, str] = {}

    @override
    def write(self, s: str, /) -> int:
        thread = threading.get_ident()
        with self.lock:
            text = self.held.pop(thread, "") + s
            cut = text.rfind("\n") + 1
            if cut < len(text):
                self.held[thread] = text[cut:]
            if cut:
                self.target.write(text[:cut])
        return len(s)

    @override
    def flush(self) -> None:
        with self.lock:
            self.target.flush()

    @override
    def isatty(self) -> bool:
        return self.target.isatty()

    @override
    def fileno(self) -> int:
        return self.target.fileno()

    @property
    @override
    def encoding(self) -> str:
        return self.target.encoding


@contextmanager
def whole_lines() -> Iterator[None]:
    """Stdout writes whole lines while the block runs; text left with no newline is written with one when it ends."""
    target = sys.stdout
    writer = WholeLines(target)
    sys.stdout = writer
    try:
        yield
    finally:
        sys.stdout = target
        target.write("".join(f"{text}\n" for text in writer.held.values()))
        target.flush()
