"""Tells pytest where the package of the add-on lies, as `run.py` does for its own start."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "scripts"))
