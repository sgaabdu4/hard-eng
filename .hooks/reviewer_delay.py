"""The failure record of reviewers and the order that it gives: one owner for `challenge` and `look`, which import it and never each other's order code."""

import json
import shutil
import time
from pathlib import Path

from models import RoleConfig, reviewer_setup, role_config, trusted_base_ref

DELAY_FILE = "reviewer-delays.json"
DELAY_SECONDS = {"quota": 600, "auth": 600, "connection": 120, "timeout": 300}
FAILURE_WORDS = (
    ("quota", ("usage limit", "quota", "rate limit", "limit reached")),
    (
        "auth",
        ("not signed in", "not logged in", "unauthorized", "authentication", "log in"),
    ),
    ("connection", ("connection", "network", "unreachable", "could not resolve")),
)


def failure_kind(outcome: str, reviewer: str) -> str | None:
    """The kind of a confirmed quota, sign-in, connection or timeout failure; any other failure delays nothing."""
    text = outcome.lower()
    if text.startswith(f"not done: {reviewer} timed out"):
        return "timeout"
    if not text.startswith(f"not done: {reviewer} exited "):
        return None
    return next(
        (kind for kind, words in FAILURE_WORDS if any(word in text for word in words)),
        None,
    )


def program_identity(reviewer: str) -> str | None:
    found = shutil.which(reviewer)
    if found is None:
        return None
    program = Path(found).resolve()
    status = program.stat()
    return f"{program}:{status.st_size}:{status.st_mtime_ns}"


def delay_path(common: Path) -> Path:
    return common / "hard-eng" / DELAY_FILE


def note_reviewer_failure(
    common: Path, root: Path, reviewer: str, outcome: str
) -> None:
    """Record a confirmed failure of a reviewer for a short time; the record only moves the reviewer later in the order and never grants a review."""
    kind = failure_kind(outcome, reviewer)
    program = program_identity(reviewer)
    if kind is None or program is None:
        return
    profile = role_config(
        reviewer, "reasoning", root, trusted_ref=trusted_base_ref(root)
    )
    path = delay_path(common)
    try:
        saved = json.loads(path.read_text()) if path.is_file() else {}
        saved = saved if isinstance(saved, dict) else {}
        saved[reviewer] = {
            "kind": kind,
            "time": time.time(),
            "program": program,
            "profile": dict(profile),
        }
        path.parent.mkdir(parents=True, exist_ok=True)
        temporary = path.with_name(f"{DELAY_FILE}.tmp")
        temporary.write_text(json.dumps(saved))
        temporary.replace(path)
    except (OSError, ValueError):
        return


def delayed_reviewers(
    common: Path, names: tuple[str, ...], profiles: dict[str, RoleConfig]
) -> set[str]:
    """The reviewers that a live record still delays: same failure window, same program and same profile."""
    try:
        saved = json.loads(delay_path(common).read_text())
    except (OSError, ValueError):
        return set()
    if not isinstance(saved, dict):
        return set()
    now = time.time()
    delayed = set()
    for name in names:
        held = saved.get(name)
        if not isinstance(held, dict) or held.get("kind") not in DELAY_SECONDS:
            continue
        age = now - held["time"] if isinstance(held.get("time"), float) else -1
        if (
            0 <= age <= DELAY_SECONDS[held["kind"]]
            and held.get("program") == program_identity(name)
            and held.get("profile") == profiles[name]
        ):
            delayed.add(name)
    return delayed


def ordered_reviewers(
    host: str, root: Path | None = None, common: Path | None = None
) -> tuple[str, ...]:
    """The challenge order of a host with the reviewers that a live failure record delays moved after the rest; a delayed reviewer is still tried when the others fail."""
    order, profiles = reviewer_setup(host, root, trusted_ref=trusted_base_ref(root))
    if root is None or common is None:
        return order
    delayed = delayed_reviewers(common, order, profiles)
    return (
        *(name for name in order if name not in delayed),
        *(name for name in order if name in delayed),
    )
