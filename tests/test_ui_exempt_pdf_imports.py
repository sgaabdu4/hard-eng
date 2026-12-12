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


def test_a_local_pdf_part_with_its_own_font_gets_no_screen_font_finding(
    tmp_path: Path,
) -> None:
    brand = BRAND.replace(
        "style={theme.brand}", 'style={[theme.brand, { fontFamily: "Courier" }]}'
    )
    root = project(tmp_path, {"lib/pdf/theme.ts": THEME, "lib/pdf/brand.tsx": brand})
    (root / "DESIGN.md").write_text(
        "---\ncolors:\n  ink: '#111111'\nspacing:\n  none: 0px\n"
        "typography:\n  body:\n    fontFamily: Source Serif\n---\n# Fixture\n"
    )
    assert screen_findings(root, "lib/pdf/brand.tsx") == []


def test_a_part_that_spreads_a_local_pdf_module_value_is_pdf_code(
    tmp_path: Path,
) -> None:
    brand = BRAND.replace(
        "style={theme.brand}", "style={{ ...theme.brand, margin: 4 }}"
    )
    root = project(tmp_path, {"lib/pdf/theme.ts": THEME, "lib/pdf/brand.tsx": brand})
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


def test_a_screen_that_calls_a_local_pdf_helper_is_still_judged(
    tmp_path: Path,
) -> None:
    helper = 'import { jsPDF } from "jspdf";\nexport const save = () => new jsPDF().save("a.pdf");\n'
    screen = (
        'import { save } from "./save";\n'
        "export default function Page() {\n"
        "  return <div style={{ color: 'red' }}><button onClick={save}>Save</button></div>;\n"
        "}\n"
    )
    root = project(tmp_path, {"lib/app/save.ts": helper, "lib/app/page.tsx": screen})
    assert any(
        "a screen sets a style prop" in line
        for line in screen_findings(root, "lib/app/page.tsx")
    )


def test_a_screen_of_library_parts_that_calls_a_local_pdf_helper_is_still_judged(
    tmp_path: Path,
) -> None:
    helper = 'import { jsPDF } from "jspdf";\nexport const save = () => new jsPDF().save("a.pdf");\n'
    screen = (
        'import { Stack, Button } from "@mui/material";\n'
        'import { save } from "./save";\n'
        "export default function Page() {\n"
        "  return <Stack style={{ color: 'red' }}><Button onClick={save}>Save</Button></Stack>;\n"
        "}\n"
    )
    root = project(tmp_path, {"lib/app/save.ts": helper, "lib/app/page.tsx": screen})
    assert any(
        "a screen sets a style prop" in line
        for line in screen_findings(root, "lib/app/page.tsx")
    )
