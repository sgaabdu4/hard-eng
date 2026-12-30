"""Whether a text holds a phone number, however its digits are spaced."""

import re
import unicodedata
from collections.abc import Callable
from functools import partial
from urllib.parse import unquote

GAP = r"(?:[^\S\r\n]|[().\[\]/+·-]|%20)*"
# No dash behind a line break: there it starts a list item.
NEXT_LINE = r"(?:(?:\r\n?|\n)(?:[^\S\r\n]|[().\[\]/+·]|%20)*)?"
JOIN = GAP + NEXT_LINE
PHONES = tuple(
    re.compile(shape)
    for shape in (
        # Digits with one plain sign or none between them.
        r"(?<![\w#])\d(?:(?:%20|[\s().-])?\d){8,}",
        # Any wider spacing counts where the digits start or are grouped as a number is.
        rf"(?:(?<![\w#])(?<!\d\.)0|(?<=[+(])\d|(?<=[+(]\s)\d)(?:{JOIN}\d){{8,}}",
        rf"(?<![\w#])\d{{3}}{JOIN}\d{{3}}{JOIN}\d{{4}}(?!\d)",
    )
)

# Each is blanked before the digits are joined: none of them is part of a number beside it.
LINK = re.compile(r"(?i)(https?://)([^\s/?#<>()\[\]\"']+)([^\s?#<>()\[\]\"']*)([^\s<>()\[\]\"']*)")
OTHER_LINK = re.compile(r"(?i)\b(?:tel|sms|whatsapp|viber):\S+")
CHAT_HOST = re.compile(
    r"(?i)(?:^|[.@])(?:wa\.me|wa\.link|whatsapp\.com|t\.me|viber\.[a-z]+|zalo\.me|signal\.me"
    r"|truecaller\.com)\.?(?::\d*)?$|(?:^|@)(?:phone|call|tel|sms)\."
)
CALL_PART = re.compile(
    r"(?i)(?:call|tel|phone|send|whatsapp|sms|mobile|dial|callto|telephone|phones|calls|fax"
    r"|contacts|contact|number|phone-number|chat|chats|message|messages|customer|customers|user|users)[:=]?"
)
ID_PART = re.compile(r"[1-9]\d*([.,;:!?*_|`]*)")
YEAR, MONTH, DAY = r"(?:19|20)\d\d", r"(?:0?[1-9]|1[0-2])", r"(?:0?[1-9]|[12]\d|3[01])"
DATE = "|".join(
    rf"{YEAR}{sep}{MONTH}{sep}{DAY}|(?:{DAY}{sep}{MONTH}|{MONTH}{sep}{DAY}){sep}{YEAR}"
    for sep in ("-", r"\.", "/")
)
TWO_DAY, TWO_MONTH = r"(?:0[1-9]|[12]\d|3[01])", r"(?:0[1-9]|1[0-2])"
# Short dates pass only as a run of one kind that no digit or slash touches.
RUNS = tuple(
    rf"(?<![\d/+])(?<!\d[-.])(?:{item})(?:(?: ?- ?| )(?:{item}))+(?![-.]?[\d/])"
    for item in (
        rf"{TWO_DAY}/{TWO_MONTH}",
        rf"{TWO_MONTH}/{YEAR}",
        rf"{TWO_DAY}\.{TWO_MONTH}\.\d\d",
        rf"{TWO_DAY}\.{TWO_MONTH}\.",
    )
)
CURRENCY = r"(?:[$£€¥₹]|\b(?:AUD|CAD|CHF|EUR|GBP|INR|JPY|NZD|USD)\b)"
# Longer digits are an amount only in groups that end as a round sum or in cents.
AMOUNT = (
    r"(?:[1-9]\d{0,2}(?:(?:[ .]\d{3})*[ .]000(?:[.,]\d\d)?|(?:[ .]\d{3})+[.,]\d\d)"
    r"|[1-9]\d{0,7}(?:[.,]\d\d)?(?!\d))"
)
SIGN = r"[\s().\[\]/+·-]"
PRODUCT = r"(?:Chrome|Firefox|Safari|Edge|iOS|iPadOS|macOS|Android)"
KNOWN = tuple(
    re.compile(shape)
    for shape in (
        rf"(?<![\d+])(?<!\d[-.])(?:{DATE})(?:-(?:{DATE}))*(?![-.]?\d)",
        rf"(?<![\d+])(?<!\d[-./])(?:{DAY}/{MONTH}|{MONTH}/{DAY})/\d\d(?![-./]?\d)",
        *RUNS,
        # No clock where seven or more digits follow it.
        (
            r"(?<![\d:.])(?>(?:[01]?\d|2[0-3]):[0-5]\d(?::[0-5]\d(?:\.\d+)?)?)(?!\d)"
            rf"(?!(?:(?:{SIGN}|%20)*\d){{7}})"
        ),
        (
            rf"(?i)\b(?:v|version|build|release|\b{PRODUCT})[^\S\r\n]?"
            # Nine digits are a version only with a .0. behind the first part.
            r"(?=\d+\.0\.|(?!\d(?:\.?\d){8}))"
            r"(?:0|[1-9]\d{0,3})(?:\.(?:0|[1-9]\d{0,4})){1,3}(?![.-]?\d|\s0\d)"
        ),
        rf"(?<!\d)(?<!\d\s)(?<!\d\s\s){CURRENCY} ?{AMOUNT}(?!{GAP}\d)",
        rf"(?<![\d+(])(?<!\d{SIGN})(?<!{SIGN}{{2}}){AMOUNT} ?{CURRENCY}(?! ?\d)",
    )
)
HIDDEN = "\0"


def plain_sign(sign: str) -> str:
    category = unicodedata.category(sign)
    if category in ("Cf", "Mn"):
        return HIDDEN
    if category == "Pd" or sign == "\u2212":
        return "-"
    if (digit := unicodedata.digit(sign, None)) is not None:
        return str(digit)
    # Wide and odd punctuation and spaces only: a sign such as № must not turn into letters.
    if category[0] in "PZ" or category == "Sm":
        plain = unicodedata.normalize("NFKC", sign)
        # Neither sign may appear: a number behind one is read as a card or a name.
        return sign if "#" in plain or "_" in plain else plain
    return sign


def plain_digits(body: str) -> str:
    """Digits, punctuation and spaces in plain form; a sign that shows nothing splits only words."""
    plain = "".join(map(plain_sign, body))
    joined = re.sub(rf"(?<=\d){HIDDEN}+(?=\d)", "", plain)
    return re.sub(f"{HIDDEN}+", " ", joined)


def without_link_ids(link: re.Match[str], decode: Callable[[str], str]) -> str:
    """The link without the parts of its path that are an id."""
    scheme, host, path, rest = link.groups()
    if not CHAT_HOST.search(host):
        parts = path.split("/")
        for number, part in enumerate(parts):
            if CALL_PART.fullmatch(part):
                break
            if found := ID_PART.fullmatch(part):
                parts[number] = "|" + found[1]
        path = "/".join(parts)
    return decode(scheme + host + path + rest)


def holds_phone(body: str) -> bool:
    plain = plain_digits(body)
    # A link is searched as written and decoded: each can show a number that the other hides.
    for decode in (str, unquote):
        text = LINK.sub(partial(without_link_ids, decode=decode), plain)
        text = OTHER_LINK.sub(lambda link: decode(link[0]), text)
        for shape in KNOWN:
            text = shape.sub("|", text)
        if any(shape.search(text) for shape in PHONES):
            return True
    return False
