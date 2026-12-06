"""The part of the design documents that the look reviewer judges: the DESIGN.md text without its front matter. The full check owns the token values and the UI library index."""

import re

DESIGN_HEAD = "### DESIGN.md\n"
FRONT_MATTER = re.compile(r"\A---\n.*?\n---\n", re.DOTALL)


def judged_part(design: str) -> str:
    """The DESIGN.md section of the joined design text, without its front matter; the UI-LIBRARY.md section is left out."""
    if not design.startswith(DESIGN_HEAD):
        return ""
    body = design.removeprefix(DESIGN_HEAD).partition("\n\n### UI-LIBRARY.md\n")[0]
    return FRONT_MATTER.sub("", body + "\n", count=1).strip()
