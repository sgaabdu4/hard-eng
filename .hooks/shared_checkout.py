"""#1135: two agent sessions in one checkout. The later one is warned at start; the earlier one's Stop names the new untracked files that came after the later one started, and does not check them."""

import json
from pathlib import Path

START_WARNING = (
    "Another agent session used this checkout in the last 30 minutes. "
    "A delegated session works in its own worktree; write no files here."
)


def _started(state: Path) -> float:
    try:
        saved = json.loads(state.read_text())
    except (OSError, ValueError):
        return 0.0
    started = saved.get("started") if isinstance(saved, dict) else None
    return float(started) if isinstance(started, int | float) else 0.0


def later_files(
    state: Path, siblings: list[str], names: list[str], new: set[str]
) -> set[str]:
    """The changed names that are new untracked files, when a live sibling started after this session."""
    started = _started(state)
    if not any(_started(Path(sibling)) > started for sibling in siblings):
        return set()
    return {name for name in names if name in new}


def later_note(names: set[str]) -> str:
    listed = ", ".join(sorted(names)[:10])
    more = f" and {len(names) - 10} more" if len(names) > 10 else ""
    return (
        f"Hard Eng: not checked here: {listed}{more}. They are new untracked files "
        "from after a later agent session started in this checkout; that session checks them."
    )
