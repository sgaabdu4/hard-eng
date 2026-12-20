"""Why a reviewer run failed: its kind of failure, and a stop for a reviewer that printed a quota error and then went quiet."""

import time

FAILURE_WORDS = (
    ("quota", ("usage limit", "quota", "rate limit", "limit reached")),
    (
        "auth",
        ("not signed in", "not logged in", "unauthorized", "authentication", "log in"),
    ),
    ("connection", ("connection", "network", "unreachable", "could not resolve")),
)
QUIET_SECONDS = 60
WATCH_SECONDS = 5
QUOTA_WORDS = FAILURE_WORDS[0][1]


def failure_kind(outcome: str, reviewer: str) -> str | None:
    """The kind of a confirmed quota, sign-in, connection or timeout failure; any other failure delays nothing."""
    text = outcome.lower()
    if text.startswith(f"not done: {reviewer} timed out"):
        return "timeout"
    if text == f"not done: {reviewer} opened no pictures":
        return "no pictures"
    if not text.startswith(f"not done: {reviewer} exited "):
        return None
    return next(
        (kind for kind, words in FAILURE_WORDS if any(word in text for word in words)),
        None,
    )


class QuietQuota:
    """Stops a reviewer whose last error line is a quota error and which has printed nothing for `QUIET_SECONDS` since. A quota word in echoed prompt or file text, or in a line that more output followed, never stops it."""

    def __init__(self) -> None:
        self.size, self.since, self.line, self.stopped = -1, 0.0, "", False

    def reason(self) -> str:
        if not self.stopped:
            return ""
        return f"{self.line} (no output for {QUIET_SECONDS}s after it)"

    def __call__(self, out: str, err: str) -> bool:
        now, size = time.monotonic(), len(out) + len(err)
        if size != self.size:
            self.size, self.since = size, now
            last = (err.rstrip().splitlines() or [""])[-1].strip()
            error = last.lower().startswith("error") and any(
                word in last.lower() for word in QUOTA_WORDS
            )
            self.line = last if error else ""
            return False
        self.stopped = bool(self.line) and now - self.since >= QUIET_SECONDS
        return self.stopped
