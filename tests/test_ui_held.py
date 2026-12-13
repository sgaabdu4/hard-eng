"""Issue 959: class strings a screen holds outside class attributes, and screen imports of library class strings."""

from pathlib import Path

import pytest
from test_ui_single_source import build, refusal, reindex
from whole_project import validate_whole_project


def _screen_lines(root: Path, name: str) -> list[str]:
    try:
        validate_whole_project(root)
    except ValueError as error:
        return [line for line in str(error).splitlines() if name in line]
    return []


HELD = "a screen holds utility classes"


@pytest.mark.parametrize(
    ("name", "text", "line"),
    [
        (
            "src/screens/Orders.tsx",
            (
                'const cellClass = "px-3 py-2 text-sm";\n'
                "export const Orders = () => <td className={cellClass}>x</td>;\n"
            ),
            1,
        ),
        (
            "src/lib/buttons.ts",
            'export const primary = () => "inline-flex items-center px-4";\n',
            1,
        ),
        (
            "src/screens/Orders.tsx",
            (
                'const styles = { cell: "px-3 py-2" };\n'
                "export const Orders = () => <p className={styles.cell}>x</p>;\n"
            ),
            1,
        ),
        (
            "src/screens/Orders.tsx",
            (
                "export const Orders = ({ on }: { on: boolean }) => {\n"
                '  const cls = `px-3 py-2 ${on ? "font-bold" : ""}`;\n'
                "  return <p className={cls}>x</p>;\n};\n"
            ),
            2,
        ),
        (
            "src/screens/Orders.tsx",
            (
                "const cls = `\n  px-3 py-2\n  text-sm\n`;\n"
                "export const Orders = () => <p className={cls}>x</p>;\n"
            ),
            2,
        ),
        (
            "src/screens/Orders.tsx",
            'const pad = "px-4";\nexport const Orders = () => <p className={pad}>x</p>;\n',
            1,
        ),
        (
            "src/screens/Orders.tsx",
            'const cell = "card px-3 py-2";\nexport const Orders = () => <p className={cell}>x</p>;\n',
            1,
        ),
        (
            "src/screens/Orders.tsx",
            'const row = "flex grow";\nexport const Orders = () => <p className={row}>x</p>;\n',
            1,
        ),
        (
            "src/screens/Orders.tsx",
            'const mark = "italic underline";\nexport const Orders = () => <p className={mark}>x</p>;\n',
            1,
        ),
    ],
    ids=[
        "constant",
        "helper",
        "object-value",
        "template",
        "multi-line-template",
        "one-dashed-utility",
        "custom-and-utilities",
        "plain-utilities",
        "type-utilities",
    ],
)
def test_screen_class_strings_fail_wherever_they_are_held(
    tmp_path: Path, name: str, text: str, line: int
) -> None:
    """#959: a class string moved into a constant, helper, object or template still styles the screen."""
    root = build(tmp_path, "web-fixed")
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text(text)
    reindex(root)
    assert f"{name}:{line}: {HELD}" in refusal(root)


CARD_CLASS = 'export const cardClass = "rounded-md px-4 py-2";\n'
USE_CARD = "export const Card = () => <p className={cardClass}>x</p>;\n"


@pytest.mark.parametrize(
    ("library", "screen", "shown"),
    [
        (
            CARD_CLASS,
            'import { cardClass } from "../ui/styles";\n' + USE_CARD,
            "cardClass",
        ),
        (
            CARD_CLASS,
            'import { cardClass } from "@/ui/styles";\n' + USE_CARD,
            "cardClass",
        ),
        (
            CARD_CLASS,
            (
                'import * as s from "../ui/styles";\n'
                "export const Card = () => <p className={s.cardClass}>x</p>;\n"
            ),
            "s.cardClass",
        ),
        (
            'export const styles = {\n  card: "rounded-md px-4 py-2",\n};\n',
            (
                'import { styles } from "../ui/styles";\n'
                "export const Card = () => <p className={styles.card}>x</p>;\n"
            ),
            "styles",
        ),
        (
            (
                'import { cn } from "./cn";\n'
                'export const cardClass = cn("rounded-md px-4", "py-2");\n'
            ),
            'import { cardClass } from "../ui/styles";\n' + USE_CARD,
            "cardClass",
        ),
        (
            'export default "rounded-md px-4 py-2";\n',
            'import cardClass from "../ui/styles";\n' + USE_CARD,
            "cardClass",
        ),
    ],
    ids=["relative", "alias", "namespace", "object", "cn-call", "default"],
)
def test_a_screen_that_imports_a_library_class_string_fails(
    tmp_path: Path, library: str, screen: str, shown: str
) -> None:
    """#959: a class string exported by the library and applied by a screen is screen styling, whatever form the export or the import takes."""
    root = build(tmp_path, "web-fixed")
    (root / "src/ui/styles.ts").write_text(library)
    (root / "src/screens/Card.tsx").write_text(screen)
    reindex(root)
    assert (
        f"src/screens/Card.tsx:1: a screen imports a class string ({shown}) from the library"
        in refusal(root)
    )


def test_a_library_part_may_import_a_library_class_string(tmp_path: Path) -> None:
    """#959 near miss: library parts share class strings among themselves."""
    root = build(tmp_path, "web-fixed")
    (root / "src/ui/styles.ts").write_text(CARD_CLASS)
    (root / "src/ui/Card.tsx").write_text(
        'import { cardClass } from "./styles";\n' + USE_CARD
    )
    reindex(root)
    assert [
        line for line in _screen_lines(root, "src/ui/") if "class string" in line
    ] == []


def test_library_class_strings_and_plain_words_pass(tmp_path: Path) -> None:
    """#959 near misses: a class string used only inside library parts, and words such as `block` on a screen."""
    root = build(tmp_path, "web-fixed")
    (root / "src/ui/Badge.tsx").write_text(
        'const base = "inline-flex px-2 py-1";\n'
        "export const Badge = () => <span className={base}>b</span>;\n"
    )
    (root / "src/screens/Plain.tsx").write_text(
        'const label = "Show hidden items";\n'
        'const mode = "block";\n'
        'const property = "border-radius";\n'
        'const motion = "opacity 150ms ease-in-out";\n'
        'const place = "top left";\n'
        'const align = "flex-start";\n'
        'const timing = "ease-in-out";\n'
        'const hint = "drag the top-left corner";\n'
        'const title = "top-10 songs";\n'
        'const rowId = "row-1";\n'
        'const gap = "  ";\n'
        "export const Plain = () => <p>{label}{mode}{property}{motion}{place}{align}{timing}{hint}</p>;\n"
        "export const Ids = () => (\n"
        '  <div id="row-1" key="col-2" data-testid="order-1" data-size="w-full">\n'
        '    <label htmlFor="select-1">{title}{rowId}</label>\n'
        "  </div>\n"
        ");\n"
    )
    reindex(root)
    lines = _screen_lines(root, "Plain.tsx") + _screen_lines(root, "Badge.tsx")
    assert [line for line in lines if "utility classes" in line] == []


@pytest.mark.parametrize(
    ("text", "line"),
    [
        ('const cls = `\n  px-3 py-2 ${on ? "font-bold" : ""}\n`;\n', 2),
        ('const cls = `px-3 py-2 ${on ? "font-bold" : ""}\n  grow\n`;\n', 1),
        ("const cls = `\n  ${a} px-3 py-2 ${b}\n`;\n", 2),
        ("const cls = `\n  ${a}\n  ${b} px-3 py-2`;\n", 3),
    ],
    ids=["beside-a-value", "before-the-first-value", "between-values", "closing-line"],
)
def test_a_multi_line_template_is_judged_on_lines_that_hold_values(
    tmp_path: Path, text: str, line: int
) -> None:
    """#959 review: a line of a multi-line template is judged as it would be on one line, also where it holds a `${}` value."""
    root = build(tmp_path, "web-fixed")
    name = "src/screens/Orders.tsx"
    (root / name).write_text(
        text + "export const Orders = () => <p className={cls}>x</p>;\n"
    )
    reindex(root)
    assert f"{name}:{line}: {HELD}" in refusal(root)


@pytest.mark.parametrize("words", ["text-${tone} grow", "${a} ${b}", "${a} grow"])
def test_template_words_get_the_same_result_on_one_line_and_on_several(
    tmp_path: Path, words: str
) -> None:
    """#959 review: the same template words give the same held-string result on one line and on their own line of a multi-line template."""
    results = []
    for index, text in enumerate((f"`{words}`", f"`\n  {words}\n`")):
        root = build(tmp_path / str(index), "web-fixed")
        name = "src/screens/Orders.tsx"
        (root / name).write_text(
            f"const cls = {text};\n"
            "export const Orders = () => <p className={cls}>x</p>;\n"
        )
        reindex(root)
        results.append(
            any(HELD in line for line in _screen_lines(root, "src/screens/"))
        )
    assert results[0] == results[1]


@pytest.mark.parametrize(
    ("files", "found"),
    [
        (
            {
                "src/ui/styles.ts": 'const cardClass = "rounded-md px-4 py-2";\nexport { cardClass };\n'
            },
            True,
        ),
        (
            {
                "src/ui/styles.ts": 'export { cardClass } from "./base";\n',
                "src/ui/base.ts": 'const cardClass = "rounded-md px-4 py-2";\nexport { cardClass };\n',
            },
            False,
        ),
        (
            {
                "src/ui/styles.ts": 'const cardClass = () => "card";\nexport { cardClass };\n'
            },
            False,
        ),
        (
            {
                "src/ui/styles.ts": (
                    'const sizes = { sm: "h-8" } as const;\n'
                    'export const cardClass = "rounded-md px-4 py-2";\n'
                    "export function Card() {\n  return null;\n}\n"
                )
            },
            True,
        ),
    ],
    ids=[
        "export-list",
        "re-export-from-another-file",
        "list-names-a-function",
        "plain-const-before-an-export",
    ],
)
def test_a_library_export_list_is_read_against_the_files_own_strings(
    tmp_path: Path, files: dict[str, str], found: bool
) -> None:
    """#959 review: `export { name }` exports the file's own class string; a re-export through another file stays unread, as the plan's risks say."""
    root = build(tmp_path, "web-fixed")
    for name, text in files.items():
        (root / name).write_text(text)
    (root / "src/screens/Card.tsx").write_text(
        'import { cardClass } from "../ui/styles";\n' + USE_CARD
    )
    reindex(root)
    shown = "src/screens/Card.tsx:1: a screen imports a class string (cardClass) from the library"
    assert any(shown in line for line in _screen_lines(root, "src/screens/")) is found


@pytest.mark.parametrize(
    ("library", "spec", "found"),
    [("components/ui", "@/components/ui/styles", True), ("xui", "@/ui/styles", False)],
    ids=["library-at-the-root", "name-that-only-ends-the-same"],
)
def test_an_alias_import_reaches_a_library_at_the_project_root(
    tmp_path: Path, library: str, spec: str, found: bool
) -> None:
    """#959 review: with `@/*` mapped to the project root, `@/components/ui/styles` is the library file `components/ui/styles.ts`."""
    root = build(
        tmp_path,
        "web-fixed",
        ui_paths=["src/**", f"{library}/**"],
        ui_library=[f"{library}/*"],
    )
    (root / library).mkdir(parents=True)
    (root / library / "styles.ts").write_text(CARD_CLASS)
    (root / "src/screens/Card.tsx").write_text(
        f'import {{ cardClass }} from "{spec}";\n' + USE_CARD
    )
    reindex(root)
    shown = "src/screens/Card.tsx:1: a screen imports a class string (cardClass) from the library"
    assert any(shown in line for line in _screen_lines(root, "src/screens/")) is found


def test_an_object_exported_as_default_by_a_list_is_not_a_default_class_string(
    tmp_path: Path,
) -> None:
    """#959 review: only a plain string default export counts, as the HE-UI-SOURCE text says; `export { styles as default }` on an object stays unread."""
    root = build(tmp_path, "web-fixed")
    (root / "src/ui/styles.ts").write_text(
        'const styles = { card: "rounded-md px-4 py-2" };\nexport { styles as default };\n'
    )
    (root / "src/screens/Card.tsx").write_text(
        'import styles from "../ui/styles";\n'
        "export const Card = () => <p className={styles.card}>x</p>;\n"
    )
    reindex(root)
    assert [
        line for line in _screen_lines(root, "src/screens/") if "class string" in line
    ] == []


def test_template_lines_read_every_template_before_the_last_backtick() -> None:
    """#959 timing: the template scan stops after the file's last backtick, and still reads each multi-line template up to it, also one inside a value."""
    from ui_whole import template_lines

    text = (
        "const a = `\n  px-4 ${b ? `\n  py-2\n` : ''}\n`;\n"
        'const s = "}`";\n'
        "const c = `\n  mt-2\n`;\n"
        "export function Page() {\n  return { a, c };\n}\n"
    )
    assert template_lines(text, ".tsx") == [
        (3, "  py-2"),
        (2, "  px-4 ${x}"),
        (8, "  mt-2"),
    ]


@pytest.mark.parametrize(
    ("line", "held"),
    [
        ('  const t = <i title={ready ? "Ready" : "w-48"} />;', False),
        ('  const mode = "compact"; // legacy example "w-48"', False),
        ('  const c = "card w-48";', False),
        ('  const c = "card px-3 py-2";', True),
    ],
    ids=[
        "non-class-attribute-expression",
        "inline-comment",
        "custom-class-and-one-utility",
        "custom-class-and-two-utilities",
    ],
)
def test_held_strings_skip_non_class_attributes_comments_and_one_utility_beside_a_library_class(
    tmp_path: Path, line: str, held: bool
) -> None:
    root = build(tmp_path, "web-fixed")
    (root / "src/ui/card.css").write_text(".card {\n  display: block;\n}\n")
    name = "src/screens/Orders.tsx"
    (root / name).write_text(
        f"export const Orders = ({{ ready }}: {{ ready: boolean }}) => {{\n{line}\n  return <p>x</p>;\n}};\n"
    )
    reindex(root)
    assert any(HELD in found for found in _screen_lines(root, name)) is held


def test_an_import_after_a_blank_line_is_named_at_its_own_line(tmp_path: Path) -> None:
    root = build(tmp_path, "web-fixed")
    (root / "src/ui/styles.ts").write_text('export const cardClass = "px-4 py-2";\n')
    name = "src/screens/Orders.tsx"
    (root / name).write_text(
        '"use client";\n\nimport { cardClass } from "../ui/styles";\n'
        "export const Orders = () => <p className={cardClass}>x</p>;\n"
    )
    reindex(root)
    assert f"{name}:3: a screen imports a class string (cardClass)" in refusal(root)


@pytest.mark.parametrize(
    "lines",
    [
        '  const width = /* compact */ "w-48";',
        '  const value = "w-48";\n  const t = <i data-v={value} />;',
    ],
    ids=["block-comment-before-the-string", "assignment-named-like-an-attribute"],
)
def test_a_held_string_after_a_block_comment_or_in_a_variable_named_value_fails(
    tmp_path: Path, lines: str
) -> None:
    root = build(tmp_path, "web-fixed")
    name = "src/screens/Orders.tsx"
    (root / name).write_text(
        f"export const Orders = () => {{\n{lines}\n  return <p>x</p>;\n}};\n"
    )
    reindex(root)
    assert any(HELD in found for found in _screen_lines(root, name))
