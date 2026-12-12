"""The Stop summary of a failed check names every failing gate and shows the start of each one's output."""

import failed_gates

LOG = (
    "OUTPUT ./lint\nlint line 1\nlint line 2\n"
    "FAIL lint (exit 1; elapsed 1.0s; limit 600s per command) @ .\n"
    "OUTPUT ./types\n"
    + "".join(f"types line {number}\n" for number in range(1, 9))
    + "FAIL types (exit 1; elapsed 2.0s; limit 600s per command) @ .\n"
    "OUTPUT ./dead-code\n\ndead line 1\nHard Eng: dead line 2\n"
    "FAIL dead-code (exit 1; elapsed 3.0s; limit 600s per command) @ .\n"
    "Hard Eng: verification failed in ./lint, ./types, ./dead-code; the next stage is blocked.\n"
)


def test_the_stop_summary_lists_the_first_lines_of_every_failing_gate() -> None:
    shown = failed_gates.failure_summary(LOG)
    assert shown.startswith("Failed gates: lint, types, dead-code\nlint line 1\n")
    other = shown.partition("lint line 2\n")[2]
    assert other == (
        "First lines of the other failing gates; run the check again for all:\n"
        "types:\n  types line 1\n  types line 2\n  types line 3\n  types line 4\n"
        "  types line 5\n"
        "dead-code:\n  dead line 1\n  Hard Eng: dead line 2\n"
    )


def test_each_other_failing_gate_shows_its_own_reason() -> None:
    log = (
        "OUTPUT ./lint-tests\nall good\n"
        "PASS lint-tests (exit 0; elapsed 0.1s; limit 600s per command) @ .\n"
        "OUTPUT ./lint\nlint bad\n"
        "FAIL lint (exit 1; elapsed 1.0s; limit 600s per command) @ .\n"
        "OUTPUT ./tsc\n"
        "FAIL tsc: tsconfig omits src/new.ts; elapsed 0.1s; limit 600s per command @ .\n"
        "OUTPUT ./types\ntypes clean\n"
        "PASS types (exit 0; elapsed 2.0s; limit 600s per command) @ .\n"
        "FAIL types @ .: 2 recorded lines are fixed; run `adopt`\n"
    )
    shown = failed_gates.failure_summary(log)
    assert shown.startswith("Failed gates: lint, tsc, types\nlint bad\n")
    assert "all good" not in shown
    assert "tsc:\n  FAIL tsc: tsconfig omits src/new.ts;" in shown
    assert (
        "types:\n  FAIL types @ .: 2 recorded lines are fixed; run `adopt`\n" in shown
    )


def test_every_other_failing_gate_keeps_a_bounded_excerpt() -> None:
    long = "x" * 900
    log = "".join(
        f"OUTPUT p{n}/lint\n"
        + f"{long}\n" * 6
        + f"FAIL lint (exit 1; elapsed 1.0s; limit 600s per command) @ p{n}\n"
        for n in range(12)
    )
    shown = failed_gates.failure_summary(log)
    for n in range(1, 12):
        assert f"lint @ p{n}:\n  {'x' * 200}\n" in shown
    assert len(shown) < 20000
