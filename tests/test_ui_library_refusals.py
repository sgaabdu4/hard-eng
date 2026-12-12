"""The library refusals of the whole-project UI pass name the step that a project takes."""

import json
import shutil
import subprocess
from pathlib import Path

from test_ui_single_source import build, library_message, refusal
from ui_library import expected_index, index_text
from whole_project import text_files


def test_the_empty_library_refusal_names_the_key_and_the_value(tmp_path: Path) -> None:
    """HE-UI-SOURCE: an empty ui_library names the key, and the value when one `ui` folder holds the shared parts."""
    named = library_message(tmp_path / "a", ui_library=[])
    assert 'shipping "ui_library": ["src/ui/*"]' in named
    root = build(tmp_path / "b", "web-fixed", ui_library=[])
    shutil.move(root / "src/ui", root / "src/shared")
    generic = refusal(root)
    assert 'shipping "ui_library": ["<folder>/*"]' in generic
    assert "src/shared" not in generic.split('shipping "ui_library"')[1].split("\n")[0]


def test_a_file_outside_ui_paths_names_both_fixes(tmp_path: Path) -> None:
    """HE-UI-SOURCE: a stylesheet outside ui_paths may be a shipped screen or a preview; the line gives the step for each."""
    root = build(tmp_path, "web-fixed")
    (root / "previews").mkdir()
    (root / "previews/base.css").write_text("body { margin: 0; }\n")
    line = next(
        row
        for row in refusal(root).splitlines()
        if "previews/base.css: a stylesheet outside ui_paths" in row
    )
    assert "add its folder to ui_paths" in line
    assert ".gitignore" in line


def _library_project(root: Path, parts: int, use: str, design: str) -> str:
    from ui_library import index_findings

    root.mkdir()
    texts = {
        f"src/ui/Part{number}.tsx": f"export const Part{number} = () => null;\n"
        for number in range(parts)
    }
    library = ["src/ui/*"]
    uses = {
        entry: dict.fromkeys(names, use)
        for entry, names in expected_index(texts, library).items()
    }
    index = index_text(texts, library, uses)
    assert index_findings({**texts, "UI-LIBRARY.md": index}, library) == []
    (root / "DESIGN.md").write_text(design)
    (root / "UI-LIBRARY.md").write_text(index)
    return index


def test_a_written_library_and_a_full_design_md_reach_look_whole(
    tmp_path: Path,
) -> None:
    """HE-UI-SOURCE: the index that Hard Eng requires never forces a cut or a refusal of a full DESIGN.md: 200 parts with full use lines beside a 22,700-byte DESIGN.md reach the reviewer whole."""
    import look

    design = "---\ncolors:\n  ink: '#111111'\n---\n\n# Design\n" + (
        "- A rule line that the reviewer must see in full.\n" * 450
    )
    design += "- The last rule.\n"
    use = "Use for the main action of a form or dialog; one per group, the rest plain."
    index = _library_project(tmp_path / "real", 200, use, design)
    assert len(design.encode()) + len(index.encode()) > 38_000
    text = look.design_text(tmp_path / "real")
    assert "- The last rule." in text
    assert "`Part99`" in text and text.rstrip().endswith(use)


def test_a_library_of_2000_parts_with_short_use_lines_reaches_look_whole(
    tmp_path: Path,
) -> None:
    """HE-UI-SOURCE: a refusal of the design text always has a fix in the project; short use lines bring even 2,000 parts inside the limit."""
    import look

    _library_project(
        tmp_path / "big",
        2000,
        "a part",
        "---\ncolors:\n  ink: '#111111'\n---\n\n# Big\n",
    )
    assert "`Part1999` — a part" in look.design_text(tmp_path / "big")


def test_the_ui_refusal_header_says_the_rule_is_intended_and_fixed_in_the_project(
    tmp_path: Path,
) -> None:
    """The first failed check after an update is printed by the new release, so its header carries the line."""
    message = library_message(tmp_path, ui_library=[])
    assert "The rule is intended and has no waiver; fix the project" in message


LABEL_ROWS = {
    "src/ui/molecules/LabelRow.tsx": "export function LabelRow() { return null }\n",
    "src/ui/organisms/LabelRow.tsx": "export function LabelRow() { return <div/> }\n",
}
SPLIT_LIBRARY = ["src/ui/molecules/*", "src/ui/organisms/*"]


def test_two_library_files_that_hold_one_part_name_give_one_finding_that_names_both(
    tmp_path: Path,
) -> None:
    """HE-UI-SOURCE (#988): the index shows one row, or two rows with one layer, so an agent can import the wrong part; the pass names each file."""
    from conftest import init
    from ui_whole import ui_findings_whole

    for case, library in (("one", ["src/ui/**"]), ("two", SPLIT_LIBRARY)):
        root = tmp_path / case
        init(root)
        index = index_text(LABEL_ROWS, library, {}).replace(" — \n", " — a row\n")
        found = [
            line
            for line in ui_findings_whole(
                root, LABEL_ROWS | {"UI-LIBRARY.md": index}, ["src/**"], library
            )
            if "LabelRow" in line
        ]
        assert len(found) == 1, (case, found)
        assert all(name in found[0] for name in LABEL_ROWS), (case, found)


def test_a_write_keeps_each_part_layer_when_two_entries_hold_one_part_name() -> None:
    """HE-UI-SOURCE (#988): the index layers are read by entry and part, so a second write moves no part to the other part's layer."""
    from ui_library import read_index, read_index_layers

    first = index_text(LABEL_ROWS, SPLIT_LIBRARY, {})
    assert "### molecule\n\n- `LabelRow`" in first
    assert "### organism\n\n- `LabelRow`" in first
    again = index_text(
        LABEL_ROWS, SPLIT_LIBRARY, read_index(first), read_index_layers(first)
    )
    assert again == first


def test_one_entry_that_holds_one_part_name_in_two_files_lists_a_row_for_each_file() -> (
    None
):
    """HE-UI-SOURCE (#988): the index shows every part that an agent can import, so a part name in two files of one entry gets a row for each file, in any languages."""
    from ui_library import index_findings

    library = ["lib/ui/**"]
    for case, texts in (
        (
            "web and Dart",
            {
                "lib/ui/Button.tsx": "export function Button() { return null }\n",
                "lib/ui/button.dart": "class Button extends StatelessWidget {}\n",
            },
        ),
        (
            "web",
            {
                "lib/ui/molecules/LabelRow.tsx": LABEL_ROWS[
                    "src/ui/molecules/LabelRow.tsx"
                ],
                "lib/ui/organisms/LabelRow.tsx": LABEL_ROWS[
                    "src/ui/organisms/LabelRow.tsx"
                ],
            },
        ),
    ):
        index = index_text(texts, library, {})
        for name in texts:
            assert f"` in `{name}` — \n" in index, (case, index)
        filled = index.replace(" — \n", " — a row\n")
        assert index_findings(texts | {"UI-LIBRARY.md": filled}, library) == [], case


def test_a_file_under_two_overlapping_entries_is_listed_once_under_the_first_entry() -> (
    None
):
    """HE-UI-SOURCE: one rule says which ui_library entry holds a file, the first that matches it, for the index rows and the layer import check alike."""
    texts = {
        "src/ui/Card.tsx": "export function Card() { return null }\n",
        "src/ui/forms/Field.tsx": "export function Field() { return null }\n",
    }
    index = index_text(texts, ["src/ui/**", "src/ui/forms/*"], {})
    assert index.count("`Field`") == 1, index
    assert index.index("`Field`") < index.index("## `src/ui/forms/*`"), index


def test_story_files_in_the_library_hold_no_parts() -> None:
    """HE-UI-SOURCE (#988): a Storybook story file shows parts; it is no part an agent imports, so its exports give no index row and no part name finding."""
    from ui_library import part_findings

    texts = {
        "src/ui/Button.tsx": "export function Button() { return null }\n",
        "src/ui/Button.stories.tsx": "export const Default = {}\nexport const Primary = {}\n",
        "src/ui/Card.stories.tsx": "export const Default = {}\n",
    }
    assert part_findings(texts) == []
    assert expected_index(texts, ["src/ui/*"]) == {"src/ui/*": ["Button"]}


def test_a_write_keeps_the_use_line_and_layer_when_a_row_gains_or_loses_its_file() -> (
    None
):
    """HE-UI-SOURCE (#988): a second copy of a part names the file on each row, and removing it drops the name again; the hand-written use line and the hand-set layer carry over both ways."""
    from ui_library import read_index, read_index_layers

    library = ["src/ui/**"]
    one = {"src/ui/a/Chip.tsx": "export function Chip() { return null }\n"}
    two = one | {"src/ui/b/Chip.tsx": "export function Chip() { return <b /> }\n"}
    first = index_text(one, library, {}).replace(
        "### atom\n\n- `Chip` — \n", "### organism\n\n- `Chip` — the chip\n"
    )
    split = index_text(two, library, read_index(first), read_index_layers(first))
    assert "### organism\n\n- `Chip` in `src/ui/a/Chip.tsx` — the chip\n" in split, (
        split
    )
    back = index_text(one, library, read_index(split), read_index_layers(split))
    assert back == first, back


def test_the_written_index_passes_the_shipped_markdown_formatter(
    tmp_path: Path,
) -> None:
    """HE-UI-SOURCE (#1021): a project that formats Markdown with `deno fmt` accepts the index that Hard Eng writes: a blank line follows each layer heading and the head text is already wrapped."""
    from test_deno import _ensure_deno

    web = "export function {0}() {{ return null }}\n"
    variants = "type Props = {{ variant: 'primary' | 'ghost' }}\nexport function Button(props: Props) {{ return null }}\n"
    cases: dict[str, tuple[dict[str, str], list[str]]] = {
        "four layers": (
            {
                f"src/ui/{folder}/{part}.tsx": web.format(part)
                for folder, part in (
                    ("atoms", "Dot"),
                    ("molecules", "LabelRow"),
                    ("organisms", "Menu"),
                    ("templates", "Shell"),
                )
            },
            ["src/ui/**"],
        ),
        "two entries and named files": (
            {
                "src/ui/a/Chip.tsx": web.format("Chip"),
                "src/ui/b/Chip.tsx": web.format("Chip"),
                "src/forms/Field.tsx": web.format("Field"),
            },
            ["src/ui/**", "src/forms/*"],
        ),
        "variants": ({"src/ui/Button.tsx": variants}, ["src/ui/*"]),
        "an entry with no part": (
            {"src/ui/Button.tsx": web.format("Button")},
            ["src/none/*", "src/ui/*", "src/later/*"],
        ),
    }
    deno = _ensure_deno()
    for case, (texts, library) in cases.items():
        uses = {
            entry: dict.fromkeys(rows, "a part")
            for entry, rows in expected_index(texts, library).items()
        }
        folder = tmp_path / case.replace(" ", "-")
        folder.mkdir()
        (folder / "UI-LIBRARY.md").write_text(index_text(texts, library, uses))
        result = subprocess.run(
            [deno, "fmt", "--check", "UI-LIBRARY.md"],
            cwd=folder,
            capture_output=True,
            text=True,
            timeout=120,
            check=False,
        )
        assert result.returncode == 0, (case, result.stderr)


def _without_library(root: Path) -> str:
    gates = json.loads((root / "hard-eng.gates.json").read_text())
    gates["shipping"]["ui_library"] = []
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))
    return next(row for row in refusal(root).splitlines() if "ui_library is" in row)


def test_the_empty_library_hint_gives_the_pattern_that_ui_library_md_names(
    tmp_path: Path,
) -> None:
    """#954: following the hint keeps the index as it is, so it gives the index's own pattern and says the file names it."""
    named = _without_library(
        build(tmp_path / "a", "web-fixed", ui_library=["src/ui/**"])
    )
    assert 'shipping "ui_library": ["src/ui/**"]' in named
    assert "UI-LIBRARY.md already names src/ui/**" in named
    missing = build(tmp_path / "b", "web-fixed", ui_library=["src/ui/**"])
    (missing / "UI-LIBRARY.md").unlink()
    guess = _without_library(missing)
    assert 'shipping "ui_library": ["src/ui/*"]' in guess
    assert "UI-LIBRARY.md already names" not in guess


def test_the_hint_gives_the_index_pattern_even_when_it_fails_the_library_rules(
    tmp_path: Path,
) -> None:
    """#954 round 2: the index names `src/**`, which holds every screen; the hint still gives that exact pattern and says the index names it, so no new index section is asked for."""
    named = _without_library(build(tmp_path, "web-fixed", ui_library=["src/**"]))
    assert 'shipping "ui_library": ["src/**"]' in named
    assert "UI-LIBRARY.md already names src/**" in named


def test_the_hint_reads_an_index_that_the_new_writer_wrote(tmp_path: Path) -> None:
    """#954 with #988 and #1021: an index with file-named rows and a blank line after each layer heading still gives its own pattern to the hint and to a first install."""
    from test_ui_single_source import reindex
    from ui_whole import default_library

    root = build(tmp_path, "web-fixed", ui_library=["src/ui/**"])
    for folder in ("a", "b"):
        (root / f"src/ui/{folder}").mkdir()
        (root / f"src/ui/{folder}/Chip.tsx").write_text(
            "export function Chip() { return null }\n"
        )
    reindex(root)
    index = (root / "UI-LIBRARY.md").read_text()
    assert "- `Chip` in `src/ui/a/Chip.tsx`" in index
    assert "### atom\n\n- " in index
    names = [str(path.relative_to(root)) for path in root.rglob("*") if path.is_file()]
    assert default_library(root, names, ["src/**"]) == ["src/ui/**"]
    assert "UI-LIBRARY.md already names src/ui/**" in _without_library(root)


def test_script_constants_of_one_name_in_two_library_files_are_no_part_name_finding() -> (
    None
):
    from ui_library import part_findings

    files = {
        "src/ui/a.ts": 'export const DEFAULT_VARIANT = "primary";\nexport const styles = {};\n',
        "src/ui/b.ts": 'export const DEFAULT_VARIANT = "ghost";\nexport const styles = {};\n',
        "src/ui/c.ts": 'export const ButtonVariant = { primary: "primary" };\n',
        "src/ui/d.ts": 'export const ButtonVariant = { ghost: "ghost" };\n',
        "src/ui/CTA.tsx": "export function CTA() {\n  return <a />;\n}\n",
        "src/ui/promo/CTA.tsx": "export function CTA() {\n  return <a />;\n}\n",
        "src/ui/Chip.tsx": "export function Chip() {\n  return <span />;\n}\n",
        "src/ui/forms/Chip.tsx": "export function Chip() {\n  return <span />;\n}\n",
    }
    assert part_findings(files) == [
        "UI library: 2 library files hold a part named CTA (src/ui/CTA.tsx, src/ui/promo/CTA.tsx). Merge them into one part or rename one",
        "UI library: 2 library files hold a part named Chip (src/ui/Chip.tsx, src/ui/forms/Chip.tsx). Merge them into one part or rename one",
    ]


def test_the_hint_and_a_first_install_keep_the_index_section_order(
    tmp_path: Path,
) -> None:
    from test_ui_single_source import reindex
    from ui_whole import default_library

    order = ["src/ui/forms/*", "src/ui/**"]
    root = build(tmp_path, "web-fixed", index=False, ui_library=order)
    (root / "src/ui/forms").mkdir(parents=True)
    (root / "src/ui/forms/Field.tsx").write_text(
        "export function Field() {\n  return <span />;\n}\n"
    )
    reindex(root)
    assert default_library(root, sorted(text_files(root)), ["src/**"]) == order
    assert f'shipping "ui_library": {json.dumps(order)}' in _without_library(root)
