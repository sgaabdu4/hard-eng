"""HE-UI-SOURCE: a see-through text colour must still read on a background of DESIGN.md."""

import subprocess
import sys
from pathlib import Path

import comments
import pytest
import ui_audit_rules
import ui_whole
from comments import validate_suppressions
from conftest import init
from test_ui_design_fonts import DESIGN, add, project
from ui_library import expected_index, index_text

NIGHT = DESIGN.replace(
    "  paper: '#FFFFFF'\n", "  paper: '#FFFFFF'\n  night: '#0B1020'\n"
)
FAINT = {
    "small-60": ('<p className="text-sm text-ink/60">Hi</p>;\n', "3.53:1", "4.5:1"),
    "variant-base": (
        '<p className="md:text-ink/60 text-base">Hi</p>;\n',
        "3.53:1",
        "4.5:1",
    ),
    "large-40": ('<p className="text-lg text-ink/40">Hi</p>;\n', "2.17:1", "3:1"),
    "no-size-40": ('<p className="text-ink/40">Hi</p>;\n', "2.17:1", "3:1"),
    "bracket": ('<p className="text-xs text-ink/[0.4]">Hi</p>;\n', "2.17:1", "4.5:1"),
    "apply": ("p { @apply text-ink/60 text-sm; }\n", "3.53:1", "4.5:1"),
    "object-key": (
        '<p className={cn("text-ink/60", { "text-sm": compact })}>Hi</p>;\n',
        "3.53:1",
        "4.5:1",
    ),
    "two-strings": (
        '<p className={cn("text-sm", "text-ink/60")}>Hi</p>;\n',
        "3.53:1",
        "4.5:1",
    ),
}
READS = {
    "small-70": '<p className="text-sm text-ink/70">Hi</p>;\n',
    "large-60": '<p className="text-lg text-ink/60">Hi</p>;\n',
    "no-size-60": '<p className="text-ink/60">Hi</p>;\n',
    "not-a-design-colour": '<p className="text-sm text-black/40">Hi</p>;\n',
    "line-height": '<p className="text-ink text-sm/6">Hi</p>;\n',
    "solid": '<p className="text-sm text-ink">Hi</p>;\n',
    "size-in-another-list": '<p className="text-sm"><b className="text-ink/60">Hi</b></p>;\n',
    "ternary": '<p className={compact ? "text-sm text-ink" : "text-lg text-ink/60"}>Hi</p>;\n',
    "html-comment": '<!-- <p className="text-sm text-ink/40">Hi</p> -->\n',
}
PALE = DESIGN.replace("#2B3A55", "#999999")


def refused(root: Path) -> str:
    with pytest.raises(ValueError, match="HE-UI-SOURCE") as error:
        validate_suppressions(root, "HEAD")
    return str(error.value)


@pytest.mark.parametrize("form", list(FAINT), ids=list(FAINT))
def test_faint_text_that_reads_on_no_design_md_background_is_refused(
    tmp_path: Path, form: str
) -> None:
    """HE-UI-SOURCE: the best blend on any DESIGN.md colour is under 4.5:1 with a small size in the class list, or under 3:1 otherwise; both ways out are named."""
    line, ratio, limit = FAINT[form]
    name = "src/app.css" if form == "apply" else "src/Card.tsx"
    root = project(tmp_path, {})
    add(root, name, line)
    message = refused(root)
    assert f"{name}:1:" in message
    assert f"reads at best {ratio}" in message
    assert f"under {limit}" in message
    assert "solid DESIGN.md text colour" in message
    assert "record their yes" in message


@pytest.mark.parametrize("form", list(READS), ids=list(READS))
def test_faint_text_that_reads_on_a_design_md_background_passes(
    tmp_path: Path, form: str
) -> None:
    """HE-UI-SOURCE: a blend that reaches its limit, a token that is no DESIGN.md colour, a line height and a solid colour are not faint text."""
    root = project(tmp_path, {})
    add(root, "src/Card.tsx", READS[form])
    assert "src/Card.tsx" in validate_suppressions(root, "HEAD")


def test_faint_text_that_reads_on_one_design_md_background_passes(
    tmp_path: Path,
) -> None:
    """HE-UI-SOURCE: pale text on a dark DESIGN.md colour reads, so it fails on no background that the project can use."""
    root = project(tmp_path, {}, NIGHT)
    add(root, "src/Card.tsx", '<p className="text-sm text-paper/60">Hi</p>;\n')
    assert "src/Card.tsx" in validate_suppressions(root, "HEAD")


def test_a_fully_opaque_utility_is_not_faint_text(tmp_path: Path) -> None:
    """HE-UI-SOURCE: text-ink/100 is a solid colour, so this rule judges only a see-through value."""
    root = project(tmp_path, {}, PALE)
    add(root, "src/Card.tsx", '<p className="text-sm text-ink/100">Hi</p>;\n')
    assert "src/Card.tsx" in validate_suppressions(root, "HEAD")


def test_the_quick_check_hands_the_text_that_the_token_rules_hold_to_the_faint_text_rule(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-UI-SOURCE: a page file that the token rules already read is not opened again for the faint text rule."""
    root = project(tmp_path, {})
    add(root, "src/Card.tsx", '<p className="text-sm text-ink/70">Hi</p>;\n')
    seen: list[set[str]] = []
    original = ui_audit_rules.design_hits

    def spy(
        base: Path, candidates: dict[str, list[tuple[int, str]]], texts: dict[str, str]
    ) -> list[str]:
        seen.append(set(texts))
        read = Path.read_text

        def refusing(
            self: Path, encoding: str | None = None, errors: str | None = None
        ) -> str:
            assert self.name != "Card.tsx"
            return read(self, encoding=encoding, errors=errors)

        with monkeypatch.context() as patch:
            patch.setattr(Path, "read_text", refusing)
            return original(base, candidates, texts)

    monkeypatch.setattr(ui_audit_rules, "design_hits", spy)
    validate_suppressions(root, "HEAD")
    assert seen == [{"src/Card.tsx"}]


def test_only_the_google_font_import_marks_a_whole_file() -> None:
    """HE-UI-SOURCE: a local font import is outside the font rule, so it does not send a file to the whole-project analysis."""
    assert ui_audit_rules.has_mark('import { Lato } from "next/font/google";')
    assert not ui_audit_rules.has_mark('import local from "next/font/local";')


def test_a_file_with_no_font_or_faint_text_mark_is_not_analysed(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """HE-UI-SOURCE: the whole-project check visits every UI file, so a file that holds no mark returns before any exemption or comment work."""
    import ui_exempt

    def refusing(name: str, text: str) -> str:
        raise AssertionError("analysed a file with no mark")

    monkeypatch.setattr(ui_exempt, "exemption", refusing)
    design = ui_audit_rules.read_design(DESIGN)
    assert design is not None
    text = 'export const Card = () => <p className="text-sm text-ink">Hi</p>;\n'
    assert ui_audit_rules.design_file_findings("src/Card.tsx", text, design) == []


def test_a_swift_edit_with_a_font_word_opens_no_file_for_the_design_check(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-UI-SOURCE: the font rule reads no Swift, so a Swift line with a font word opens neither DESIGN.md nor the source."""
    root = project(tmp_path, {})
    add(root, "ios/Card.swift", "Text(a).font(.custom(fontFamily, size: 16))\n")
    original = Path.read_text

    def refusing(
        self: Path, encoding: str | None = None, errors: str | None = None
    ) -> str:
        raise AssertionError(f"opened {self.name}")

    monkeypatch.setattr(Path, "read_text", refusing)
    candidates = {
        "ios/Card.swift": [(1, "Text(a).font(.custom(fontFamily, size: 16))")]
    }
    assert ui_audit_rules.design_hits(root, candidates, {}) == []
    monkeypatch.setattr(Path, "read_text", original)


@pytest.mark.parametrize(
    ("name", "text"),
    [
        ("src/List.tsx", "export const List = () => <Row key={row.id} />;\n"),
        ("src/List.test.tsx", "const style = { fontFamily: 'Inter' };\n"),
        (
            "ios/Card.swift",
            "Text(a).font(.custom(fontFamily, size: 16)).foregroundStyle(Colors.ink)\n",
        ),
    ],
    ids=["unmarked-react", "marked-test-file", "marked-swift"],
)
def test_an_edit_that_the_design_rules_skip_does_not_load_the_token_reader(
    tmp_path: Path, name: str, text: str
) -> None:
    """HE-UI-SOURCE: the quick check of an edit that the font and faint text rules do not read loads no token reader, so the hook does no more work than before."""
    root = project(tmp_path, {})
    add(root, name, text)
    script = (
        "import sys\n"
        "from pathlib import Path\n"
        f"sys.path[:0] = [{str(Path(comments.__file__).parent)!r}]\n"
        "import comments\n"
        "try:\n"
        f"    comments.validate_suppressions(Path({str(root)!r}), 'HEAD')\n"
        "except ValueError:\n"
        "    pass\n"
        "sys.exit(1 if 'ui_tokens' in sys.modules else 0)\n"
    )
    ran = subprocess.run(
        [sys.executable, "-I", "-c", script],
        capture_output=True,
        text=True,
        timeout=300,
        check=False,
    )
    assert ran.returncode == 0, ran.stdout + ran.stderr


def test_a_line_that_names_no_font_is_not_a_design_mark() -> None:
    """HE-UI-SOURCE: only the spellings that the font rule reads send a line to the design check."""
    assert not comments.ui_candidate("src/a.tsx", "const fontSize = scale.body;")
    assert not comments.ui_candidate("src/a.tsx", '<b className="font-bold">')
    for line in (
        "font-weight: 600",
        "font-family: x",
        "fontFamily: 'x'",
        "GoogleFonts.lato()",
        'from "next/font/google"',
        "p-2 font-['x']",
    ):
        assert comments.ui_candidate("src/a.tsx", line), line
    assert not comments.ui_candidate("src/a.tsx", 'from "next/font/local"')
    swift = "Text(a).font(.custom(fontFamily, size: 16))"
    assert not comments.ui_candidate("ios/Card.swift", swift)


def test_the_whole_project_check_lists_old_faint_text_lines(tmp_path: Path) -> None:
    """HE-UI-SOURCE: the full check lists a faint line that was there before the change, under the rule, so the debt record can hold it."""
    init(tmp_path / "app")
    old = 'export const Card = () => <p className="text-sm text-ink/60">Hi</p>;\n'
    texts = {"DESIGN.md": DESIGN, "src/ui/Card.tsx": old}
    texts["UI-LIBRARY.md"] = index_text(
        texts,
        ["src/ui/*"],
        {
            entry: dict.fromkeys(parts, "a part")
            for entry, parts in expected_index(texts, ["src/ui/*"]).items()
        },
    )
    listed = ui_whole.ui_findings_whole(
        tmp_path / "app", texts, ["src/**"], ["src/ui/*"]
    )
    assert any(
        line.startswith("src/ui/Card.tsx:1:") and "faint text" in line
        for line in listed
    )
