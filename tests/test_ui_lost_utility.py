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
    found = ui_whole.ui_findings_whole(
        root, {"src/Card.tsx": f"{line}\n"}, ["src/**"], []
    )
    return [item for item in found if "unlayered" in item]


def test_a_utility_that_an_unlayered_rule_overrides_is_refused(
    tmp_path: Path,
) -> None:
    [finding] = lost(tmp_path, ".card {\n  padding: 24px;\n}\n")
    assert finding.startswith(LOST)
    assert "@layer components" in finding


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
    ],
    ids=["another-side", "a-layered-import", "a-class-name-with-no-scale-step"],
)
def test_a_utility_that_shares_no_side_layer_or_scale_is_kept(
    tmp_path: Path, overrides: str, line: str, globals_css: str
) -> None:
    assert lost(tmp_path, overrides, line, globals_css) == []
