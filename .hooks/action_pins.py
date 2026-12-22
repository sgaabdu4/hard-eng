"""The form of a pinned action and the files of Hard Eng that hold one; no hook loads this."""

import re
from pathlib import Path

ACTION_PIN_FILES = (
    ".github/hard-eng.yml",
    ".github/workflows/canary.yml",
    ".github/workflows/hard-eng.yml",
    ".github/workflows/pr-text.yml",
    ".github/workflows/tool-pins.yml",
    ".hooks/local_stack_setup.py",
    ".hooks/nightly_e2e_workflow.py",
    ".hooks/shards.py",
)
ACTION_PIN = re.compile(
    r'(?m)^(?:[ \t]*(?:- )?uses: |[A-Z_]+ = ")([\w.-]+/[\w.-]+)(?:/[\w./-]+)?'
    r'@[0-9a-f]{40} # v(\d+\.\d+\.\d+)"?$'
)
ARTIFACT_PIN = re.compile(
    r"(actions/(?:up|down)load-artifact)@[0-9a-f]{40} # v\d+\.\d+\.\d+"
)


def action_pins(root: Path) -> list[tuple[str, str]]:
    """Each action and version that a file of the closed list pins."""
    texts = [(root / name).read_text() for name in ACTION_PIN_FILES]
    return sorted({pin for text in texts for pin in ACTION_PIN.findall(text)})


def without_artifact_pins(text: str) -> str:
    return ARTIFACT_PIN.sub(r"\1", text)
