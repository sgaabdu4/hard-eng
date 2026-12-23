"""Which open or merged pull request already carries a Hard Eng update, so that no work waits for an update that waits for it."""

from __future__ import annotations

import subprocess
from typing import TYPE_CHECKING

from update_runner import (
    UPDATE_BRANCH,
    fetch_base,
    update_base,
    update_running,
)

if TYPE_CHECKING:
    from pathlib import Path

NO_ANSWER = (OSError, ValueError, TypeError, KeyError, subprocess.SubprocessError)
OPEN_STATES = {"pending": "its checks still run", "passing": "its checks passed"}


def carried_note(root: Path, before: str, newest: str | None, task: str) -> str | None:
    """Why the PR/MR at `task` may ship with the installed release although `before` came first; None when nothing open brings that release, or a later one up to `newest`, to the update base."""
    from update_notices import base_first_note

    if note := base_first_note(root, before, task):
        return note
    if update_running(root):
        return None
    releases = {before, newest or before}
    try:
        return _open_update(root, update_base(root), task, releases)
    except NO_ANSWER:
        return None


def _open_update(root: Path, base: str, task: str, releases: set[str]) -> str | None:
    """The note for a verified update PR/MR with no failed check."""
    from forge import detect_forge
    from update_notices import (
        _github_blocked_pr,
        _verified_update_tree,
        after_merge_steps,
    )

    tip = fetch_base(root, base)
    if detect_forge(root) == "gitlab":
        from gitlab_tools import gitlab_blocked_mr, gitlab_mr_check_state

        if (found := gitlab_blocked_mr(root, task, base, UPDATE_BRANCH)) is None:
            return None
        url, head, mr = found
        verified = _verified_update_tree(root, tip, head, True)
        if verified is None or verified[1] not in releases:
            return None
        state = gitlab_mr_check_state(root, mr, verified[2])
    else:
        if (pull := _github_blocked_pr(root, task, base)) is None:
            return None
        url, repository, head = pull
        verified = _verified_update_tree(root, tip, head, False)
        if verified is None or verified[1] not in releases:
            return None
        state = _github_state(root, repository, url, head, verified[2])
    if state not in OPEN_STATES:
        return None
    return (
        f"Hard Eng: newer verified revision {verified[1]} came before this PR opened. "
        f"The verified update {url} brings it to origin/{base} and {OPEN_STATES[state]}, "
        f"so this PR ships with the installed revision. {after_merge_steps(base)}"
    )


def _github_state(
    root: Path, repository: str, url: str, head: str, required: list[str]
) -> str:
    """The check state of the open PR at `url` on `head`; empty when it moved or closed since."""
    import json

    from shipping import gh
    from update_pr import check_state

    fields = "state,headRefOid,statusCheckRollup"
    pull = json.loads(gh(root, "pr", "view", url, "-R", repository, "--json", fields))
    if (
        not isinstance(pull, dict)
        or pull.get("state") != "OPEN"
        or str(pull.get("headRefOid")).lower() != head
    ):
        return ""
    return check_state(pull, required)
