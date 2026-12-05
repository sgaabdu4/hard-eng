"""One parser reads the `Decision:` lines of a plan's ux_reference section."""

import pytest
from decision_lines import DECISION_ROUTE, scan_decisions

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
        "approval still required",
        "Still needed from the maintainer",
    ],
)
def test_a_decision_line_that_says_the_approval_is_not_given_yet_is_not_valid(
    words: str,
) -> None:
    assert valid(plan(f"Decision: keep it at the end — {words}, 2026-12-01")) == []


def test_a_decision_line_inside_a_fenced_example_is_not_read() -> None:
    text = plan(
        "```",
        f"Decision: sample — {GIVEN}",
        "```",
        "~~~md",
        f"Decision: other sample — {GIVEN}",
        "~~~",
        f"Decision: real — {GIVEN}",
    )
    assert valid(text) == [11]


def test_a_fence_that_never_closes_hides_the_lines_after_it() -> None:
    assert valid(plan("```", f"Decision: sample — {GIVEN}")) == []


@pytest.mark.parametrize(
    ("text", "routes"),
    [
        ("on /users/jane.doe only", ["/users/jane.doe"]),
        ("on /leads.", ["/leads"]),
        ("on / and /leads, not /orders", ["/", "/leads", "/orders"]),
        ("on `/` only", ["/"]),
        ("on /leads/[id]/notes", ["/leads/[id]/notes"]),
        ("on /users/Jane%20Doe only", ["/users/Jane%20Doe"]),
        ("a and/or b, see https://example.com/page, or src/file.py", []),
    ],
)
def test_a_route_is_read_whole_with_dots_and_the_home_route(
    text: str, routes: list[str]
) -> None:
    assert DECISION_ROUTE.findall(text) == routes


def test_look_refuses_a_decision_line_whose_approval_is_still_to_come() -> None:
    from look_ends import decisions_of

    text = plan("Decision: keep it at the end — pending owner approval, 2026-12-01")
    with pytest.raises(ValueError, match="still to come"):
        decisions_of("features/x/PLAN.md", text.encode())
