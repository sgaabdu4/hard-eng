"""One parser reads the `Decision:` lines of a plan's ux_reference section."""

import pytest
from decision_lines import scan_decisions

GIVEN = "maintainer, in session, 2026-12-01"


def plan(*lines: str, section: str = "ux_reference") -> str:
    return f"# Plan\n\n## {section}\n\n" + "\n".join(lines) + "\n"


def valid(text: str) -> list[int]:
    return [number for number, _, match in scan_decisions(text) if match]


def test_a_decision_line_with_the_owners_words_is_valid() -> None:
    assert valid(plan(f"Decision: keep it at the end — {GIVEN}")) == [5]


@pytest.mark.parametrize(
    "words",
    [
        "pending owner approval",
        "Awaiting the maintainer",
        "to be confirmed with the maintainer",
        "TBD",
        "tbc",
        "not yet approved",
        "unconfirmed",
    ],
)
def test_a_decision_line_that_says_the_approval_is_not_given_yet_is_not_valid(
    words: str,
) -> None:
    assert valid(plan(f"Decision: keep it at the end — {words}, 2026-12-01")) == []
