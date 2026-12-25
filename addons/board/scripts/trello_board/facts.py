"""A post holds a number, a date or a clock time only when a fact of this run holds it.

A fact is the output of a command that this module ran, kept in facts.jsonl of the state folder.
A value that the agent typed into that command is none, since the command only repeats it.
"""

import json
import re
import subprocess
from collections.abc import Callable, Collection, Iterable
from datetime import date, timedelta
from decimal import Decimal
from pathlib import Path
from typing import NamedTuple

from .api import TrelloError
from .shapes import obj, text

FACTS_FILE = "facts.jsonl"
SECONDS = 120
LIMIT = 200_000
MONTH = (
    r"(?:Jan(?:uary)?|Feb(?:ruary)?|Mar(?:ch)?|Apr(?:il)?|(?-i:May)|June?|July?|Aug(?:ust)?"
    r"|Sep(?:t(?:ember)?)?|Oct(?:ober)?|Nov(?:ember)?|Dec(?:ember)?)"
)
MONTHS = "jan feb mar apr may jun jul aug sep oct nov dec".split()


def pattern(expression: str) -> re.Pattern[str]:
    return re.compile(expression, re.IGNORECASE)


HALF = r"([ap])\.?m\b\.?"
CLOCK_DATE = pattern(
    rf"\b({MONTH})\s+(\d{{1,2}})\s+(\d\d):(\d\d):\d\d(?:\s+[A-Z]{{2,5}}|\s+[+-]\d{{2,4}})?\s+(\d{{4}})(?:\s+[+-]\d{{4}})?"
)
ISO = pattern(
    r"(?<![\d-])(\d{4})([-/])(\d\d)\2(\d\d)"
    r"(?:[T ](\d\d):(\d\d)(?::\d\d(?:\.\d+)?)?(?:\s?(?:Z|[+-]\d\d:?\d\d))?)?(?![\d-])"
)
DAY_MONTH = pattern(
    rf"(?<![\w.])(\d{{1,2}})(?:st|nd|rd|th)?(?:\s+of)?[\s-]+({MONTH})\b(?:\.?,?[\s-]+(\d{{4}})(?![\w:]))?"
)
MONTH_DAY = pattern(
    rf"\b({MONTH})\.?[\s-]+(\d{{1,2}})(?:st|nd|rd|th)?(?![\w:])(?:,?\s+(\d{{4}})(?![\w:]))?"
)
MONTH_YEAR = pattern(rf"\b({MONTH})\.?,?\s+(\d{{4}})(?![\w:])")
NUMERIC_DATE = pattern(r"(?<![\w./])(\d{1,2})([./])(\d{1,2})\2(\d{4}|\d\d)(?![\w/]|\.\d)")
TIME = pattern(
    rf"(?<![\w.:])([01]?\d|2[0-3])[:h]([0-5]\d)(?::[0-5]\d(?:\.\d+)?)?(?:\s?{HALF})?(?![\d:])"
)
HOUR = pattern(rf"(?<![\w.:])(1[0-2]|0?[1-9])\s?{HALF}")
DAY_DOT_MONTH = pattern(r"(?<![\w.])(0[1-9]|[12]\d|3[01])\.(0[1-9]|1[0-2])\.(?![\w])")
# A range is two values of the kind of its end.
RANGE = r"\s*(?:-|–|&|\band\b|\bto\b)\s*"
DAY_RANGE = pattern(
    rf"(?<![\w.:/-])(\d{{1,2}})(?:st|nd|rd|th)?{RANGE}(\d{{1,2}})(?:st|nd|rd|th)?[\s-]+({MONTH})\b(?:\.?,?\s+(\d{{4}})(?![\w:]))?"
)
MONTH_RANGE = pattern(
    rf"\b({MONTH})\.?\s+(\d{{1,2}})(?:st|nd|rd|th)?\s*[-–]\s*(\d{{1,2}})(?:st|nd|rd|th)?(?![\w:])(?:,?\s+(\d{{4}})(?![\w:]))?"
)
HOUR_RANGE = pattern(
    rf"(?<![\w.:/-])(\d{{1,2}})(?::([0-5]\d))?\s*[-–]\s*(\d{{1,2}})(?::([0-5]\d))?\s?{HALF}"
)
# The zone that a due date is told in names no time.
ZONE = re.compile(r"\bUTC[+-]\d\d:\d\d\b")

# Text that names a thing and states no quantity.
LINKS = (
    (re.compile(r"!\[[^\]]*\]\([^)]*\)"), " "),
    (re.compile(r"\[([^\]\n]*)\]\([^)\s]*\)"), r"\1"),
    (re.compile(r"https?://\S+"), " "),
    (re.compile(r"\b(?:[\w-]+\.)+[a-z]{2,}/\S*", re.IGNORECASE), " "),
    (re.compile(r"@\w+"), " "),
)
CURRENCY = (
    "AED|ARS|AUD|BDT|BGN|BHD|BRL|CAD|CHF|CLP|CNY|COP|CZK|DKK|EGP|EUR|EURO|GBP|HKD|HUF|IDR|ILS|INR|ISK"
    "|JOD|JPY|KES|KRW|KWD|LKR|MXN|MYR|NGN|NOK|NPR|NZD|OMR|PEN|PHP|PKR|PLN|QAR|RON|RUB|SAR|SEK|SGD"
    "|THB|TRY|TWD|UAH|USD|VND|ZAR|FR|KR|RM|RS"
)
# One to four capitals before an amount are its currency or a word, never a code such as MP4.
CAPITALS = r"[A-Z]{1,4}(?=\d{3}|\d{1,2}(?:[.,]\d\d|(?:k|K|M|bn)\b))"
LETTERS_BEFORE_AMOUNT = re.compile(rf"\b(?:(?:{CURRENCY}|Rs)(?=\d)|{CAPITALS})")
# A product's number is a name only when the product can have it and no unit counts it.
NOT_COUNTED = (
    r"(?!\.?\d)(?!\w)(?!\s*(?:%|(?:percent|times|seconds?|minutes?|hours?|days?|weeks?|months?"
    r"|years?|euros?|dollars?|pounds?)\b))"
)
NAMES = (
    re.compile(
        r"\b(?:(?:iOS|iPadOS|macOS|Android|Windows|iPhone|iPad|Safari|[Vv]ersion)\s?(?:30|[12]?\d)"
        rf"|(?:Chrome|Firefox)\s?(?:1?\d?\d))(?:\.\d+)*{NOT_COUNTED}"
    ),
    pattern(
        r"(?<![\w.])(?:mp[34]|m4a|h26[45]|utf-?(?:8|16)|oauth ?[12]|sha-?(?:1|256|512)|base64|ipv[46]|http[23]"
        r"|web[23]|(?:(?:office|microsoft) ?|m)365|b2[bc]|(?:img|dsc|vid|pxl)\d+)(?!\w|\.\d)"
    ),
    re.compile(rf"\b(?:[Rr]elease|[Bb]uild)\s+\d+\.\d+{NOT_COUNTED}"),
    # Dots before groups of three digits part the thousands of an amount.
    re.compile(r"(?<![\w.])(?!\d{1,3}(?:\.\d{3})+(?![\w]|\.\d))\d+(?:\.\d+){2,}(?!\w)"),
    re.compile(r"(?<![\w/])24/7(?![\w/])"),
    re.compile(r"(?<![\w.])(?:720|1080|1440|2160)p(?!\w)"),
    re.compile(r"(?<![\w.])(?:[23]D|[2-5]G|2FA|4K)(?!\w)"),
    re.compile(rf"\b(?!(?:{CURRENCY})-\d)[A-Z][A-Z0-9]*-[0-9A-Z]+\b"),
    # A code such as MP4, IMG_2041 or v2 is a name; letters before an amount are not.
    re.compile(rf"(?<!\w)(?!(?:{CURRENCY})\d|{CAPITALS})(?:[A-Z]{{1,4}}|[A-Z][A-Z_]*_|v)\d\w*(?:\.\d+)*"),
)
CHOICE = pattern(
    r"\b((?:step|option)s?|reply)(\s+)"
    r"(\d{1,2}(?:(?:\s*,\s*|\s*-\s*|\s+(?:or|and|to)\s+)\d{1,2})*)(?!\w|[.,:]\d)"
)
LISTED = re.compile(r"\d+")
MARKER = re.compile(
    r"^([ \t]*(?:>[ \t]*)*(?:\*\*|__)?)(\d{1,2})[.)](?=[ \t]|\*\*|__|[^\W\d])", re.MULTILINE
)
STEP = re.compile(r"\b([Ss]tep[ \t]+)(\d{1,2})(?=[ \t]*:)")
CARD = re.compile(r"(?:(?<![\w/&])#|\b[Cc]ards?\s+)(\d+)(?!\w)")
ORDINAL = pattern(r"(?<![\w.])(\d{1,2})(?:st|nd|rd|th)(?!\w)")
SCALES = {"k": 1000, "K": 1000, "M": 1_000_000, "bn": 1_000_000_000}
DIGITS = r"(\d{1,3}(?:\.\d{3}){2,}(?!\d)|\d{1,3}(?:,\d{3})+(?!\d)|\d+)(\.\d+)?"
# Two numbers alone in brackets are a list and no amount.
COMMA_DECIMAL = re.compile(r"(?<![\d.,\[])(\d{1,3}(?:\.\d{3})+|\d+),(\d{1,2})(?![\d]|[.,]\d)")
POSTED_NUMBER = re.compile(rf"{DIGITS}(?:(k|K|M|bn)(?!\w))?")
# In output, digits inside a word such as a commit ID are no number.
OUTPUT_NUMBER = re.compile(
    rf"(?<![\w.]){DIGITS}(?:(?:(k|K|M|bn)|ms|s|m|h|d|x|B|G|KB|MB|GB|KiB|MiB|GiB)(?!\w)|(?!\w))"
)
# `@csv` of jq writes a number bare and with a point, so a bare comma there only parts two values.
CSV = "@csv"
CSV_COMMA = re.compile(r'("(?:[^"]|"")*")|,')
QUOTED = re.compile(r'"([^"\n]+)"|“([^”\n]+)”|^[ \t]*>[ \t]?(.+)$', re.MULTILINE)
QUOTE_WORDS = 3
QUOTE_ENDS = " .,!?"


class Value(NamedTuple):
    kind: str
    keys: tuple[object, ...]
    raw: str


def month(name: str) -> int:
    return MONTHS.index(name[:3].lower()) + 1


def year(digits: str | None) -> int | None:
    if not digits:
        return None
    return int(digits) + (2000 if len(digits) == 2 else 0)


def clock(hour: str, minute: str, half: str | None) -> tuple[int, int]:
    hours = int(hour)
    if half:
        hours = hours % 12 + (12 if half.lower() == "p" else 0)
    return hours, int(minute)


def dated(found: re.Match[str]) -> list[Value]:
    """The values of one match of a date or time pattern."""
    raw, g = found.group().strip(), found.groups()
    if found.re is CLOCK_DATE:
        day = (year(g[4]), month(g[0]), int(g[1]))
        return [Value("date", (day,), raw), Value("time", (clock(g[2], g[3], None),), raw)]
    if found.re is ISO:
        values = [Value("date", ((int(g[0]), int(g[2]), int(g[3])),), raw)]
        if g[4]:
            values.append(Value("time", (clock(g[4], g[5], None),), raw))
        return values
    if found.re is DAY_MONTH:
        return [Value("date", ((year(g[2]), month(g[1]), int(g[0])),), raw)]
    if found.re is MONTH_DAY:
        return [Value("date", ((year(g[2]), month(g[0]), int(g[1])),), raw)]
    if found.re is MONTH_YEAR:
        return [Value("date", ((int(g[1]), month(g[0]), None),), raw)]
    if found.re is NUMERIC_DATE:
        first, second = int(g[0]), int(g[2])
        both = ((year(g[3]), second, first), (year(g[3]), first, second))
        return [Value("date", tuple(k for k in both if k[1] <= 12), raw)]
    if found.re in (DAY_RANGE, MONTH_RANGE):
        first, last, name, years = g if found.re is DAY_RANGE else (g[1], g[2], g[0], g[3])
        if not 1 <= int(first) < int(last) <= 31:
            return []
        return [Value("date", ((year(years), month(name), int(day)),), raw) for day in (first, last)]
    if found.re is HOUR_RANGE:
        first, first_minute, last, last_minute, half = g
        if not 1 <= int(first) < int(last) < 12:
            return []
        ends = ((first, first_minute), (last, last_minute))
        return [Value("time", (clock(hour, minute or "0", half),), raw) for hour, minute in ends]
    if found.re is DAY_DOT_MONTH:
        return [Value("date", ((None, int(g[1]), int(g[0])),), raw)]
    if found.re is TIME:
        return [Value("time", (clock(g[0], g[1], g[2]),), raw)]
    return [Value("time", (clock(g[0], "0", g[1]),), raw)]


def take(source: str, shape: re.Pattern[str], found: list[Value], read: Callable[[re.Match[str]], list[Value]]) -> str:
    """Read every match of one shape and blank it, so that no later shape reads it again."""

    def blank(match: re.Match[str]) -> str:
        values = read(match)
        found.extend(values)
        return " " * len(match.group()) if values else match.group()

    return shape.sub(blank, source)


def number(found: re.Match[str]) -> Decimal:
    whole, part, scale = found.group(1, 2, 3)
    if whole.count(".") > 1:
        whole = whole.replace(".", "")
    return Decimal(whole.replace(",", "") + (part or "")) * SCALES.get(scale or "", 1)


def comma_amounts(found: re.Match[str]) -> list[Value]:
    whole, cents = found.groups()
    return [Value("number", (Decimal(f"{whole.replace('.', '')}.{cents}"),), found.group())]


def read_dates(source: str, found: list[Value]) -> str:
    source = ZONE.sub(" ", source)
    shapes = (
        CLOCK_DATE, ISO, DAY_RANGE, MONTH_RANGE, DAY_MONTH, MONTH_DAY, MONTH_YEAR, NUMERIC_DATE,
        DAY_DOT_MONTH, HOUR_RANGE, TIME, HOUR,
    )
    for shape in shapes:
        source = take(source, shape, found, dated)
    return source


def blank_markers(source: str) -> str:
    """The numbers of a list that counts up from one are its layout, also where the text names one."""
    last = 0
    listed: set[str] = set()

    def blank(match: re.Match[str]) -> str:
        nonlocal last
        if (value := int(match.group(2))) not in (1, last + 1):
            return match.group()
        last = value
        listed.add(match.group(2))
        return match.group(1)

    def chosen(match: re.Match[str]) -> str:
        named = LISTED.sub(lambda n: " " if n.group() in listed else n.group(), match.group(3))
        return f"{match.group(1)} {named}"

    source = MARKER.sub(blank, source)
    last = 0
    source = STEP.sub(blank, source)
    return CHOICE.sub(chosen, source)


def posted_values(source: str) -> list[Value]:
    for shape, replacement in LINKS:
        source = shape.sub(replacement, source)
    source = blank_markers(source)
    found: list[Value] = []
    source = read_dates(source, found)
    for shape in NAMES:
        source = shape.sub(" ", source)
    source = take(source, COMMA_DECIMAL, found, comma_amounts)
    source = take(source, CARD, found, lambda m: [Value("card", (int(m.group(1)),), m.group())])
    source = take(source, ORDINAL, found, lambda m: [Value("day", (int(m.group(1)),), m.group())])
    take(source, POSTED_NUMBER, found, lambda m: [Value("number", (number(m),), m.group())])
    return found


def held(source: str) -> list[Value]:
    """The values that the output of a command holds."""
    found: list[Value] = []
    rest = read_dates(LETTERS_BEFORE_AMOUNT.sub(" ", source), found)
    rest = take(rest, COMMA_DECIMAL, found, comma_amounts)
    rest = take(rest, ORDINAL, found, lambda m: [Value("number", (Decimal(m.group(1)),), "")])
    found += [Value("number", (number(m),), "") for m in OUTPUT_NUMBER.finditer(rest)]
    return found


def typed(words: str) -> list[Value]:
    """The values that stand anywhere in the words of a command, with each part of a comma amount."""
    found: list[Value] = []
    rest = read_dates(words, found)
    take(rest, COMMA_DECIMAL, found, comma_amounts)
    found += [Value("number", (number(m),), "") for m in POSTED_NUMBER.finditer(rest)]
    return found


type Day = tuple[int | None, int, int | None]


def same_date(wanted: Day, known: Day) -> bool:
    y, m, d = wanted
    year_, month_, day = known
    return m == month_ and (d is None or d == day) and (y is None or y == year_)


class Known:
    """What the facts hold, by kind: each output without what its command already said."""

    def __init__(self, rows: Iterable[tuple[str, str]]) -> None:
        self.numbers: set[Decimal] = set()
        self.dates: set[Day] = set()
        self.times: set[tuple[int, int]] = set()
        for words, output in rows:
            given = typed(words)
            numbers = {k for v in given if v.kind == "number" for k in v.keys}
            times = {k for v in given if v.kind == "time" for k in v.keys}
            dates = [k for v in given if v.kind == "date" for k in v.keys if isinstance(k, tuple)]
            if CSV in words:
                output = CSV_COMMA.sub(lambda m: m.group(1) or ", ", output)
            for value in held(output):
                for key in value.keys:
                    if isinstance(key, Decimal) and key not in numbers:
                        self.numbers.add(key)
                    elif value.kind == "time" and isinstance(key, tuple) and key not in times:
                        self.times.add(key)
                    elif value.kind == "date" and isinstance(key, tuple):
                        if not any(same_date(said, key) for said in dates):
                            self.dates.add(key)
        self.days = {d for _, _, d in self.dates if d}

    def holds(self, value: Value, cards: Collection[int]) -> bool:
        key = value.keys[0] if value.keys else None
        if value.kind == "date":
            return any(same_date(wanted, known) for wanted in value.keys if isinstance(wanted, tuple) for known in self.dates)
        if value.kind == "time":
            return key in self.times
        if value.kind == "day":
            return key in self.days or Decimal(str(key)) in self.numbers
        if value.kind == "card":
            return key in cards or Decimal(str(key)) in self.numbers
        return key in self.numbers or any(key == year_ for year_, _, _ in self.dates)


WEEKDAYS = "monday tuesday wednesday thursday friday saturday sunday".split()
DAY = "|".join(WEEKDAYS)
SHORT_DAYS = {name[:3]: name for name in WEEKDAYS}
# A short day name counts with its capital, or after a word that asks for a day.
CAPITAL_DAY = re.compile(r"\b(?:Mon|Tues?|Thu(?:rs?)?|Fri)\b\.?")
CUED_DAY = pattern(r"\b(by|on|this|next|until|till|last)\s+(mon|tues?|wed|thu(?:rs?)?|fri|sat|sun)\b\.?")
PAST = pattern(rf"\b(?:day before yesterday|(?:week|month) before last|yesterday|(?:last|past|since)\s+(?:{DAY}|week|month))\b")
COUNTS = {"a": 1, "one": 1, "two": 2, "three": 3, "four": 4, "five": 5, "six": 6, "seven": 7, "ten": 10}
COUNT = rf"(\d{{1,3}}|{'|'.join(COUNTS)})"
# After a count of days, these words count from another day than today.
AWAY = "after|before|beforehand|from|following|past|later|earlier|sooner|early|prior|ahead|in advance"
AHEAD = pattern(
    rf"\b(?:(?:in|within)\s+{COUNT}\s+(day|week)s?(?!\s+(?:{AWAY}|of)\b)"
    rf"|{COUNT}\s+(day|week)s?\s+from\s+(?:now|today))\b"
)
OVERMORROW = pattern(r"\b(?:the\s+)?day after tomorrow\b")
END_OF_MONTH = pattern(rf"\b(?:month[- ]end|end of (?:the |this )?month|end of ({MONTH})(?:\s+(\d{{4}}))?)\b")
# Words that count from another day, which can stand in any sentence: no day that is named is surely the one meant.
MOVED = pattern(
    r"\b(?:(?:hour|day|weekday|workday|night|morning|evening|week|weekend|month|year|fortnight)s?"
    rf"(?:\s+or\s+\w+)?\s+(?:{AWAY})|(?:days|weeks)\s+of|after next|(?:before|after)\s+(?:that|then)|eve"
    r"|(?:next|following|previous|preceding)\s+(?:(?:working|business)\s+)?day"
    rf"|(?:{DAY})\s+(?:after|before|following|prior))\b"
)
# These words count no day.
FROM_NOW = pattern(r"\bfrom\s+(?:now|today)\b")
TIME_OF_DAY = pattern(
    r"(?<!\bday )(?<!\bdays )\b(?:before|after)\s+(?:lunch|noon|midday|(?=\d{1,2}(?::\d\d)?\s?[ap]\.?m\b|\d{1,2}[:h]\d\d))"
)
# Any of these in the sentence of a weekday may count to another day than the next one of that name.
# A bare number counts only before a day or as an ordinal: "3 broken links" moves no weekday.
COUNTING = pattern(
    r"\b(?:\d+(?:st|nd|rd|th)|(?:\d+|one|a)[\s-]+day|days|weeks?|fortnights?|months?|years?"
    r"|next|following|previous|prior|preceding|after|before|other|plus|first|second|third"
    r"|(?:four|fif|six|seven|eigh|nin|ten|eleven|twelf|(?:thir|four|fif|six|seven|eigh|nine)teen|twentie|thirtie)th"
    rf"|(?:{DAY})s|(?:in|of)\s+{MONTH})\b"
)
# A new sentence has a capital: "Fri. in two weeks" and "Friday, in two weeks" are one.
SENTENCE = re.compile(r"(?:[.!?]\W*\s|\n)\W*(?=[A-Z])")
WEEKDAY = pattern(rf"\b(?:{DAY})s?\b")
NEAR_DAY = pattern(r"\b(?:today|tonight|tomorrow)\b")
WEEKS = pattern(r"(?<!this )\b(?:week|fortnight)s?\b")
# Words that two people count in two ways.
TWICE = pattern(r"\b(?:(?:next|following)\s+(?:week|month|year)|end of (?:the |this |next )?week)\b")
DAY_WORD = pattern(rf"\b(?:(this|next)\s+)?({DAY}|today|tonight|tomorrow)\b")
# What may stand between a weekday and its own date.
GAP = r"[ \t,(:–-]*(?:the\s+)?"
SHORT_DATE = pattern(
    rf"\b((?:by|on|until|till|due|before|deadline:?)\s+|(?:{DAY}){GAP})(\d{{1,2}})(?:/(\d{{1,2}})(?![\w/]|\.\d)|\.(\d{{1,2}})\.(?!\w))"
)

DATES = (CLOCK_DATE, ISO, DAY_RANGE, MONTH_RANGE, DAY_MONTH, MONTH_DAY, NUMERIC_DATE, DAY_DOT_MONTH)
# One character of Unicode's private area stands for each date that was read.
MARK, MARKS = 0xE000, "[\ue000-\uf8ff]"
OWN_DATE = pattern(rf"\b(?:(?:this|next)\s+)?({DAY}){GAP}({MARKS})")
DATE_THEN_DAY = pattern(rf"({MARKS})\s*\(({DAY})\)")


def first_on_or_after(base: date, wanted: Callable[[date], bool]) -> list[date]:
    days = (base + timedelta(offset) for offset in range(800))
    return next(([day] for day in days if wanted(day)), [])


def next_date(base: date, year_: int | None, month_: int, day: int) -> list[date]:
    start = date(year_, 1, 1) if year_ else base
    return first_on_or_after(start, lambda d: (d.month, d.day) == (month_, day))


def month_end(base: date, name: str | None, year_: str | None) -> list[date]:
    wanted = month(name) if name else base.month
    return first_on_or_after(
        date(int(year_), 1, 1) if year_ else base,
        lambda d: d.month == wanted and (d + timedelta(1)).month != wanted,
    )


def full_day_names(words: str) -> str:
    words = CAPITAL_DAY.sub(lambda m: SHORT_DAYS[m.group()[:3].lower()], words)
    return CUED_DAY.sub(lambda m: f"{m.group(1)} {SHORT_DAYS[m.group(2)[:3].lower()]}", words)


class Naming:
    """The days that words name: full dates, days counted from the day they were said, and what is unclear."""

    def __init__(self, words: str, base: date) -> None:
        self.base = base
        self.full: set[date] = set()
        self.counted: set[date] = set()
        self.marked: list[list[date]] = []
        self.unclear: list[tuple[str, list[date]]] = []
        for shape, replacement in LINKS:
            words = shape.sub(replacement, words)
        words = re.sub(MARKS, " ", words.replace("24/7", " "))
        words = TIME_OF_DAY.sub(" ", PAST.sub(" ", full_day_names(words)))
        words = SHORT_DATE.sub(self.short, END_OF_MONTH.sub(self.end, words))
        for shape in DATES:
            words = shape.sub(self.full_date, words)
        words = DATE_THEN_DAY.sub(self.day_after_date, OWN_DATE.sub(self.day_before_date, words))
        self.moved = self.with_a_count(words)
        words = AHEAD.sub(self.ahead, OVERMORROW.sub(lambda m: self.count(2), words))
        self.moved += [found.group() for found in MOVED.finditer(words)]
        twice = [found.group() for found in TWICE.finditer(words)]
        words = DAY_WORD.sub(self.word, words)
        for value in posted_values(words):
            if value.kind == "day":
                self.counted.update(first_on_or_after(base, lambda d: d.day == value.keys[0]))
        self.unclear += [(phrase, sorted(self.counted)) for phrase in twice]

    @staticmethod
    def with_a_count(words: str) -> list[str]:
        """Each day word whose sentence also holds one that may count from it."""
        pairs = ((WEEKDAY, COUNTING), (NEAR_DAY, WEEKS))
        found = [
            (day.search(sentence), count.search(sentence))
            for sentence in SENTENCE.split(FROM_NOW.sub(" ", words))
            for day, count in pairs
        ]
        return [f"{day.group()}' with '{count.group()}" for day, count in found if day and count]

    def count(self, days: int) -> str:
        self.counted.add(self.base + timedelta(days))
        return " "

    def ahead(self, found: re.Match[str]) -> str:
        number, unit = found.group(1) or found.group(3), found.group(2) or found.group(4)
        times = COUNTS.get(number.lower()) or int(number)
        return self.count(times * (7 if unit.lower() == "week" else 1))

    def end(self, found: re.Match[str]) -> str:
        self.counted.update(month_end(self.base, found.group(1), found.group(2)))
        return " month "

    def take(self, phrase: str, days: list[date]) -> None:
        if len(set(days)) > 1:
            self.unclear.append((phrase, sorted(set(days))))
        else:
            self.full.update(days)

    def mark(self, days: list[date]) -> str:
        self.marked.append(days)
        return chr(MARK + len(self.marked) - 1)

    def full_date(self, found: re.Match[str]) -> str:
        values = [value for value in dated(found) if value.kind == "date"]
        if not values:
            return found.group()
        read = [[d for k in v.keys if isinstance(k, tuple) for d in next_date(self.base, *k)] for v in values]
        for days in read:
            self.take(found.group(), days)
        return self.mark([day for days in read for day in days])

    def day_before_date(self, found: re.Match[str]) -> str:
        """A weekday directly beside its own date says nothing more; beside another date one of the two is wrong."""
        name, mark = found.groups()
        days = self.marked[ord(mark) - MARK]
        if not any(day.weekday() == WEEKDAYS.index(name.lower()) for day in days):
            self.unclear.append((name, sorted({self.next_weekday(name), *days})))
        return mark

    def day_after_date(self, found: re.Match[str]) -> str:
        mark, name = found.groups()
        own = any(day.weekday() == WEEKDAYS.index(name.lower()) for day in self.marked[ord(mark) - MARK])
        return mark if own else found.group()

    def next_weekday(self, name: str) -> date:
        return first_on_or_after(self.base, lambda d: d.weekday() == WEEKDAYS.index(name.lower()))[0]

    def short(self, found: re.Match[str]) -> str:
        cue, first, slash, dot = found.groups()
        readings = [(int(dot or slash), int(first))] + ([(int(first), int(slash))] if slash else [])
        days = [d for m, day in readings if m <= 12 for d in next_date(self.base, None, m, day)]
        self.take(found.group(), days)
        return cue + self.mark(days)

    def word(self, found: re.Match[str]) -> str:
        which, word = (found.group(1) or "").lower(), found.group(2).lower()
        if word not in WEEKDAYS:
            return self.count(int(word == "tomorrow"))
        day = self.next_weekday(word)
        week_on = day + timedelta(7)
        if which == "this" or (not which and day != self.base):
            self.counted.add(day)
        else:
            self.counted.update((day, week_on))
            self.unclear.append((found.group(), [day, week_on]))
        return " "


def named_days(words: str, base: date) -> list[date]:
    """Each day that words name, when they were said on the base day."""
    named = Naming(words, base)
    if not named.moved and not named.unclear:
        return sorted(named.full | named.counted)
    phrase, days = (named.moved[0], []) if named.moved else named.unclear[0]
    readings = " or ".join(map(str, days)) or "more than one day"
    raise TrelloError(
        f"The owner's words '{phrase}' may mean {readings}: ask the owner for the day and month. "
        "When these words are not about the due date, give the whole sentence that is, "
        "with --said beside --from"
    )


def squeeze(source: str) -> str:
    return " ".join(source.replace("**", "").split()).casefold()


def stands_in(words: str, source: str) -> bool:
    """The words stand in the source as they are, and end where a word of it ends; both are squeezed."""
    return bool(words) and re.search(rf"(?<!\w){re.escape(words)}(?!\w)", source) is not None


def drop_quotes(source: str, theirs: Callable[[], list[str]]) -> str:
    """Words of a person, quoted as they wrote them, are theirs and not a claim of ours."""
    said: list[str] | None = None

    def blank(match: re.Match[str]) -> str:
        nonlocal said
        quote = squeeze(next(g for g in match.groups() if g)).strip(QUOTE_ENDS)
        if len(quote.split()) < QUOTE_WORDS:
            return match.group()
        if said is None:
            said = [squeeze(words) for words in theirs()]
        return " " if any(stands_in(quote, words) for words in said) else match.group()

    return QUOTED.sub(blank, source)


def unbacked(
    pieces: Iterable[str],
    outputs: Callable[[], list[tuple[str, str]]],
    cards: Callable[[], Collection[int]],
    theirs: Callable[[], list[str]],
) -> list[str]:
    """Each value of the text that no fact holds, as it is written there."""
    values = [v for piece in pieces for v in posted_values(drop_quotes(piece, theirs))]
    if not values:
        return []
    known = Known(outputs())
    numbers = cards() if any(v.kind == "card" for v in values) else ()
    return list(dict.fromkeys(v.raw.strip() for v in values if not known.holds(v, numbers)))


def outputs(state: Path, run_id: str) -> list[tuple[str, str]]:
    """The typed words and the output of each fact of the run."""
    try:
        lines = (state / FACTS_FILE).read_text().splitlines()
    except FileNotFoundError:
        return []
    rows = [obj(json.loads(line)) for line in lines]
    return [
        (" ".join(map(str, words)) if isinstance(words := row.get("typed"), list) else "", text(row.get("output")))
        for row in rows
        if run_id and row.get("run") == run_id
    ]


def record(
    state: Path, run_id: str, at: str, command: list[str], output: str, typed: bool = False
) -> None:
    state.mkdir(parents=True, exist_ok=True)
    row = {"run": run_id, "at": at, "command": command, "output": output}
    if typed:
        row["typed"] = command
    with (state / FACTS_FILE).open("a") as facts:
        facts.write(json.dumps(row, ensure_ascii=False) + "\n")


def start(state: Path) -> None:
    """A new run starts with no fact; the facts of the run before stay beside them."""
    facts = state / FACTS_FILE
    if facts.is_file():
        facts.replace(state / f"previous-{FACTS_FILE}")


# Commands that read a source. No flag that opens a browser, writes a file or starts a program passes.
READERS = (
    ("git", "log"),
    ("git", "show"),
    ("git", "rev-list"),
    ("git", "rev-parse"),
    ("gh", "pr", "view"),
    ("gh", "pr", "list"),
    ("gh", "pr", "checks"),
    ("gh", "run", "view"),
    ("gh", "run", "list"),
    ("gh", "issue", "view"),
    ("gh", "issue", "list"),
    ("gh", "release", "view"),
    ("gh", "release", "list"),
)
UNSAFE_FLAGS = (
    "--output", "--ext-diff", "--textconv", "--web", "--show-signature", "--diff-merges", "--remerge-diff",
)
# Git would else run the diff and signature programs that its settings name.
NO_PROGRAMS = ("--no-textconv", "--no-ext-diff", "--no-show-signature")
# A character written by its code, and a signature that a program checks.
MADE_FORMATS = ("%x", "%G")
DATE_FLAGS = ("-u", "--utc", "-R", "--rfc-email")
DATE_PREFIXES = ("+", "--date=", "-I", "--iso-8601", "--rfc-3339=")


def reads_date(arguments: list[str]) -> bool:
    """`date` also sets the clock and prints any time given as seconds, so only the other forms that print are read."""
    rest = iter(arguments)
    for argument in rest:
        if argument in ("-d", "--date"):
            if "@" in next(rest, ""):
                return False
        elif argument.startswith("-v"):
            # `date` on macOS: only an amount to add or take, never a part to set.
            if not (argument[2:] or next(rest, "")).startswith(("+", "-")):
                return False
        elif argument.startswith("--date=") and "@" in argument:
            return False
        elif argument not in DATE_FLAGS and not argument.startswith(DATE_PREFIXES):
            return False
    return True


def writes_or_starts(argument: str) -> bool:
    name = argument.partition("=")[0]
    return len(name) > 3 and any(flag.startswith(name) for flag in UNSAFE_FLAGS)


def opens_browser(argument: str) -> bool:
    """A `w` among the short flags of one word is `gh`'s --web."""
    return argument.startswith("-") and not argument.startswith("--") and "w" in argument.partition("=")[0]


def may_run(command: list[str], named: list[list[str]]) -> bool:
    if any(command[: len(prefix)] == prefix for prefix in named):
        return True
    if command[:1] == ["date"]:
        return reads_date(command[1:])
    if not any(command[: len(reader)] == list(reader) for reader in READERS):
        return False
    if command[0] == "gh" and any(map(opens_browser, command)):
        return False
    # `git show :file` reads what was only staged.
    if command[:2] == ["git", "show"] and any(word.startswith(":") for word in command[2:]):
        return False
    made = any(mark in word for word in command for mark in MADE_FORMATS)
    return not made and not any(map(writes_or_starts, command))


def run(command: list[str], folder: Path, named: list[list[str]]) -> str:
    if not may_run(command, named):
        raise TrelloError(
            "A fact comes from a command that reads a source: date, git log, show, rev-list or "
            "rev-parse, gh pr, run, issue or release view and list, or a factCommands entry "
            "of the committed trello.json. A flag that opens a browser, writes a file or starts "
            "a program, %x or %G in a format, git show :file and date @seconds are refused"
        )
    started = command
    if command[:2] in (["git", "log"], ["git", "show"]):
        started = [*command[:2], *NO_PROGRAMS, *command[2:]]
    # `gh pr checks` ends with 1 for a failed check and 8 for a pending one.
    codes = (0, 1, 8) if command[:3] == ["gh", "pr", "checks"] else (0,)
    try:
        done = subprocess.run(
            started,
            cwd=folder,
            capture_output=True,
            text=True,
            check=False,
            timeout=SECONDS,
            stdin=subprocess.DEVNULL,
        )
    except (OSError, UnicodeError, subprocess.TimeoutExpired) as error:
        raise TrelloError(f"The command of the fact could not run: {error}") from error
    if done.returncode not in codes:
        raise TrelloError(f"The command failed, so it is no fact: {done.stderr.strip()[-300:]}")
    output = done.stdout.strip()
    if not output or len(output) > LIMIT:
        raise TrelloError(
            f"The command printed nothing or over {LIMIT} characters, so it is no fact; narrow it"
        )
    return output
