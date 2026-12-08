"""HE-UI-SOURCE: DESIGN.md is compared with token files only for UI languages that have a token reader."""

from pathlib import Path

import pytest
import ui_tokens
import ui_whole
from conftest import init
from ui_library import expected_index, index_text

DESIGN = (
    "---\nplatform: macOS\ntoolkit: AppKit\ntheme: Sources/App/Theme.swift\n"
    "spacing:\n  xs: 2px\n  sm: 4px\n  md: 6px\n  lg: 8px\n"
    "rounded:\n  sm: 4px\n  md: 8px\n"
    "layout:\n  content_max: 384px\n  list: card\n  detail: dialog\n  form: above\n"
    "---\n\n# Design\n"
)
THEME = (
    "import AppKit\n\nenum Theme {\n"
    "    static let spacingXs: CGFloat = 2\n    static let spacingSm: CGFloat = 4\n"
    "    static let spacingMd: CGFloat = 6\n    static let spacingLg: CGFloat = 8\n"
    "    static let roundedSm: CGFloat = 4\n    static let roundedMd: CGFloat = 8\n"
    "    static let contentMax: CGFloat = 384\n}\n"
)
THEME_NAME = "Sources/App/Theme.swift"
NATIVE = {
    THEME_NAME: THEME,
    "Sources/App/Card.swift": "import AppKit\n\nfinal class Card: NSView {}\n",
    "Sources/App/Menu.swift": "import AppKit\n\nfinal class Menu: NSMenu {}\n",
}
KOTLIN = {
    "app/src/main/ui/Theme.kt": "object Theme {\n    val spacingSm = 4.dp\n}\n",
    "app/src/main/ui/Card.kt": "@Composable\nfun Card() {}\n",
}
LENGTH_LINES = [
    f"the DESIGN.md length {length}px is missing from the token files"
    for length in (2, 4, 6, 8)
]


def findings(
    tmp_path: Path, files: dict[str, str], ui_paths: list[str], library: list[str]
) -> list[str]:
    init(tmp_path / "app")
    texts = dict(files)
    texts["UI-LIBRARY.md"] = index_text(
        texts,
        library,
        {
            entry: dict.fromkeys(parts, "a part")
            for entry, parts in expected_index(texts, library).items()
        },
    )
    return ui_whole.ui_findings_whole(tmp_path / "app", texts, ui_paths, library)


def native(tmp_path: Path, design: str = DESIGN) -> list[str]:
    return findings(
        tmp_path,
        {**NATIVE, "DESIGN.md": design},
        ["Sources/App/*"],
        ["Sources/App/Card.swift"],
    )


def test_a_native_macos_project_with_a_swift_theme_passes_the_whole_project_ui_check(
    tmp_path: Path,
) -> None:
    assert native(tmp_path) == []


@pytest.mark.parametrize("language", ["swift", "kotlin"])
def test_a_ui_language_with_no_token_reader_skips_only_the_compare(
    tmp_path: Path, language: str
) -> None:
    """The DESIGN.md groups stay required in every language; only the compare with token files is skipped."""
    design = DESIGN.replace(
        "spacing:\n  xs: 2px\n  sm: 4px\n  md: 6px\n  lg: 8px\n", ""
    )
    if language == "swift":
        found = native(tmp_path, design)
    else:
        found = findings(
            tmp_path,
            {**KOTLIN, "DESIGN.md": design},
            ["app/src/main/ui/*"],
            ["app/src/main/ui/Card.kt"],
        )
    assert any(line.startswith("DESIGN.md has no `spacing` group") for line in found)
    assert not [line for line in found if "missing from the token files" in line]


@pytest.mark.parametrize(
    "stylesheet", [{}, {"src/App.css": ".app {\n  display: grid;\n}\n"}]
)
def test_a_web_project_with_no_token_file_still_fails_the_compare(
    tmp_path: Path, stylesheet: dict[str, str]
) -> None:
    files = {
        "DESIGN.md": DESIGN,
        "src/ui/Card.tsx": "export function Card() { return null; }\n",
        "src/App.tsx": "export function App() { return null; }\n",
        **stylesheet,
    }
    found = findings(tmp_path, files, ["src/**"], ["src/ui/*"])
    assert [line for line in found if "missing from the token files" in line] == (
        LENGTH_LINES
    )


READ_FORM = (
    "enum Theme {\n"
    '    static let spacingXs = "2px"\n    static let spacingSm = "4px"\n'
    '    static let spacingMd = "6px"\n    static let spacingLg = "8px"\n}\n'
)


@pytest.mark.parametrize(
    ("name", "expected"),
    [("Sources/App/Theme.swift", []), ("Sources/App/Spacing.swift", LENGTH_LINES)],
)
def test_a_reader_language_added_to_the_one_list_ends_the_skip_and_reads_only_the_theme_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, name: str, expected: list[str]
) -> None:
    """With `.swift` in the reader list, the skip ends and only a theme file joins the compare, so neither caller can keep its own list."""
    monkeypatch.setattr(
        ui_tokens,
        "TOKEN_READER_SUFFIXES",
        (*ui_tokens.TOKEN_READER_SUFFIXES, ".swift"),
    )
    files = {key: text for key, text in NATIVE.items() if key != THEME_NAME}
    files |= {name: READ_FORM, "DESIGN.md": DESIGN}
    found = findings(tmp_path, files, ["Sources/App/*"], ["Sources/App/Card.swift"])
    assert found == expected
