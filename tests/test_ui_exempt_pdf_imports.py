"""HE-UI-SOURCE: a file that uses a value it imports from a local PDF module is PDF code too, one import away and no further."""

from pathlib import Path

from test_ui_exempt_server_image import project, screen_findings

THEME = (
    'import { StyleSheet } from "@react-pdf/renderer";\n'
    "export const theme = StyleSheet.create({ brand: { padding: 8 } });\n"
)
BRAND = (
    'import { theme } from "./theme";\n'
    "export function Brand({ pdf }) {\n"
    "  return <pdf.View style={theme.brand}>Hi</pdf.View>;\n"
    "}\n"
)
SCREEN = (
    'import { Brand } from "../pdf/brand";\n'
    "export default function Page() {\n"
    "  return <div style={{ color: 'red' }}><Brand /></div>;\n"
    "}\n"
)


def test_a_part_that_uses_a_local_pdf_module_value_is_pdf_code(
    tmp_path: Path,
) -> None:
    root = project(tmp_path, {"lib/pdf/theme.ts": THEME, "lib/pdf/brand.tsx": BRAND})
    assert screen_findings(root, "lib/pdf/brand.tsx") == []


def test_a_screen_two_imports_away_from_the_pdf_module_is_still_judged(
    tmp_path: Path,
) -> None:
    files = {
        "lib/pdf/theme.ts": THEME,
        "lib/pdf/brand.tsx": BRAND,
        "lib/app/page.tsx": SCREEN,
    }
    root = project(tmp_path, files)
    assert any(
        "a screen sets a style prop" in line
        for line in screen_findings(root, "lib/app/page.tsx")
    )
