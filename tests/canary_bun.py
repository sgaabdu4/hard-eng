"""Run the common Bun test patterns of installed projects with the pinned Bun; the public Canary runs this file."""

import os
import subprocess
import sys
from pathlib import Path

TESTS = Path(__file__).resolve().parent
sys.path.insert(0, str(TESTS.parent / ".hooks"))
FIXTURE = TESTS / "fixtures/bun_patterns"


def check(bun: str, fixture: Path, pin: str) -> tuple[int, str]:
    """The exit code and the printed text of one run of the fixture with `bun`, which must be the pinned version."""
    try:
        asked = subprocess.run(
            [bun, "--version"], capture_output=True, text=True, timeout=60, check=False
        )
    except OSError as error:
        return 1, f"FAIL Bun patterns: Bun {pin} did not start: {error.strerror}"
    found = asked.stdout.strip()
    if found != pin:
        return 1, f"FAIL Bun patterns: Bun {found} is on PATH, the pin is {pin}"
    done = subprocess.run(
        [bun, "test"],
        cwd=fixture,
        env={**os.environ, "CI": "true"},
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
    )
    if done.returncode == 0:
        return 0, (
            f"PASS Bun patterns: Bun {pin} runs the hoisted module mock, "
            "fake timers and snapshot"
        )
    printed = done.stdout + done.stderr
    failed = [
        line.removeprefix("(fail) ").rsplit(" [", 1)[0]
        for line in printed.splitlines()
        if line.startswith("(fail) ")
    ]
    reason = "; ".join(failed) or f"bun test exited {done.returncode}"
    return 1, f"{printed.rstrip()}\nFAIL Bun patterns: with Bun {pin}: {reason}"


def main() -> int:
    from tool_setup import TOOL_VERSIONS

    code, text = check("bun", FIXTURE, TOOL_VERSIONS["bun"])
    print(text)
    return code


if __name__ == "__main__":
    sys.exit(main())
