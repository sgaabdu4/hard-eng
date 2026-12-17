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


FRAME_WORDS = (
    "menu",
    "header",
    "nav",
    "navigation",
    "navbar",
    "footer",
    "sidebar",
    "top bar",
    "bottom bar",
    "site links",
    "theme",
)
KEPT_PART = re.compile(r"(?i)\bkept\b.*?(?=\d|\bremoved\b|$)")
COUNT_WORDS = frozenset(("kept", "removed"))


def plain_words(text: str) -> str:
    """The lowercase letter words of the text, one space apart."""
    return " ".join("".join(c if c.isalpha() else " " for c in text.lower()).split())


def frame_words(text: str) -> list[str]:
    """The shared frame words that the text names, in `FRAME_WORDS` order."""
    words = f" {plain_words(text)} "
    return [word for word in FRAME_WORDS if f" {word} " in words]


def removed_frame_words(line: str) -> list[str]:
    """The frame words of a line with a removed count above 0, outside its kept part (from the word `kept` to the next number or the word `removed`)."""
    return frame_words(KEPT_PART.sub(" ", line)) if any(removed_counts(line)) else []


def names_no_removal(line: str) -> bool:
    """True when the line removes something but names no element outside its kept part."""
    words = plain_words(KEPT_PART.sub(" ", line)).split()
    return any(removed_counts(line)) and not [
        word for word in words if len(word) > 2 and word not in COUNT_WORDS
    ]
