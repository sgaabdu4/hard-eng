"""HE-UI-SOURCE: the font families of page code are the ones that DESIGN.md names."""

import re
from typing import NamedTuple

from ui_exempt import COMMENT, exemption
from ui_tokens import (
    CSS_KEYWORDS,
    FRONT_MATTER,
    WEB_SUFFIXES,
    first_family,
    plain_name,
)

FONT_SUFFIXES = (*WEB_SUFFIXES, ".dart")
GENERIC = frozenset(
    plain_name(word)
    for word in (
        *CSS_KEYWORDS,
        "serif",
        "sans-serif",
        "monospace",
        "cursive",
        "fantasy",
        "system-ui",
        "ui-serif",
        "ui-sans-serif",
        "ui-monospace",
        "ui-rounded",
        "emoji",
        "math",
        "fangsong",
        "-apple-system",
        "BlinkMacSystemFont",
        "revert-layer",
    )
)
ICON_FONT = re.compile(r"icon|symbols|awesome", re.IGNORECASE)
FAMILY_LINE = re.compile(r"^\s+fontFamily:\s*(.+?)\s*$")
CSS_FAMILY = re.compile(r"(?<![\w-])font-family\s*:\s*([^;{}\n]+)")
SCRIPT_FAMILY = re.compile(r"""\bfontFamily\s*:\s*(['"`])([^'"`\n]+)\1""")
NEXT_FONT = re.compile(
    r"""import\s*\{([^}]*)\}\s*from\s*['"]next/font/google['"]""", re.DOTALL
)
ARBITRARY_FONT = re.compile(r"(?<![\w-])font-\[([^\]\s]+)\]")
GOOGLE_FONT = re.compile(r"\bGoogleFonts\.(\w+)\(")
GOOGLE_NAMED = re.compile(r"""\bGoogleFonts\.getFont\(\s*['"]([^'"]+)['"]""")
GOOGLE_SETTINGS = frozenset(
    ("config", "asMap", "pendingFonts", "getFont", "getTextTheme", "families")
)
CAMEL_WORDS = re.compile(r"(?<=[a-z0-9])(?=[A-Z])")
WAY_OUT = (
    "Use a font or colour that DESIGN.md already holds, or ask the person "
    "and record their yes in a plan row first (a DESIGN.md change)"
)


class Design(NamedTuple):
    families: frozenset[str]


def read_design(text: str | None) -> Design | None:
    """The font families of the DESIGN.md front matter, read line by line so that a quick check needs no YAML parser."""
    front = FRONT_MATTER.match(text or "")
    if not front:
        return None
    families: set[str] = set()
    for line in front[1].splitlines():
        if family := FAMILY_LINE.match(line):
            families |= {
                plain_name(first_family(part))
                for part in family[1].strip("\"'").split(",")
            }
    return Design(frozenset(families - GENERIC))


def line_of(text: str, at: int) -> int:
    return text.count("\n", 0, at) + 1


def blanked(text: str) -> str:
    """The text with each comment cut out and its line breaks kept, so a line number stays true."""
    return COMMENT.sub(lambda hit: hit["string"] or "\n" * hit[0].count("\n"), text)


def family_hits(code: str) -> list[tuple[int, str]]:
    found = [
        (line_of(code, hit.start()), first_family(hit[1].partition("!")[0]))
        for hit in CSS_FAMILY.finditer(code)
    ]
    found += [
        (line_of(code, hit.start()), first_family(hit[2]))
        for hit in SCRIPT_FAMILY.finditer(code)
        if "${" not in hit[2]
    ]
    for hit in NEXT_FONT.finditer(code):
        for part in hit[1].split(","):
            name = part.strip().split(" as ")[0].strip()
            if name and not name.startswith("type "):
                found.append((line_of(code, hit.start()), name.replace("_", " ")))
    for hit in ARBITRARY_FONT.finditer(code):
        value = hit[1].removeprefix("family-name:")
        if ":" not in value and not value.startswith(("var(", "theme(")):
            found.append(
                (line_of(code, hit.start()), first_family(value.replace("_", " ")))
            )
    for hit in GOOGLE_FONT.finditer(code):
        name = hit[1].removesuffix("TextTheme")
        if hit[1] not in GOOGLE_SETTINGS:
            words = CAMEL_WORDS.split(name)
            found.append(
                (line_of(code, hit.start()), " ".join(w.capitalize() for w in words))
            )
    found += [
        (line_of(code, hit.start()), hit[1]) for hit in GOOGLE_NAMED.finditer(code)
    ]
    return found


def font_findings(
    name: str, code: str, design: Design, lines: set[int] | None
) -> list[str]:
    return [
        f"{name}:{number}: font family {family} is not in DESIGN.md. {WAY_OUT}"
        for number, family in family_hits(code)
        if (lines is None or number in lines)
        and family
        and not family.startswith(("var(", "env(", "theme(", "$"))
        and not family[0].isdigit()
        and not ICON_FONT.search(family)
        and (key := plain_name(family)) not in GENERIC
        and key not in design.families
    ]


def file_findings(
    name: str, text: str, design: Design, lines: set[int] | None = None
) -> list[str]:
    """The font findings of one UI file; `lines` limits them to the added lines."""
    from ui_rules import is_theme_path

    if (
        not name.endswith(FONT_SUFFIXES)
        or is_theme_path(name)
        or exemption(name, text) in ("pdf", "email")
    ):
        return []
    code = blanked(text)
    return font_findings(name, code, design, lines) if design.families else []


def whole_findings(
    texts: dict[str, str], names: list[str], design_text: str | None
) -> list[str]:
    design = read_design(design_text)
    if design is None:
        return []
    return [hit for name in names for hit in file_findings(name, texts[name], design)]
