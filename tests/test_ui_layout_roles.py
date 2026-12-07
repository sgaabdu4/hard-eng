"""HE-UI-SOURCE: fixed layout roles, no page-made boxes, duplicate box copies and DESIGN.md layout group."""

import json
from pathlib import Path

from conftest import SOURCE, init
from test_ui_single_source import POLICY, build, refusal
from ui_library import role_findings
from whole_project import validate_whole_project

COLOURS = "colors:\n  brand: '#123456'\n"
SPACING = "spacing:\n  md: 12px\n"
SQUARE = "rounded:\n  none: 0px\n"
LAYOUT = (
    "layout:\n  content_max: 1200px\n  list: card\n  detail: dialog\n  form: beside\n"
)


def layout_project(tmp_path: Path, front: str) -> Path:
    root = build(tmp_path, "web-fixed")
    (root / "DESIGN.md").write_text(f"---\n{front}---\n\n# Fixture\n")
    return root


def test_duplicate_layout_roles_in_library_fail() -> None:
    for pair, role in (
        (["PageFrame", "Page"], "page frame"),
        (["Card", "InfoCard"], "card"),
        (["ListCard", "TableListCard"], "list card"),
        (["FormCard", "EditFormCard"], "form card"),
        (["SplitView", "SidePanel"], "list with side panel"),
        (["DetailDialog", "DetailModal"], "detail dialog"),
    ):
        found = role_findings(pair)
        assert len(found) == 1, (pair, found)
        assert role in found[0]
        for name in pair:
            assert name in found[0]


def test_compound_subparts_and_distinct_layout_roles_pass() -> None:
    parts = [
        "PageFrame",
        "PageHeader",
        "Card",
        "CardHeader",
        "CardContent",
        "CardFooter",
        "ListCard",
        "FormCard",
        "SplitView",
        "SidePanelHeader",
        "DetailDialog",
        "DetailDialogHeader",
    ]
    assert role_findings(parts) == []


def test_page_made_css_box_and_page_width_limit_outside_library_fail(
    tmp_path: Path,
) -> None:
    root = layout_project(tmp_path, COLOURS + SPACING + SQUARE + LAYOUT)
    (root / "src/pages").mkdir(exist_ok=True)
    (root / "src/pages/orders.module.css").write_text(
        ".page {\n"
        "  max-width: var(--content-max);\n"
        "  margin: 0 auto;\n"
        "}\n"
        ".summaryCard {\n"
        "  background: var(--brand);\n"
        "  border-radius: var(--radius-none);\n"
        "  border: 1px solid var(--brand);\n"
        "}\n"
    )
    message = refusal(root)
    assert "orders.module.css:1:" in message
    assert "orders.module.css:5:" in message
    assert message.count("make it a library part") >= 2


def test_page_made_tailwind_box_and_width_limit_outside_library_fail(
    tmp_path: Path,
) -> None:
    root = layout_project(tmp_path, COLOURS + SPACING + SQUARE + LAYOUT)
    (root / "src/pages").mkdir(exist_ok=True)
    (root / "src/pages/Orders.tsx").write_text(
        "export function Orders() {\n"
        '  return <main className="mx-auto max-w-6xl">'
        '<div className="bg-surface rounded-md border border-line p-4">Hi</div>'
        "</main>;\n"
        "}\n"
    )
    message = refusal(root)
    assert "Orders.tsx:2:" in message
    assert "make it a library part" in message


def test_page_made_inline_style_box_and_width_limit_outside_library_fail(
    tmp_path: Path,
) -> None:
    root = layout_project(tmp_path, COLOURS + SPACING + SQUARE + LAYOUT)
    (root / "src/pages").mkdir(exist_ok=True)
    (root / "src/pages/Inline.tsx").write_text(
        "const pageStyle = { maxWidth: 'var(--content-max)' };\n"
        "export function Inline() {\n"
        "  return <main style={pageStyle}>\n"
        "    <div style={{ backgroundColor: 'var(--surface)', borderRadius: 'var(--radius-md)', boxShadow: 'var(--shadow-sm)' }} />\n"
        "  </main>;\n"
        "}\n"
    )
    message = refusal(root)
    assert "Inline.tsx:1:" in message
    assert "Inline.tsx:4:" in message
    assert message.count("make it a library part") >= 2


def test_duplicate_painted_box_definitions_anywhere_fail_as_copies(
    tmp_path: Path,
) -> None:
    root = layout_project(tmp_path, COLOURS + SPACING + SQUARE + LAYOUT)
    (root / "src/ui/boxes.css").write_text(
        ".card {\n"
        "  background: var(--surface);\n"
        "  border: 1px solid var(--border);\n"
        "  border-radius: var(--radius-md);\n"
        "}\n"
        ".panel {\n"
        "  background: var(--surface);\n"
        "  border: 1px solid var(--border);\n"
        "  border-radius: var(--radius-md);\n"
        "}\n"
    )
    message = refusal(root)
    assert "boxes.css" in message
    assert "copy" in message.lower() or "copies" in message.lower()


def test_non_box_styles_and_distinct_library_boxes_pass(tmp_path: Path) -> None:
    root = layout_project(tmp_path, COLOURS + SPACING + SQUARE + LAYOUT)
    (root / "src/pages").mkdir(exist_ok=True)
    (root / "src/pages/plain.css").write_text(
        ".band { background: var(--surface); }\n"
        ".flat { background: var(--surface); border: none; border-radius: 0; }\n"
        ".clear { background: transparent; border-radius: var(--radius-md); }\n"
        "img { max-width: 100%; }\n"
    )
    from ui_library import box_findings

    plain_tsx = (
        "export function Plain() {\n"
        '  return <div className="bg-surface max-w-full">'
        '<span className="max-w-xs bg-transparent rounded-md">ok</span>'
        "</div>;\n"
        "}\n"
    )
    assert (
        box_findings(
            {"src/pages/Plain.tsx": plain_tsx},
            ["src/pages/Plain.tsx"],
            ["src/ui/*"],
            set(),
            set(),
        )
        == []
    )
    (root / "src/ui/boxes.css").write_text(
        ".card {\n"
        "  background: var(--surface);\n"
        "  border: 1px solid var(--border);\n"
        "  border-radius: var(--radius-md);\n"
        "}\n"
        ".card:hover {\n"
        "  background: var(--surface);\n"
        "  border: 1px solid var(--border);\n"
        "  border-radius: var(--radius-md);\n"
        "}\n"
        ".elevated {\n"
        "  background: var(--surface);\n"
        "  border-radius: var(--radius-md);\n"
        "  box-shadow: var(--shadow-md);\n"
        "}\n"
    )
    validate_whole_project(root)


def test_keyframe_steps_are_not_boxes_or_copies(tmp_path: Path) -> None:
    root = layout_project(tmp_path, COLOURS + SPACING + SQUARE + LAYOUT)
    shimmer = (
        "@keyframes shimmer {\n"
        "  0% {\n"
        "    background: var(--surface);\n"
        "    box-shadow: var(--shadow-md);\n"
        "    border-radius: var(--radius-md);\n"
        "  }\n"
        "  100% {\n"
        "    background: var(--surface);\n"
        "    box-shadow: var(--shadow-md);\n"
        "    border-radius: var(--radius-md);\n"
        "  }\n"
        "}\n"
    )
    (root / "src/ui/motion.css").write_text(shimmer)
    (root / "src/pages").mkdir(exist_ok=True)
    (root / "src/pages/loading.css").write_text(shimmer.replace("shimmer", "pulse"))
    validate_whole_project(root)


def test_design_md_layout_group_missing_or_partial_or_invalid_fails(
    tmp_path: Path,
) -> None:
    missing = refusal(layout_project(tmp_path / "a", COLOURS + SPACING + SQUARE))
    assert "layout" in missing
    for key in ("content_max", "list", "detail", "form"):
        assert key in missing

    partial = refusal(
        layout_project(
            tmp_path / "b",
            COLOURS
            + SPACING
            + SQUARE
            + "layout:\n  content_max: 1200px\n  list: card\n",
        )
    )
    assert "detail" in partial
    assert "form" in partial
    assert "content_max" not in partial

    invalid = refusal(
        layout_project(
            tmp_path / "c",
            COLOURS
            + SPACING
            + SQUARE
            + "layout:\n  content_max: auto\n  list: grid\n  detail: modal\n  form: below\n",
        )
    )
    assert "content_max" in invalid
    assert "list" in invalid
    assert "detail" in invalid
    assert "form" in invalid


def test_design_md_layout_group_valid_variants_and_no_ui_paths_pass(
    tmp_path: Path,
) -> None:
    alt_layout = (
        "layout:\n  content_max: 960px\n  list: bare\n  detail: page\n  form: above\n"
    )
    validate_whole_project(
        layout_project(tmp_path / "a", COLOURS + SPACING + SQUARE + alt_layout)
    )
    with_token = layout_project(tmp_path / "b", COLOURS + SPACING + SQUARE + LAYOUT)
    with (with_token / "src/theme/tokens.css").open("a") as tokens:
        tokens.write("@theme {\n  --content-max: 1200px;\n}\n")
    validate_whole_project(with_token)

    plain = tmp_path / "c"
    init(plain)
    (plain / "README.md").write_text("no screens\n")
    (plain / "DESIGN.md").write_text(f"---\n{COLOURS}---\n\n# Plain\n")
    (plain / "hard-eng.gates.json").write_text(
        json.dumps({"shipping": POLICY | {"ui_paths": [], "ui_library": []}})
    )
    validate_whole_project(plain)


def test_design_template_names_layout_group() -> None:
    template = (SOURCE / ".agents/skills/he/templates/DESIGN.md").read_text()
    assert "layout:" in template
    for key in ("content_max", "list", "detail", "form"):
        assert key in template
