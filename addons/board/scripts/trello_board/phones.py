"""The phone number that a text holds, however its digits are spaced."""

import re
import unicodedata
from urllib.parse import unquote

DIGITS = 9
PHONES = (
    # Digits with one sign or none between them.
    re.compile(r"(?<![\w#])\d(?:[\s().-]?\d){8,}"),
    # Wider spacing counts only behind a start that a phone number has: 0, + or an area code in brackets.
    re.compile(
        r"(?<![\w#.])(?:0\d\d++|\+\s?\d{1,3}|[(\[](?:0\d+[)\]]|\d{3}[)\]](?=(?:\D{0,8}\d){7})))"
        r"(?:(?:[^\S\n]|[().\[\]-]){0,8}\d|/\d){5,}"
    ),
)
DAY, MONTH, YEAR = r"[0-3]?\d", r"[01]?\d", r"(?:19|20)\d\d"
# A date, a time and a version such as 124.0.6367.207 are no part of a number beside it.
KNOWN = re.compile(
    rf"(?<![\d+])(?<!\d[-./])(?:{YEAR}([-./]){MONTH}\1{DAY}|{DAY}([-./]){MONTH}\2{YEAR}|\d{{1,3}}\.0\.\d{{1,5}}\.\d{{1,4}}|[0-2]\d:[0-5]\d(?!\s?\d))"
    r"(?![-./]?\d)"
)
LINK = re.compile(r"https?://\S+")
LINK_ID = re.compile(r"/[1-9]\d*(?!\.?[\w%-])")
# A link with one of these words can lead to a person.
CALL_WORD = re.compile(
    r"(?<![a-z])(?:call(?:to|s)?|(?:tele)?phones?(?:numbers?)?|tel|sms|fax|mobile|dial|whatsapp|chats?|messages?|contacts?"
    r"|numbers?|customers?|users?|truecaller|viber|zalo|signal|wa\.me|wa\.link|t\.me)(?![a-z])",
    re.IGNORECASE,
)
HIDDEN = "\0"


def plain_sign(sign: str) -> str:
    if sign.isascii():
        return sign
    category = unicodedata.category(sign)
    if category in ("Cf", "Mn"):
        return HIDDEN
    if sign in "\u2010\u2011":
        return "-"
    # A longer dash also stands between two dates or amounts.
    if category == "Pd" or sign == "\u2212":
        return " - "
    plain = unicodedata.normalize("NFKC", sign)
    return plain if len(plain) == 1 and plain in " 0123456789().[]/+" else sign


def without_ids(link: re.Match[str]) -> str:
    return link[0] if CALL_WORD.search(link[0]) else LINK_ID.sub("/", link[0])


def phone_in(body: str) -> str | None:
    plain = "".join(map(plain_sign, body))
    # A sign that shows nothing splits words and no digits.
    plain = re.sub(rf"(?<=\d){HIDDEN}+(?=\d)", "", plain).replace(HIDDEN, " ")
    # A link can show a number only as written or only decoded.
    for text in (plain, unquote(plain)):
        text = KNOWN.sub("|", LINK.sub(without_ids, text))
        for shape in PHONES:
            for found in shape.finditer(text):
                # Fewer digits are a sum or a count, not a number to call.
                if sum(map(str.isdigit, found[0])) >= DIGITS:
                    return found[0]
    return None
