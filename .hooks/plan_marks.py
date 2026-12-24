"""What a new plan line says about the person: a skip that it records, or only the name of the mark, and the rows that record a yes of the user. Loaded only for a plan that holds such a mark."""

import re
from collections.abc import Callable

RECORD = re.compile(
    r"(?:[\W_\d]|(?<=\[)x(?=\]))*(?:sources|e2e|real service)[\s*_`]*:",
    re.IGNORECASE,
)
NAMED = re.compile(
    r"(?<!`)(`+)(?!`)[^\n]*?(?<!`)\1(?!`)|(?<!\w)\"[^\"\n]*\"(?!\w)|“[^“”\n]*”"
)

YES = "; yes — "
STANDING = re.compile(r"[^,]*,\s*`?(?:AGENTS\.md|AGENTS\.override\.md|docs/adr/)")


def names_only(line: str, mark: re.Pattern[str]) -> bool:
    """True when every `mark` of the line stands in a code span or in quotes of any length, so the line names the mark and records no skip. The line of a field that the plan check reads (`Sources:`, `E2E:`, `Real service:`) always records it, and so does a checkbox row whose only proof is the mark."""
    bare = NAMED.sub('""', line)
    return (
        RECORD.match(line) is None
        and mark.search(bare) is None
        and not only_proof(line, bare)
    )


def only_proof(line: str, bare: str) -> bool:
    """True when the plan check takes the quoted `N/A — ` of this checkbox row as its proof: the row names no test and no requirement ID and holds no other `N/A — `."""
    from plans import CHECKBOX_LABEL, NOT_APPLICABLE_PROOF, TEST_REFERENCE

    if (
        not CHECKBOX_LABEL.match(line)
        or not NOT_APPLICABLE_PROOF.search(line)
        or NOT_APPLICABLE_PROOF.search(bare)
        or TEST_REFERENCE.search(line)
    ):
        return False
    from requirement_registry import REQUIREMENT_ID

    return REQUIREMENT_ID.search(line) is None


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


def new_yes_rows(
    name: str, text: str, old_text: Callable[[], str], moved: Callable[[str], bool]
) -> list[tuple[str, str, str]]:
    """The `yes_rows` of the plan `name` that its old text lacks, except a row that another plan of the base holds. The old text is read only when the plan holds such a row, and the other plans only for a new row."""
    if not (rows := yes_rows(text)):
        return []
    known = {line.strip() for line in old_text().splitlines()}
    return [(name, *row) for row in rows if row[0] not in known and not moved(row[0])]


def new_skip_lines(
    name: str, text: str, old: str, mark: re.Pattern[str]
) -> list[tuple[str, str]]:
    """Each line of the plan `name` that records a skip of the user and that its old text lacks."""
    before = set(old.splitlines())
    return [
        (name, line.strip())
        for line in text.splitlines()
        if mark.search(line) and line not in before and not names_only(line, mark)
    ]
