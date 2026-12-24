"""What a new plan line says about the person: a skip that it records, or only the name of the mark, and the rows that record a yes of the user. Loaded only for a plan that holds such a mark."""

import re

RECORD = re.compile(
    r"(?:[\W_\d]|(?<=\[)x(?=\]))*(?:sources|e2e|real service)[\s*_`]*:",
    re.IGNORECASE,
)
NAMED = re.compile(
    r"(?<!`)(`+)(?!`)[^\n]*?(?<!`)\1(?!`)|(?<!\w)\"[^\"\n]*\"(?!\w)|“[^”\n]*”"
)

YES = "; yes — "
STANDING = re.compile(r"[^,]*,\s*`?(?:AGENTS\.md|AGENTS\.override\.md|docs/adr/)")


def names_only(line: str, mark: re.Pattern[str]) -> bool:
    """True when every `mark` of the line stands in a code span or in quotes of any length, so the line names the mark and records no skip. The line of a field that the plan check reads (`Sources:`, `E2E:`, `Real service:`) always records it."""
    return RECORD.match(line) is None and mark.search(NAMED.sub('""', line)) is None


def yes_rows(text: str) -> list[tuple[str, str]]:
    """Each `Proposal` row of the coverage section that records a yes of the user, as the row and the part after `; yes — `. A yes of the client, and one whose place is the project's agent rules or a decision record, can be read outside the session log, so it is left to the reviewer."""
    from decision_lines import section_lines
    from plan_coverage import SECTION, decided, row_status

    rows: list[tuple[str, str]] = []
    for _, row in section_lines(text, SECTION):
        _, mark, answer = row.rpartition(YES)
        if (
            mark
            and row.startswith(("- ", "* ", "+ "))
            and row_status(row)[1] == "Proposal"
            and decided(answer)
            and answer.lstrip().lower().startswith("user")
            and STANDING.match(answer) is None
        ):
            rows.append((row, answer))
    return rows
