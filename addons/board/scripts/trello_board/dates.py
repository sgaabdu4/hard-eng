"""The days that the owner's words name, for a due date."""

import re
from collections.abc import Callable
from datetime import date, timedelta

from .api import TrelloError

MONTH = (
    r"(?:Jan(?:uary)?|Feb(?:ruary)?|Mar(?:ch)?|Apr(?:il)?|(?-i:May)|June?|July?|Aug(?:ust)?"
    r"|Sep(?:t(?:ember)?)?|Oct(?:ober)?|Nov(?:ember)?|Dec(?:ember)?)"
)
MONTHS = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"]


def pattern(expression: str) -> re.Pattern[str]:
    return re.compile(expression, re.IGNORECASE)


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
NUMERIC_DATE = pattern(r"(?<![\w./])(\d{1,2})([./])(\d{1,2})\2(\d{4}|\d\d)(?![\w/]|\.\d)")
DAY_DOT_MONTH = pattern(r"(?<![\w.])(0[1-9]|[12]\d|3[01])\.(0[1-9]|1[0-2])\.(?![\w])")
# A range is two values of the kind of its end.
RANGE = r"\s*(?:-|–|&|\band\b|\bto\b)\s*"
DAY_RANGE = pattern(
    rf"(?<![\w.:/-])(\d{{1,2}})(?:st|nd|rd|th)?{RANGE}(\d{{1,2}})(?:st|nd|rd|th)?[\s-]+({MONTH})\b(?:\.?,?\s+(\d{{4}})(?![\w:]))?"
)
MONTH_RANGE = pattern(
    rf"\b({MONTH})\.?\s+(\d{{1,2}})(?:st|nd|rd|th)?\s*[-–]\s*(\d{{1,2}})(?:st|nd|rd|th)?(?![\w:])(?:,?\s+(\d{{4}})(?![\w:]))?"
)

# Text that names a thing and states no day.
LINKS = (
    (re.compile(r"!\[[^\]]*\]\([^)]*\)"), " "),
    (re.compile(r"\[([^\]\n]*)\]\([^)\s]*\)"), r"\1"),
    (re.compile(r"https?://\S+"), " "),
    (re.compile(r"\b(?:[\w-]+\.)+[a-z]{2,}/\S*", re.IGNORECASE), " "),
    (re.compile(r"@\w+"), " "),
)
ORDINAL = pattern(r"(?<![\w.])(\d{1,2})(?:st|nd|rd|th)(?!\w)")
QUOTE_ENDS = " .,!?"

# A day as year, month and day of the month; words may leave the year out.
type Day = tuple[int | None, int, int]


def month(name: str) -> int:
    return MONTHS.index(name[:3].lower()) + 1


def year(digits: str | None) -> int | None:
    if not digits:
        return None
    return int(digits) + (2000 if len(digits) == 2 else 0)


def dated(found: re.Match[str]) -> list[tuple[Day, ...]]:
    """The dates of one match of a date pattern, each with its possible readings."""
    g = found.groups()
    if found.re is CLOCK_DATE:
        return [((year(g[4]), month(g[0]), int(g[1])),)]
    if found.re is ISO:
        return [((int(g[0]), int(g[2]), int(g[3])),)]
    if found.re is DAY_MONTH:
        return [((year(g[2]), month(g[1]), int(g[0])),)]
    if found.re is MONTH_DAY:
        return [((year(g[2]), month(g[0]), int(g[1])),)]
    if found.re is NUMERIC_DATE:
        first, second = int(g[0]), int(g[2])
        both = ((year(g[3]), second, first), (year(g[3]), first, second))
        return [tuple(k for k in both if k[1] <= 12)]
    if found.re is DAY_DOT_MONTH:
        return [((None, int(g[1]), int(g[0])),)]
    first, last, name, years = g if found.re is DAY_RANGE else (g[1], g[2], g[0], g[3])
    if not 1 <= int(first) < int(last) <= 31:
        return []
    return [((year(years), month(name), int(day)),) for day in (first, last)]


WEEKDAYS = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"]
DAY = "|".join(WEEKDAYS)
SHORT_DAYS = {name[:3]: name for name in WEEKDAYS}
# A short day name counts with its capital, or after a word that asks for a day.
CAPITAL_DAY = re.compile(r"\b(?:Mon|Tues?|Thu(?:rs?)?|Fri)\b\.?")
CUED_DAY = pattern(
    r"\b(by|on|this|next|until|till|last)\s+(mon|tues?|wed|thu(?:rs?)?|fri|sat|sun)\b\.?"
)
PAST = pattern(
    rf"\b(?:day before yesterday|(?:week|month) before last|yesterday|(?:last|past|since)\s+(?:{DAY}|week|month))\b"
)
COUNTS = {
    "a": 1,
    "one": 1,
    "two": 2,
    "three": 3,
    "four": 4,
    "five": 5,
    "six": 6,
    "seven": 7,
    "ten": 10,
}
COUNT = rf"(\d{{1,3}}|{'|'.join(COUNTS)})"
# After a count of days, these words count from another day than today.
AWAY = (
    "after|before|beforehand|from|following|past|later|earlier|sooner|early|prior|ahead|in advance"
)
AHEAD = pattern(
    rf"\b(?:(?:in|within)\s+{COUNT}\s+(day|week)s?(?!\s+(?:{AWAY}|of)\b)"
    rf"|{COUNT}\s+(day|week)s?\s+from\s+(?:now|today))\b"
)
OVERMORROW = pattern(r"\b(?:the\s+)?day after tomorrow\b")
END_OF_MONTH = pattern(
    rf"\b(?:month[- ]end|end of (?:the |this )?month|end of ({MONTH})(?:\s+(\d{{4}}))?)\b"
)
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
TWICE = pattern(
    r"\b(?:(?:next|following)\s+(?:week|month|year)|end of (?:the |this |next )?week)\b"
)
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
        for ordinal in ORDINAL.findall(words):
            self.counted.update(self.next_of_month(int(ordinal)))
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
        if not (values := dated(found)):
            return found.group()
        read = [[d for key in keys for d in next_date(self.base, *key)] for keys in values]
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
        own = any(
            day.weekday() == WEEKDAYS.index(name.lower()) for day in self.marked[ord(mark) - MARK]
        )
        return mark if own else found.group()

    def next_of_month(self, day: int) -> list[date]:
        return first_on_or_after(self.base, lambda d: d.day == day)

    def next_weekday(self, name: str) -> date:
        return first_on_or_after(self.base, lambda d: d.weekday() == WEEKDAYS.index(name.lower()))[
            0
        ]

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
    if named.moved:
        phrase, readings = named.moved[0], "more than one day"
    else:
        phrase, days = named.unclear[0]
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
