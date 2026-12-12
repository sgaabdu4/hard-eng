"""The delivered stage's wait for base-branch checks, for GitHub and GitLab."""

from __future__ import annotations

import time
from collections.abc import Callable

from shipping import PendingCheck

CHECK_POLL_SECONDS = 15


def wait_for_delivered_checks(limit: float, check: Callable[[], None]) -> None:
    """Poll delivered base-branch checks until they pass or ci_seconds expires."""
    deadline = time.monotonic() + limit
    while True:
        try:
            return check()
        except PendingCheck as pending:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise PendingCheck(
                    f"{pending}; the time limit of {limit:g} seconds "
                    "(shipping ci_seconds) ended first"
                ) from pending
        time.sleep(min(CHECK_POLL_SECONDS, remaining))
