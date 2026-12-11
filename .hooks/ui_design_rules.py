"""HE-UI-SOURCE: the font families and the faint text colours of page code follow the colours and fonts that DESIGN.md names."""

import re
from typing import NamedTuple

from ui_exempt import COMMENT, exemption
from ui_tokens import (
    CSS_KEYWORDS,
    FRONT_MATTER,
    WEB_SUFFIXES,
    colours_in,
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
GROUP_LINE = re.compile(r"^([\w-]+):")
ENTRY_LINE = re.compile(r"^\s+([\w-]+):\s*(.+?)\s*$")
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
FAINT_TEXT = re.compile(
    r"(?<![\w/-])text-([a-z][a-z0-9-]*)/(\d+(?:\.\d+)?|\[\d*\.?\d+%?\])(?![\w%.-])"
)
TEXT_SIZE = re.compile(r"(?:xs|sm|base|lg|xl|\dxl)")
SMALL_TEXT = frozenset(("text-xs", "text-sm", "text-base"))
CLASS_WORD = re.compile(r"[\w:/.\[\]%-]+")
STRING = re.compile(r"""(["'`])((?:\\.|(?!\1)[^\\\n])*)\1""")
WAY_OUT = (
    "Use a font or colour that DESIGN.md already holds, or ask the person "
    "and record their yes in a plan row first (a DESIGN.md change)"
)


class Design(NamedTuple):
    families: frozenset[str]
    colours: dict[str, str]


def read_design(text: str | None) -> Design | None:
    """The font families and solid colours of the DESIGN.md front matter, read line by line so that a quick check needs no YAML parser."""
    front = FRONT_MATTER.match(text or "")
    if not front:
        return None
    families: set[str] = set()
    colours: dict[str, str] = {}
    group = ""
    for line in front[1].splitlines():
        if top := GROUP_LINE.match(line):
            group = top[1]
        elif family := FAMILY_LINE.match(line):
            families |= {
                plain_name(first_family(part))
                for part in family[1].strip("\"'").split(",")
            }
        elif group == "colors" and (entry := ENTRY_LINE.match(line)):
            solid = [value for value in colours_in(entry[2]) if value.endswith("ff")]
            if solid:
                colours[plain_name(entry[1])] = solid[0][:6]
    return Design(frozenset(families - GENERIC), colours)


def luminance(colour: tuple[float, ...]) -> float:
    def channel(value: float) -> float:
        value /= 255
        return value / 12.92 if value <= 0.03928 else ((value + 0.055) / 1.055) ** 2.4

    red, green, blue = (channel(value) for value in colour)
    return 0.2126 * red + 0.7152 * green + 0.0722 * blue


def rgb(colour: str) -> tuple[float, ...]:
    return tuple(float(int(colour[at : at + 2], 16)) for at in (0, 2, 4))


def contrast(text: str, background: str, alpha: float) -> float:
    ground = rgb(background)
    blended = tuple(
        value * alpha + under * (1 - alpha) for value, under in zip(rgb(text), ground)
    )
    light, dark = sorted((luminance(blended), luminance(ground)), reverse=True)
    return (light + 0.05) / (dark + 0.05)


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


def class_list(line: str, at: int) -> str:
    """The quoted text of the line that holds the position; outside a quote (an `@apply` line) the whole line."""
    return next(
        (hit[2] for hit in STRING.finditer(line) if hit.start() <= at < hit.end()), line
    )


def alpha_of(amount: str) -> float:
    inner = amount.strip("[]")
    return (
        float(inner[:-1]) / 100
        if inner.endswith("%")
        else (float(inner) if amount.startswith("[") else float(inner) / 100)
    )


def faint_findings(
    name: str, code: str, design: Design, lines: set[int] | None
) -> list[str]:
    found: list[str] = []
    for number, line in enumerate(code.splitlines(), 1):
        if "text-" not in line or "/" not in line:
            continue
        if lines is not None and number not in lines:
            continue
        for hit in FAINT_TEXT.finditer(line):
            token = plain_name(hit[1])
            alpha = alpha_of(hit[2])
            if TEXT_SIZE.fullmatch(hit[1]) or token not in design.colours or alpha > 1:
                continue
            classes = CLASS_WORD.findall(class_list(line, hit.start()))
            small = any(
                word.rsplit(":", 1)[-1].split("/")[0] in SMALL_TEXT for word in classes
            )
            need = 4.5 if small else 3.0
            best = max(
                (
                    contrast(design.colours[token], ground, alpha)
                    for key, ground in design.colours.items()
                    if key != token
                ),
                default=need,
            )
            if best < need:
                found.append(
                    f"{name}:{number}: faint text ({hit[0]}) reads at best {best:.2f}:1 "
                    f"on the DESIGN.md colours, under {need:g}:1. "
                    f"Use a solid DESIGN.md text colour, or ask the person and record their yes "
                    f"in a plan row first (a DESIGN.md change)"
                )
    return found


def file_findings(
    name: str, text: str, design: Design, lines: set[int] | None = None
) -> list[str]:
    """The font and faint text findings of one UI file; `lines` limits them to the added lines."""
    from ui_rules import is_theme_path

    if (
        not name.endswith(FONT_SUFFIXES)
        or is_theme_path(name)
        or exemption(name, text) in ("pdf", "email")
    ):
        return []
    code = blanked(text)
    found = font_findings(name, code, design, lines) if design.families else []
    if not name.endswith(".dart"):
        found += faint_findings(name, code, design, lines)
    return list(dict.fromkeys(found))


def whole_findings(
    texts: dict[str, str], names: list[str], design_text: str | None
) -> list[str]:
    design = read_design(design_text)
    if design is None:
        return []
    return [hit for name in names for hit in file_findings(name, texts[name], design)]
