"""Each testing rule row that a scan message cites holds the rule the message names."""

import re
from pathlib import Path

import pytest


@pytest.mark.parametrize(
    ("header", "topic"), [("REAL_CLOCK_HEADER", "clock"), ("FIXED_WAIT_HEADER", "wait")]
)
def test_each_testing_rule_row_a_message_cites_holds_its_topic(
    header: str, topic: str
) -> None:
    import real_clock

    rules = Path(__file__).parents[1] / ".agents/skills/he/references/testing.md"
    rows = {
        line.split("|")[1].strip(): line.split("|")[2]
        for line in rules.read_text().splitlines()
        if line.startswith("| ")
    }
    cited = re.findall(r"\(testing\.md, ([^)]+)\)", getattr(real_clock, header))
    assert cited
    assert [row for row in cited if topic not in rows.get(row, "").lower()] == []
