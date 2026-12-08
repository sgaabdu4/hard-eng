"""The scale contract: a project with `ui_paths` declares `spacing` and `rounded` in DESIGN.md, and its component specs use that scale."""

import json
from pathlib import Path

import pytest
from conftest import SOURCE, init
from test_ui_single_source import POLICY, build, refusal
from ui_tokens import layout_findings
from whole_project import validate_whole_project

TEMPLATES = SOURCE / ".agents/skills/he/templates"
COLOURS = "colors:\n  brand: '#123456'\n"
SPACING = "spacing:\n  md: 12px\n"
SQUARE = "rounded:\n  none: 0px\n"
LAYOUT = (
    "layout:\n  content_max: 1200px\n  list: card\n  detail: dialog\n  form: beside\n"
)


def scale_project(tmp_path: Path, front: str) -> Path:
    root = build(tmp_path, "web-fixed")
    (root / "DESIGN.md").write_text(f"---\n{front}---\n\n# Fixture\n")
    return root


def test_a_ui_project_without_a_rounded_group_fails(tmp_path: Path) -> None:
    root = scale_project(tmp_path, COLOURS + SPACING)
    assert "DESIGN.md has no `rounded` group" in refusal(root)
    root = scale_project(tmp_path / "second", COLOURS + SQUARE)
    assert "DESIGN.md has no `spacing` group" in refusal(root)


def test_omitted_rounded_does_not_meet_the_contract(tmp_path: Path) -> None:
    root = scale_project(tmp_path, COLOURS + SPACING + "omitted:\n  - rounded\n")
    assert "DESIGN.md has no `rounded` group" in refusal(root)


def test_a_project_without_ui_paths_needs_no_scale(tmp_path: Path) -> None:
    root = tmp_path / "plain"
    init(root)
    (root / "README.md").write_text("no screens here\n")
    (root / "DESIGN.md").write_text(f"---\n{COLOURS}---\n\n# Plain\n")
    (root / "hard-eng.gates.json").write_text(
        json.dumps({"shipping": POLICY | {"ui_paths": [], "ui_library": []}})
    )
    validate_whole_project(root)


def test_a_square_design_with_rounded_none_passes(tmp_path: Path) -> None:
    validate_whole_project(scale_project(tmp_path, COLOURS + SPACING + SQUARE + LAYOUT))


def test_a_component_padding_off_the_scale_fails(tmp_path: Path) -> None:
    components = (
        "components:\n  button-primary:\n    rounded: '{rounded.none}'\n    padding: 14px\n"
        "  card:\n    padding:\n      x: 18px\n"
    )
    message = refusal(
        scale_project(tmp_path, COLOURS + SPACING + SQUARE + LAYOUT + components)
    )
    assert (
        "the DESIGN.md component button-primary padding 14px is off the spacing scale"
        in message
    )
    assert (
        "the DESIGN.md component card padding 18px is off the spacing scale" in message
    )


def test_a_component_with_token_references_passes(tmp_path: Path) -> None:
    components = (
        "components:\n  button-primary:\n    rounded: '{rounded.none}'\n    padding: '{spacing.md}'\n"
        "  card:\n    padding: 12px\n"
    )
    validate_whole_project(
        scale_project(tmp_path, COLOURS + SPACING + SQUARE + LAYOUT + components)
    )


def test_the_finding_prints_the_group_from_the_token_files(tmp_path: Path) -> None:
    root = scale_project(tmp_path, COLOURS + SPACING)
    with (root / "src/theme/tokens.css").open("a") as tokens:
        tokens.write("@theme {\n  --radius-lg: 12px;\n  --radius-md: 8px;\n}\n")
    assert "rounded:\n  md: 8px\n  lg: 12px" in refusal(root)


def test_the_template_names_the_required_groups() -> None:
    template = (TEMPLATES / "DESIGN.md").read_text()
    assert (
        "With `shipping.ui_paths` set, `python3 .hooks/hard-eng.py check` requires a `spacing:` group and a `rounded:` group"
        in template
    )
    shapes = template.partition("## Shapes")[2].partition("\n## ")[0]
    assert "outer radius minus" in shapes


@pytest.mark.parametrize(
    ("form", "found"),
    [
        ("dialog", []),
        ("modal", ["DESIGN.md layout.form must be beside, above or dialog"]),
    ],
)
def test_a_form_that_opens_in_a_dialog_is_a_layout_choice(
    form: str, found: list[str]
) -> None:
    """An app whose add and edit forms open in a modal dialog over the list writes `form: dialog`; another word still fails."""
    layout = {"content_max": "1200px", "list": "card", "detail": "dialog"}
    assert layout_findings({"layout": layout | {"form": form}}) == found
    assert "form (beside, above or dialog)" in layout_findings({})[0]
    template = (TEMPLATES / "DESIGN.md").read_text()
    assert "`form` (`beside` or `above` the list, or `dialog` over it)" in template


def test_no_scaffold_template_sets_ui_paths() -> None:
    for template in TEMPLATES.glob("hard-eng.*.json"):
        shipping = json.loads(template.read_text()).get("shipping", {})
        assert not shipping.get("ui_paths"), template.name
