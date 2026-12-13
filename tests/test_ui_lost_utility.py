"""A utility class that replaces an inline style loses to an unlayered rule of another class on the same element, since Tailwind puts every utility in a layer."""

from pathlib import Path

import pytest
import ui_rules
from test_ui_rules import theme_repo

LINE = '<div className="card p-2" />'
LOST = "src/Card.tsx:1: `p-2` sets padding, but the unlayered `.card` rule in src/app/overrides.css sets it too"


def lost(tmp_path: Path, overrides: str) -> list[str]:
    root = theme_repo(
        tmp_path,
        '@import "tailwindcss";\n@import "./overrides.css";\n',
        "src/Card.tsx",
        '<div className="card" style={{ padding: "8px" }} />\n',
        f"{LINE}\n",
        extra={"src/app/overrides.css": overrides},
    )
    return [
        item
        for item in ui_rules.ui_findings(root, {"src/Card.tsx": [(1, LINE)]})
        if "unlayered" in item
    ]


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
