"""What a new plan line says about the person: a skip that it records, or only the name of the mark. Loaded only for a line that holds a mark."""

import re

RECORD = re.compile(
    r"(?:[\W_\d]|(?<=\[)x(?=\]))*(?:sources|e2e|real service)[\s*_`]*:",
    re.IGNORECASE,
)
NAMED = re.compile(
    r"(?<!`)(`+)(?!`)[^\n]*?(?<!`)\1(?!`)|(?<!\w)\"[^\"\n]*\"(?!\w)|“[^”\n]*”"
)


def names_only(line: str, mark: re.Pattern[str]) -> bool:
    """True when every `mark` of the line stands in a code span or in quotes of any length, so the line names the mark and records no skip. The line of a field that the plan check reads (`Sources:`, `E2E:`, `Real service:`) always records it."""
    return RECORD.match(line) is None and mark.search(NAMED.sub('""', line)) is None
