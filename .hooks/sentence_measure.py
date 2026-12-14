"""The one sentence measure that screen text and written PR text share."""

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
CJK_END = re.compile(r"([。！？])")
SENTENCE_WORDS = 20
PARAGRAPH_SENTENCES = 4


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


def sentence_spans(tokens: list[str]) -> list[tuple[int, int]]:
    """The word count and first token index of each sentence."""
    spans: list[tuple[int, int]] = []
    current = start = 0
    for index, token in enumerate(tokens):
        current += word_weight(token)
        following = tokens[index + 1] if index + 1 < len(tokens) else None
        if current and ends_sentence(token, following):
            spans.append((current, start))
            current, start = 0, index + 1
    if current:
        spans.append((current, start))
    return spans


def tokens(text: str) -> list[str]:
    """The words of a text, with a space after each CJK sentence end so it splits there."""
    return WORD.findall(CJK_END.sub(r"\1 ", text))


def measure_line(text: str) -> tuple[int, int, int]:
    spans = sentence_spans(tokens(text))
    return (
        sum(count for count, _ in spans),
        len(spans),
        max((count for count, _ in spans), default=0),
    )
