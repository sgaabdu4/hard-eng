"""The Stop summary of a failed check names every failing gate and shows the start of each one's output."""

import failed_gates

LOG = (
    "FAIL lint (exit 1; elapsed 1.0s; limit 600s per command) @ .\n"
    "FAIL types (exit 1; elapsed 2.0s; limit 600s per command) @ .\n"
    "FAIL dead-code (exit 1; elapsed 3.0s; limit 600s per command) @ .\n"
    "OUTPUT ./lint\nlint line 1\nlint line 2\n"
    "OUTPUT ./types\n"
    + "".join(f"types line {number}\n" for number in range(1, 9))
    + "OUTPUT ./dead-code\n\ndead line 1\n"
    + "Hard Eng: verification failed in ./lint, ./types, ./dead-code; the next stage is blocked.\n"
)


def test_the_stop_summary_lists_the_first_lines_of_every_failing_gate() -> None:
    shown = failed_gates.failure_summary(LOG)
    assert shown.startswith("Failed gates: lint, types, dead-code\nlint line 1\n")
    other = shown.partition("lint line 2\n")[2]
    assert other == (
        "First lines of the other failing gates; run the check again for all:\n"
        "types:\n  types line 1\n  types line 2\n  types line 3\n  types line 4\n"
        "  types line 5\n"
        "dead-code:\n  dead line 1\n"
    )
