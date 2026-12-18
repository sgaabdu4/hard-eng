"""The counts of a No clutter rule line."""

import re

NUMBER = re.compile(r"\d+")
COUNT_LIST = r"\d+(?:\s*/\s*\d+)*"
REMOVED_AFTER = re.compile(rf"(?i)\bremoved\s*:?\s*({COUNT_LIST})")
REMOVED_BEFORE = re.compile(rf"(?i)\b({COUNT_LIST})\s+removed\b")


def removed_counts(line: str) -> list[int]:
    """The removed counts of the line, one for each screen. A count after the word `removed` wins over one before it, so `kept 34 removed 0` reads 0."""
    found = list(REMOVED_AFTER.finditer(line)) or list(REMOVED_BEFORE.finditer(line))
    return [int(number) for match in found for number in NUMBER.findall(match[1])]


def nothing_removed(line: str) -> bool:
    """True when the line gives removed counts, one for each screen, and every one is 0."""
    counts = removed_counts(line)
    return bool(counts) and not any(counts)


BOUND_END = re.compile(
    rf"(?i){COUNT_LIST}\s+(?:kept|added)\b|\b(?:kept|added)\s*:?\s*\d|\bkept\s*:"
)
REMOVED_LABEL = re.compile(r"(?i)\bremoved\s*(?:\([^)]*\)\s*)?:(?!\s*\d)")
COUNT_WORDS = frozenset(("kept", "removed", "added"))


def plain_words(text: str) -> str:
    """The lowercase letter words of the text, one space apart."""
    return " ".join("".join(c if c.isalpha() else " " for c in text.lower()).split())


def bound_texts(line: str) -> list[str]:
    """The text after each removed count and after a `Removed:` or `Removed (<words>):` label, each up to a kept or added count, a `Kept:` label or the line end."""
    counts = list(REMOVED_AFTER.finditer(line)) or list(REMOVED_BEFORE.finditer(line))
    starts = [match.end() for match in (*counts, *REMOVED_LABEL.finditer(line))]
    ends = [BOUND_END.search(line, start) for start in starts]
    return [
        line[start : end.start() if end else len(line)]
        for start, end in zip(starts, ends, strict=True)
    ]


def names_no_removal(line: str) -> bool:
    """True when the line removes something but no text bound to a removed count or a `Removed:` label holds a word of three letters or more."""
    words = plain_words(" ".join(bound_texts(line))).split()
    return any(removed_counts(line)) and not [
        word for word in words if len(word) > 2 and word not in COUNT_WORDS
    ]
