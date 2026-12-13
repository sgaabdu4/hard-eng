"""A utility class that replaces an inline style loses to an unlayered rule of another class on the same element, since Tailwind puts every utility in a layer."""

from pathlib import Path

import pytest
import ui_whole
from test_ui_rules import theme_repo

LINE = '<div className="card p-2" />'
LOST = "src/Card.tsx:1: `p-2` sets padding, but the unlayered `.card` rule in src/app/overrides.css sets it too"


GLOBALS = '@import "tailwindcss";\n@import "./overrides.css";\n'


def lost(
    tmp_path: Path, overrides: str, line: str = LINE, globals_css: str = GLOBALS
) -> list[str]:
    root = theme_repo(
        tmp_path,
        globals_css,
        "src/Card.tsx",
        '<div className="card" style={{ padding: "8px" }} />\n',
        f"{line}\n",
        extra={"src/app/overrides.css": overrides},
    )
    from whole_project import listed_names, text_files

    found = ui_whole.ui_findings_whole(
        root, text_files(root, listed_names(root)), ["src/**"], []
    )
    return [item for item in found if "unlayered" in item]


def test_a_utility_that_an_unlayered_rule_overrides_is_refused(
    tmp_path: Path,
) -> None:
    [finding] = lost(tmp_path, ".card {\n  padding: 24px;\n}\n")
    assert finding.startswith(LOST)
    assert "@layer components" in finding


def test_a_rule_that_overrides_one_side_names_that_side(tmp_path: Path) -> None:
    [finding] = lost(tmp_path, ".card {\n  padding-top: 0;\n}\n")
    assert "sets padding-top too" in finding
    assert "so `p-2` does not set padding-top." in finding


@pytest.mark.parametrize(
    "overrides",
    [
        "@layer components {\n  .card {\n    padding: 24px;\n  }\n}\n",
        ".card {\n  margin: 24px;\n}\n",
    ],
    ids=["a-layered-rule", "another-property"],
)
def test_a_utility_that_still_wins_is_kept(tmp_path: Path, overrides: str) -> None:
    assert lost(tmp_path, overrides) == []


@pytest.mark.parametrize(
    ("overrides", "line", "globals_css"),
    [
        (
            ".card {\n  padding-top: 24px;\n}\n",
            '<div className="card px-4" />',
            GLOBALS,
        ),
        (
            ".card {\n  padding: 24px;\n}\n",
            LINE,
            '@import "tailwindcss";\n@import "./overrides.css" layer(components);\n',
        ),
        (".card {\n  margin: 24px;\n}\n", '<div className="card my-card" />', GLOBALS),
        (".sidebar {\n  .card {\n    padding: 0;\n  }\n}\n", LINE, GLOBALS),
        ("@media print {\n  .card {\n    padding: 0;\n  }\n}\n", LINE, GLOBALS),
        (
            ".card {\n  @media print {\n    color: black;\n    padding: 0;\n  }\n}\n",
            LINE,
            GLOBALS,
        ),
        (".card {\n  padding: 24px;\n}\n", '<div data-class="card p-2" />', GLOBALS),
        (
            ".card {\n  padding: 24px;\n}\n",
            LINE,
            '@import "tailwindcss" important;\n@import "./overrides.css";\n',
        ),
        (
            ".card {\n  padding-left: 24px;\n}\n",
            '<div className="card ps-4" />',
            GLOBALS,
        ),
    ],
    ids=[
        "another-side",
        "a-layered-import",
        "a-class-name-with-no-scale-step",
        "a-nested-rule",
        "a-print-only-rule",
        "a-print-block-inside-the-class-rule",
        "a-data-attribute",
        "an-important-utility-build",
        "a-start-side-and-a-left-side",
    ],
)
def test_a_utility_that_shares_no_side_layer_or_scale_is_kept(
    tmp_path: Path, overrides: str, line: str, globals_css: str
) -> None:
    assert lost(tmp_path, overrides, line, globals_css) == []
