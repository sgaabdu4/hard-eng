"""Issue 1036: each exempt file kind skips exactly the whole-project UI checks that its rule sentence in ui.md names."""

import re
from pathlib import Path

import pytest
from test_ui_single_source import build, reindex
from whole_project import validate_whole_project

UI_MD = Path(__file__).parents[1] / ".agents/skills/codebase-design/references/ui.md"
THEME = '@theme {\n  --color-brand: #123456;\n  --color-paper: #ffffff;\n  --spacing-3: 12px;\n  --font-body: "Inter";\n}\n'
KINDS = {
    "screen": (
        "",
        "Plain.tsx",
        "export const Plain = () => (\n  <main>\n{body}\n  </main>\n);\n",
    ),
    "pdf": (
        "A PDF builder",
        "Invoice.tsx",
        (
            'import { Document } from "@react-pdf/renderer";\n'
            "export const Invoice = () => (\n  <Document>\n{body}\n  </Document>\n);\n"
        ),
    ),
    "email": (
        "An email template",
        "Welcome.tsx",
        (
            'import { Html } from "@react-email/components";\n'
            "export const Welcome = () => (\n  <Html>\n{body}\n  </Html>\n);\n"
        ),
    ),
    "standalone": (
        "A standalone page",
        "callback.ts",
        "export const page = `<!doctype html>\n<html><body>\n{body}\n</body></html>`;\n",
    ),
    "server": (
        "a route handler",
        "pages/api/notify.ts",
        "export const POST = () => new Response(`\n{body}\n`);\n",
    ),
    "image": (
        "image code",
        "Share.tsx",
        (
            'import { ImageResponse } from "next/og";\n'
            "export const share = () => new ImageResponse(\n  <div>\n{body}\n  </div>\n);\n"
        ),
    ),
}
CHECKS = {
    "typed value": (
        "all typed values",
        '    <p className="text-[#abcdef]">x</p>',
        '<p style="color: #abcdef">x</p>',
        "a colour typed in the file",
    ),
    "typed value that matches a token": (
        "typed values that match a token by value",
        '    <p className="text-[#123456]">x</p>',
        '<p style="color: #123456">x</p>',
        "a colour typed in the file",
    ),
    "base element": (
        "base elements",
        "    <button>Go</button>",
        "<button>Go</button>",
        "a base element",
    ),
    "component file outside ui_paths": (
        "the component file rule",
        "    <p>x</p>",
        "",
        "a component file outside ui_paths",
    ),
    "page-made box": (
        "page-made boxes",
        '    <div className="rounded-lg border bg-white">x</div>',
        '<div class="rounded-lg border bg-white">x</div>',
        "box",
    ),
    "screen styling": (
        "screen styling",
        '    <p className="px-4 py-2">x</p>',
        '<p class="px-4 py-2">x</p>',
        "a screen uses utility classes",
    ),
    "disclosure toggle": (
        "disclosure toggles",
        "    <details><summary>More</summary>x</details>",
        "<details><summary>More</summary>x</details>",
        "a hand-made disclosure toggle",
    ),
    "font family": (
        "the font and faint text rules",
        '    <p className="font-[Fancy]">x</p>',
        '<p style="font-family: Fancy">x</p>',
        "font family Fancy is not in DESIGN.md",
    ),
    "faint text": (
        "the font and faint text rules",
        '    <p className="text-c0/10 text-sm">x</p>',
        '<p class="text-c0/10 text-sm">x</p>',
        "faint text",
    ),
}
EVERY_CHECK = set(CHECKS)
EXEMPT: dict[str, set[str]] = {
    "screen": set(),
    "pdf": EVERY_CHECK,
    "email": EVERY_CHECK - {"typed value", "component file outside ui_paths"},
    "standalone": {
        "typed value that matches a token",
        "page-made box",
        "screen styling",
        "disclosure toggle",
    },
}
EXEMPT["server"] = EXEMPT["image"] = EXEMPT["standalone"]
ROWS = [
    (kind, check)
    for kind in KINDS
    for check in CHECKS
    if CHECKS[check][2] or not KINDS[kind][1].endswith(".ts")
]


def kind_sentence(start: str) -> str:
    text = " ".join(UI_MD.read_text().split())
    found = re.search(re.escape(start) + r".*?\.(?=\s|$)", text) if start else None
    return found[0] if found else ""


def findings(tmp_path: Path, name: str, text: str) -> list[str]:
    root = build(tmp_path, "web-fixed")
    (root / "src/theme/tokens.css").write_text(THEME)
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text(text)
    reindex(root)
    try:
        validate_whole_project(root)
    except ValueError as error:
        return [line for line in str(error).splitlines() if name in line]
    return []


@pytest.mark.parametrize(("kind", "check"), ROWS)
def test_each_exempt_kind_skips_the_checks_its_rule_sentence_names(
    tmp_path: Path, kind: str, check: str
) -> None:
    """HE-UI-SOURCE (#1036): the rule text and the code agree for each kind and check, so an agent can predict the result from ui.md; a `.ts` standalone page is no component file, so that row has no standalone case."""
    start, base, template = KINDS[kind]
    phrase, jsx, html, words = CHECKS[check]
    folder = "app" if check == "component file outside ui_paths" else "src/screens"
    name = f"{folder}/{base}"
    body = html if name.endswith(".ts") else jsx
    found = findings(tmp_path, name, template.replace("{body}", body))
    exempt = check in EXEMPT[kind]
    assert (not any(words in line for line in found)) is exempt, found
    sentence = kind_sentence(start)
    named = phrase in sentence or (
        check == "typed value that matches a token" and "all typed values" in sentence
    )
    assert named is exempt, sentence


@pytest.mark.parametrize(
    ("lead", "found"),
    [("import 'package:pdf/widgets.dart' as pw;\n", False), ("", True)],
    ids=["dart-pdf-builder", "dart-screen"],
)
def test_a_dart_pdf_builder_skips_screen_styling(
    tmp_path: Path, lead: str, found: bool
) -> None:
    from test_ui_single_source import flutter_root

    root = flutter_root(tmp_path, "flutter-fixed")
    name = "app/lib/screens/report.dart"
    (root / name).write_text(
        lead
        + "pw.Widget report() {\n  return pw.Padding(padding: pw.EdgeInsets.all(28), child: pw.Text('x'));\n}\n"
    )
    reindex(root)
    try:
        validate_whole_project(root)
        lines: list[str] = []
    except ValueError as error:
        lines = [line for line in str(error).splitlines() if name in line]
    assert any("a screen sets direct styling" in line for line in lines) is found
