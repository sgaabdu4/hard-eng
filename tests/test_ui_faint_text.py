"""HE-UI-SOURCE: a see-through text colour must still read on a background of DESIGN.md."""

from pathlib import Path

import pytest
import ui_whole
from comments import validate_suppressions
from conftest import init
from test_ui_design_fonts import DESIGN, add, project
from ui_library import expected_index, index_text

NIGHT = DESIGN.replace(
    "  paper: '#FFFFFF'\n", "  paper: '#FFFFFF'\n  night: '#0B1020'\n"
)
FAINT = {
    "small-60": ('<p className="text-sm text-ink/60">Hi</p>;\n', "3.53:1", "4.5:1"),
    "variant-base": (
        '<p className="md:text-ink/60 text-base">Hi</p>;\n',
        "3.53:1",
        "4.5:1",
    ),
    "large-40": ('<p className="text-lg text-ink/40">Hi</p>;\n', "2.17:1", "3:1"),
    "no-size-40": ('<p className="text-ink/40">Hi</p>;\n', "2.17:1", "3:1"),
    "bracket": ('<p className="text-xs text-ink/[0.4]">Hi</p>;\n', "2.17:1", "4.5:1"),
    "apply": ("p { @apply text-ink/60 text-sm; }\n", "3.53:1", "4.5:1"),
}
READS = {
    "small-70": '<p className="text-sm text-ink/70">Hi</p>;\n',
    "large-60": '<p className="text-lg text-ink/60">Hi</p>;\n',
    "no-size-60": '<p className="text-ink/60">Hi</p>;\n',
    "not-a-design-colour": '<p className="text-sm text-black/40">Hi</p>;\n',
    "line-height": '<p className="text-ink text-sm/6">Hi</p>;\n',
    "solid": '<p className="text-sm text-ink">Hi</p>;\n',
    "size-in-another-list": '<p className="text-sm"><b className="text-ink/60">Hi</b></p>;\n',
}


def refused(root: Path) -> str:
    with pytest.raises(ValueError, match="HE-UI-SOURCE") as error:
        validate_suppressions(root, "HEAD")
    return str(error.value)


@pytest.mark.parametrize("form", list(FAINT), ids=list(FAINT))
def test_faint_text_that_reads_on_no_design_md_background_is_refused(
    tmp_path: Path, form: str
) -> None:
    """HE-UI-SOURCE: the best blend on any DESIGN.md colour is under 4.5:1 with a small size in the class list, or under 3:1 otherwise; both ways out are named."""
    line, ratio, limit = FAINT[form]
    name = "src/app.css" if form == "apply" else "src/Card.tsx"
    root = project(tmp_path, {})
    add(root, name, line)
    message = refused(root)
    assert f"{name}:1:" in message
    assert f"reads at best {ratio}" in message
    assert f"under {limit}" in message
    assert "solid DESIGN.md text colour" in message
    assert "record their yes" in message


@pytest.mark.parametrize("form", list(READS), ids=list(READS))
def test_faint_text_that_reads_on_a_design_md_background_passes(
    tmp_path: Path, form: str
) -> None:
    """HE-UI-SOURCE: a blend that reaches its limit, a token that is no DESIGN.md colour, a line height and a solid colour are not faint text."""
    root = project(tmp_path, {})
    add(root, "src/Card.tsx", READS[form])
    assert "src/Card.tsx" in validate_suppressions(root, "HEAD")


def test_faint_text_that_reads_on_one_design_md_background_passes(
    tmp_path: Path,
) -> None:
    """HE-UI-SOURCE: pale text on a dark DESIGN.md colour reads, so it fails on no background that the project can use."""
    root = project(tmp_path, {}, NIGHT)
    add(root, "src/Card.tsx", '<p className="text-sm text-paper/60">Hi</p>;\n')
    assert "src/Card.tsx" in validate_suppressions(root, "HEAD")


def test_the_whole_project_check_lists_old_faint_text_lines(tmp_path: Path) -> None:
    """HE-UI-SOURCE: the full check lists a faint line that was there before the change, under the rule, so the debt record can hold it."""
    init(tmp_path / "app")
    old = 'export const Card = () => <p className="text-sm text-ink/60">Hi</p>;\n'
    texts = {"DESIGN.md": DESIGN, "src/ui/Card.tsx": old}
    texts["UI-LIBRARY.md"] = index_text(
        texts,
        ["src/ui/*"],
        {
            entry: dict.fromkeys(parts, "a part")
            for entry, parts in expected_index(texts, ["src/ui/*"]).items()
        },
    )
    listed = ui_whole.ui_findings_whole(
        tmp_path / "app", texts, ["src/**"], ["src/ui/*"]
    )
    assert any(
        line.startswith("src/ui/Card.tsx:1:") and "faint text" in line
        for line in listed
    )
