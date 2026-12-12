"""Which template title of a test call a plan name fits; loaded only when a name is not found as a quoted name, so a normal run compiles no regex for it."""

import re

TEMPLATE_LITERAL = re.compile(
    r"(?<![\w.$])(?:test|it|testWidgets|specify)(?:\.concurrent)?\(\s*"
    r"([\"'`])((?:(?!\1)[^\\$\n]|\\.|\$(?!\{)|\$\{[^}\n]*\})*)\1"
)
TEMPLATE_HOLE = re.compile(r"\$\{[^}\n]*\}")


def template_end(text: str, name: str, at: int) -> int | None:
    """Where the one template title that `name` fits ends, each `${...}` taking any text; None when no pattern, or two different patterns, fit, and a pattern with no fixed text fits none."""
    fits: dict[str, int] = {}
    for found in TEMPLATE_LITERAL.finditer(text, at):
        parts = TEMPLATE_HOLE.split(found[2])
        if (
            len(parts) > 1
            and "".join(parts).strip()
            and re.fullmatch(".*".join(map(re.escape, parts)), name)
        ):
            fits.setdefault(found[2], found.end())
    return next(iter(fits.values())) if len(fits) == 1 else None
