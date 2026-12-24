"""A machine with a closed network can ask for a `challenge` review: only a registry that refuses the machine with HTTP 403 does not stop the request."""

from pathlib import Path

import challenge_host
import pytest
from conftest import commit, git
from project_files import PROBLEMS_HEADER
from run_recap import BLOCK

DENIED = "FAIL source-freshness: Registry unreachable: HTTP Error 403: Forbidden; elapsed 0.4s"
REFUSED = (
    "FAIL freshness: Registry unreachable: HTTP Error 403: Forbidden; elapsed 0.4s"
)
TIMEOUT = "FAIL freshness: Registry unreachable: <urlopen error timed out>; elapsed 9s"
LIMIT = "FAIL freshness: Registry unreachable: HTTP Error 403: rate limit exceeded; elapsed 1s"
BUSY = "FAIL freshness: Registry unreachable: HTTP Error 503: Unavailable; elapsed 1s"
UNREAD = "FAIL freshness: git output is unreadable: ValueError('unreadable line'); elapsed 1s"
STALE = "FAIL freshness: left-pad 1.0.0 \u2192 1.1.0. Run `bun update`"
LINT = "FAIL lint (exit 1; elapsed 0.1s) @ ."
SOURCE = "gate failed: ./source-freshness"
FRESH = "gate failed: ./freshness"


@pytest.mark.parametrize(
    ("lines", "listed", "goes_on"),
    [
        ([DENIED], [SOURCE], True),
        ([DENIED, REFUSED], [SOURCE, FRESH], True),
        ([TIMEOUT], [FRESH], False),
        ([LIMIT], [FRESH], False),
        ([REFUSED], [FRESH, "plan fault: PLAN.md: no file tests/freshness"], False),
        ([BUSY], [FRESH], False),
        ([UNREAD], [FRESH], False),
        ([f"  {DENIED}", LINT], ["gate failed: ./lint"], False),
        ([DENIED, STALE], [SOURCE, FRESH], False),
        ([DENIED, LINT], [SOURCE, "gate failed: ./lint"], False),
        ([DENIED], [SOURCE, "gate failed: ./lint"], False),
        ([DENIED], [SOURCE, "plan fault: PLAN.md: no test"], False),
        ([DENIED], [], False),
        (
            [LINT, DENIED.replace("source-freshness", "lint")],
            ["gate failed: ./lint"],
            False,
        ),
        ([], [], False),
    ],
)
def test_only_a_refused_registry_does_not_stop_the_request(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    lines: list[str],
    listed: list[str],
    goes_on: bool,
) -> None:
    items = [f"  {item}" for item in listed]
    recap = [f"{BLOCK} ({len(items)}):", *items] if items else []
    note = [PROBLEMS_HEADER, "  1 [blocked] the network refuses a registry"]
    shown = "\n".join([*lines, *recap, "Hard Eng: verification failed", *note])
    (repository / ".hooks").mkdir(exist_ok=True)
    (repository / ".hooks/hard-eng.py").write_text(f"print({shown!r})\nexit(1)\n")
    commit(repository, "check")
    head = git(repository, "rev-parse", "HEAD")
    assert challenge_host.code_gates(repository, head) is goes_on
    said = capsys.readouterr().out
    assert ("Not checked on this machine" in said) is goes_on
    assert ("Rerun: " in said) is not goes_on
