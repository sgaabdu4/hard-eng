"""The texts that ask for a yes of the user name the words that the row must quote (#1728)."""

import plan_coverage


def test_the_messages_that_ask_for_a_yes_name_the_words() -> None:
    form = '<place of the answer>, "<their words>"`'
    assert form in plan_coverage.FORMS
    row = "- Header font: Proposal — use one font"
    assert form in str(plan_coverage.row_error(row, [], ""))
