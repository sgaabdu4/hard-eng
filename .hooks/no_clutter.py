"""The counts of a No clutter rule line."""

import re

NUMBER = re.compile(r"\d+")
COUNT_LIST = r"\d+(?:\s*/\s*\d+)*"
REMOVED_AFTER = re.compile(rf"(?i)\bremoved\s*:?\s*({COUNT_LIST})")
REMOVED_BEFORE = re.compile(rf"(?i)\b({COUNT_LIST})\s+removed\b")


def count_matches(line: str) -> list[re.Match[str]]:
    """Each removed count of the line in reading order. Where one word `removed` has a count on each side, the count after it wins, so `kept 34 removed 0` reads 0."""
    found = {match.end() - 7: match for match in REMOVED_BEFORE.finditer(line)}
    found |= {match.start(): match for match in REMOVED_AFTER.finditer(line)}
    return [found[start] for start in sorted(found)]


def removed_counts(line: str) -> list[int]:
    """The removed counts of the line, one for each screen (see `count_matches`)."""
    found = count_matches(line)
    return [int(number) for match in found for number in NUMBER.findall(match[1])]


def nothing_removed(line: str) -> bool:
    """True when the line gives removed counts, one for each screen, and every one is 0."""
    counts = removed_counts(line)
    return bool(counts) and not any(counts)


BOUND_END = re.compile(
    rf"(?i){COUNT_LIST}\s+(?:kept|added)\b|\b(?:kept|added)\s*:?\s*\d|\bkept\s*:"
    rf"|\b[a-z]+(?:[ -][a-z]+)*:\s*(?:{COUNT_LIST}\s+(?:kept|added|removed)\b|(?:kept|added|removed)\s*:?\s*\d)"
)
REMOVED_LABEL = re.compile(r"(?i)\bremoved\s*(?:\([^)]*\)\s*)?:(?!\s*\d)")
COUNT_WORDS = frozenset(("kept", "removed", "added"))


def plain_words(text: str) -> str:
    """The lowercase letter words of the text, one space apart."""
    return " ".join("".join(c if c.isalpha() else " " for c in text.lower()).split())


def bound_texts(line: str) -> list[str]:
    """The text after each removed count above 0 and after a `Removed:` or `Removed (<words>):` label, each up to a kept or added count, a `Kept:` label, a screen label such as `small mobile:` before the next counts (all its words), or the line end."""
    counts = [m for m in count_matches(line) if any(map(int, NUMBER.findall(m[1])))]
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
