"""HE-UI-SOURCE: a font family in page code is one that DESIGN.md names."""

import json
from pathlib import Path

import pytest
import ui_whole
from comments import validate_suppressions
from conftest import commit, init
from ui_library import expected_index, index_text

POLICY: dict[str, object] = {
    "base": "main",
    "checks": ["hard-eng"],
    "ui_paths": ["src/**", "lib/**"],
    "ui_library": ["src/ui/*"],
    "ci_seconds": 180,
    "pre_push_seconds": 180,
    "delivery": [],
}
DESIGN = (
    "---\ncolors:\n  ink: '#2B3A55'\n  paper: '#FFFFFF'\n"
    "typography:\n  body:\n    fontFamily: Source Serif\n"
    "  label:\n    fontFamily: Plain Sans, sans-serif\n---\n\n# Design\n"
)
BARE_DESIGN = "---\ncolors:\n  ink: '#2B3A55'\n---\n\n# Design\n"
FOREIGN = {
    "css": ("src/app.css", 'body { font-family: "Fancy Display", serif; }\n'),
    "next-font": (
        "src/layout.tsx",
        'import { Fancy_Display } from "next/font/google";\n',
    ),
    "arbitrary": ("src/Card.tsx", "const c = \"p-2 font-['Fancy_Display']\";\n"),
    "inline-style": (
        "src/Card.tsx",
        'const s = { fontFamily: "Fancy Display, serif" };\n',
    ),
    "dart-string": (
        "lib/ui/title.dart",
        "const s = TextStyle(fontFamily: 'Fancy Display');\n",
    ),
    "google-fonts": ("lib/ui/title.dart", "final s = GoogleFonts.fancyDisplay();\n"),
    "quoted-key": (
        "src/Card.tsx",
        'const s = { "fontFamily": "Fancy Display" };\n',
    ),
    "numeric-name": ("src/app.css", 'body { font-family: "3270 Fancy Font"; }\n'),
}
PASSING = {
    "design-family": ("src/app.css", 'body { font-family: "Source Serif", serif; }\n'),
    "design-fallback": ("src/app.css", "body { font-family: Plain Sans, Arial; }\n"),
    "generic": ("src/app.css", "body { font-family: system-ui, sans-serif; }\n"),
    "variable": ("src/app.css", "body { font-family: var(--font-body); }\n"),
    "keyword": ("src/app.css", "code { font-family: inherit; }\n"),
    "arbitrary-design": ("src/Card.tsx", "const c = \"font-['Source_Serif']\";\n"),
    "arbitrary-weight": (
        "src/Card.tsx",
        'const c = "font-[600] font-[number:var(--w)]";\n',
    ),
    "arbitrary-variable": (
        "src/Card.tsx",
        'const c = "font-[family-name:var(--font-body)]";\n',
    ),
    "next-font-design": (
        "src/layout.tsx",
        'import { Source_Serif } from "next/font/google";\n',
    ),
    "dart-design": (
        "lib/ui/title.dart",
        "const s = TextStyle(fontFamily: 'Source Serif');\n",
    ),
    "google-fonts-design": (
        "lib/ui/title.dart",
        "final s = GoogleFonts.sourceSerif();\n",
    ),
    "google-fonts-setting": (
        "lib/ui/title.dart",
        "final s = GoogleFonts.config.allowRuntimeFetching;\n",
    ),
    "icon-font": (
        "lib/ui/icon.dart",
        "const i = IconData(0xe000, fontFamily: 'MaterialIcons');\n",
    ),
    "style-attribute": (
        "src/page.html",
        '<p style="font-family: Source Serif">Hi</p>\n',
    ),
    "token-file": ("src/theme/fonts.css", 'body { font-family: "Fancy Display"; }\n'),
    "test-file": ("src/Card.test.tsx", 'const s = { fontFamily: "Fancy Display" };\n'),
}


def project(tmp_path: Path, files: dict[str, str], design: str = DESIGN) -> Path:
    root = tmp_path / "repo"
    root.parent.mkdir(exist_ok=True)
    init(root)
    (root / "README.md").write_text("fixture\n")
    (root / "DESIGN.md").write_text(design)
    (root / "hard-eng.gates.json").write_text(json.dumps({"shipping": POLICY}))
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    commit(root, "baseline")
    return root


def add(root: Path, name: str, text: str) -> None:
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text(text)


@pytest.mark.parametrize("form", list(FOREIGN), ids=list(FOREIGN))
def test_a_font_family_that_design_md_does_not_name_is_refused(
    tmp_path: Path, form: str
) -> None:
    """HE-UI-SOURCE: every spelling of a family that DESIGN.md does not name fails, with the way out."""
    name, text = FOREIGN[form]
    root = project(tmp_path, {})
    add(root, name, text)
    with pytest.raises(ValueError, match="HE-UI-SOURCE") as error:
        validate_suppressions(root, "HEAD")
    message = str(error.value)
    assert f"{name}:1:" in message
    assert "Fancy" in message
    assert "not in DESIGN.md" in message
    assert "record their yes" in message


@pytest.mark.parametrize("form", list(PASSING), ids=list(PASSING))
def test_a_design_md_family_a_generic_family_and_a_variable_pass(
    tmp_path: Path, form: str
) -> None:
    """HE-UI-SOURCE: a DESIGN.md family, a generic family, a variable, an icon font, a token file and a test file are not judged."""
    name, text = PASSING[form]
    root = project(tmp_path, {})
    add(root, name, text)
    assert name in validate_suppressions(root, "HEAD")


def test_a_design_md_that_names_no_family_judges_no_font(tmp_path: Path) -> None:
    """HE-UI-SOURCE: with no family in DESIGN.md there is nothing to compare, so no font is refused."""
    root = project(tmp_path, {}, BARE_DESIGN)
    name, text = FOREIGN["css"]
    add(root, name, text)
    assert name in validate_suppressions(root, "HEAD")


def test_the_design_md_values_are_read_as_yaml_reads_them(tmp_path: Path) -> None:
    """HE-UI-SOURCE: a comment after a family, and a quoted colour key, are not part of the name."""
    design = (
        "---\ncolors:\n  \"ink\": '#2B3A55'\n\n# a note\n  paper: '#FFFFFF' # was #DDDDDD\n"
        "typography:\n  body:\n    fontFamily: Source Serif # body copy\n---\n"
    )
    root = project(tmp_path, {}, design)
    add(
        root,
        "src/Card.tsx",
        '<p className="text-sm text-ink/70" style={{fontFamily: "Source Serif"}}>Hi</p>;\n',
    )
    assert "src/Card.tsx" in validate_suppressions(root, "HEAD")
    add(root, "src/More.tsx", '<p className="text-sm text-ink/60">Hi</p>;\n')
    with pytest.raises(ValueError, match="3.53:1"):
        validate_suppressions(root, "HEAD")


def test_two_names_that_have_no_latin_letters_are_not_the_same_family(
    tmp_path: Path,
) -> None:
    """HE-UI-SOURCE: a family name is compared as written when it holds no letter or digit of ASCII."""
    root = project(tmp_path, {}, DESIGN.replace("Source Serif", "游ゴシック"))
    add(root, "src/app.css", "body { font-family: 游ゴシック; }\n")
    assert "src/app.css" in validate_suppressions(root, "HEAD")
    add(root, "src/other.css", "body { font-family: メイリオ; }\n")
    with pytest.raises(ValueError, match="メイリオ"):
        validate_suppressions(root, "HEAD")


def test_a_name_that_shares_its_ascii_part_with_a_design_md_family_is_refused(
    tmp_path: Path,
) -> None:
    """HE-UI-SOURCE: the letters of a name that are not ASCII tell two families apart."""
    root = project(tmp_path, {}, DESIGN.replace("Source Serif", "BIZ UDPゴシック"))
    add(root, "src/app.css", "body { font-family: BIZ UDP明朝; }\n")
    with pytest.raises(ValueError, match="BIZ UDP明朝"):
        validate_suppressions(root, "HEAD")


def test_a_css_family_of_digits_is_judged(tmp_path: Path) -> None:
    """HE-UI-SOURCE: only a Tailwind font weight is a number that needs no DESIGN.md family; a CSS family named 3270 does."""
    root = project(tmp_path, {})
    add(root, "src/app.css", 'body { font-family: "3270", monospace; }\n')
    with pytest.raises(ValueError, match="font family 3270"):
        validate_suppressions(root, "HEAD")


def findings(tmp_path: Path, files: dict[str, str]) -> list[str]:
    init(tmp_path / "app")
    texts = {"DESIGN.md": DESIGN, **files}
    texts["UI-LIBRARY.md"] = index_text(
        texts,
        ["src/ui/*"],
        {
            entry: dict.fromkeys(parts, "a part")
            for entry, parts in expected_index(texts, ["src/ui/*"]).items()
        },
    )
    return ui_whole.ui_findings_whole(
        tmp_path / "app", texts, ["src/**", "lib/**"], ["src/ui/*"]
    )


def test_the_whole_project_check_lists_old_font_lines_and_the_quick_check_does_not(
    tmp_path: Path,
) -> None:
    """HE-UI-SOURCE: the quick check judges added lines only; the full check lists an old foreign family under the rule, so the debt record can hold it."""
    old = 'body { font-family: "Fancy Display", serif; }\n'
    files = {
        "src/ui/Card.tsx": "export const Card = () => <div />;\n",
        "src/app.css": old,
    }
    listed = findings(tmp_path, files)
    assert any(
        line.startswith("src/app.css:1:") and "not in DESIGN.md" in line
        for line in listed
    )
    root = project(tmp_path / "quick", {"src/app.css": old})
    add(root, "src/app.css", old + "a { color: inherit; }\n")
    assert "src/app.css" in validate_suppressions(root, "HEAD")
