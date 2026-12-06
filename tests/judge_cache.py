"""Calibration controls that a judge graded as expected, kept by the hash of the full prompt, the expected grade and the judge."""

import hashlib
import json
from pathlib import Path
from typing import NamedTuple


class Calibrated(NamedTuple):
    folder: Path
    judge: tuple[str, str, str]

    def key(self, prompt: str, expected: bool) -> str:
        text = json.dumps([prompt, expected, *self.judge])
        return hashlib.sha256(text.encode()).hexdigest()

    def held(self, prompt: str, expected: bool) -> bool:
        return (self.folder / self.key(prompt, expected)).is_file()

    def keep(self, prompt: str, expected: bool) -> None:
        self.folder.mkdir(parents=True, exist_ok=True)
        (self.folder / self.key(prompt, expected)).write_text("graded as expected\n")
