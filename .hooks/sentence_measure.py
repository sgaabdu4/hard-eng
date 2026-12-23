"""The words and sentences of a text, counted one way for screen text and for the text of a pull request."""

import re

SLOT = ""
WORD = re.compile(r"\S+")
HAS_LETTER_OR_DIGIT = re.compile(r"[^\W_]")
CLOSERS = "\"')]}”’»"
OPENERS = "\"'“‘("
SENTENCE_ENDS = (".", "!", "?", "…")
CJK_ENDS = ("。", "！", "？")
ABBREVIATIONS = frozenset(
    ("e.g.", "i.e.", "etc.", "vs.", "mr.", "mrs.", "ms.", "dr.", "st.", "no.")
    + ("approx.", "incl.", "min.", "max.", "a.m.", "p.m.")
)
DOTTED = re.compile(r"^(?:[^\W\d_]\.)+$")
CJK = re.compile(r"[぀-ヿ㐀-䶿一-鿿]+")


def word_weight(token: str) -> int:
    if SLOT in token:
        return 1
    if not HAS_LETTER_OR_DIGIT.search(token):
        return 0
    runs = CJK.findall(token)
    if not runs:
        return 1
    rest = HAS_LETTER_OR_DIGIT.search(CJK.sub("", token))
    return sum((len(run) + 1) // 2 for run in runs) + bool(rest)


def ends_sentence(token: str, following: str | None) -> bool:
    core = token.rstrip(CLOSERS)
    if core.endswith(CJK_ENDS):
        return True
    if not core.endswith(SENTENCE_ENDS):
        return False
    if following is None:
        return True
    if core.lower() in ABBREVIATIONS or DOTTED.match(core):
        return False
    head = following.lstrip(CLOSERS + OPENERS)[:1]
    return head == SLOT or head.isupper() or head.isdigit() or not head.isalpha()


def sentences_of(text: str) -> list[tuple[int, str]]:
    """The word count and the text of each sentence of one line."""
    tokens = WORD.findall(text)
    found: list[tuple[int, str]] = []
    start = current = 0
    for index, token in enumerate(tokens):
        current += word_weight(token)
        following = tokens[index + 1] if index + 1 < len(tokens) else None
        if current and ends_sentence(token, following):
            found.append((current, " ".join(tokens[start : index + 1])))
            start, current = index + 1, 0
    if current:
        found.append((current, " ".join(tokens[start:])))
    return found


def measure_line(text: str) -> tuple[int, int, int]:
    counts = [words for words, _ in sentences_of(text)]
    return sum(counts), len(counts), max(counts, default=0)
