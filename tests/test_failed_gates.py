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


def test_a_reason_over_several_lines_and_a_colored_excerpt_reach_the_summary() -> None:
    log = (
        "OUTPUT ./lint\nlint bad\n"
        "FAIL lint (exit 1; elapsed 1.0s; limit 600s per command) @ .\n"
        "FAIL tsc: tsc -b failed:\nsrc/a.ts(1,1): error TS2322: bad; "
        "elapsed 0.1s; limit 600s per command @ .\n"
        "OUTPUT ./format\n\x1b]8;;file:///a.ts\x1b\\a.ts\x1b]8;;\x1b\\ \x1b[31mformat bad\x1b[0m\n"
        "FAIL format (exit 1; elapsed 1.0s; limit 600s per command) @ .\n"
    )
    shown = failed_gates.failure_summary(log)
    assert shown.startswith("Failed gates: lint, tsc, format\nlint bad\n")
    assert (
        "tsc:\n  FAIL tsc: tsc -b failed:\n  src/a.ts(1,1): error TS2322: bad;" in shown
    )
    assert "format:\n  a.ts format bad\n" in shown


def test_a_debt_refusal_after_a_failed_exit_keeps_its_adopt_line() -> None:
    log = (
        "OUTPUT ./lint\nlint bad\n"
        "FAIL lint (exit 1; elapsed 1.0s; limit 600s per command) @ .\n"
        "OUTPUT ./types\ntypes error\n"
        "FAIL types (exit 1; elapsed 2.0s; limit 600s per command) @ .\n"
        "FAIL types @ .: 2 recorded lines are fixed; run `adopt`\n"
    )
    shown = failed_gates.failure_summary(log)
    assert (
        "types:\n  FAIL types @ .: 2 recorded lines are fixed; run `adopt`\n"
        "  types error\n"
    ) in shown
