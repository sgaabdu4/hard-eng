"""A plan's `Removed test file:` line and a quote-ended `Removed test:` name, read the way the lost-assertion text prints them."""

from pathlib import Path

import pytest
from comments import validate_suppressions
from test_comments import OFF, switch_root

RETIRED = (
    "import 'package:flutter_test/flutter_test.dart';\n\n"
    "void check(int v) {\n  expect(v, 1);\n}\n\n"
    "void main() {\n"
    "  testWidgets('clears \"sent\"', (t) async {\n    expect(a(), 1);\n  });\n"
    "  testWidgets('${flag ? 'a' : 'b'} row', (t) async {\n    expect(b(), 1);\n  });\n"
    "}\n"
)


PRINTED = "{printed}"
LISTED = "- Removed test file: `test/a_test.dart` :: the app left"


@pytest.mark.parametrize(
    ("entry", "state", "passes"),
    [
        (PRINTED, "deleted", True),
        (LISTED, "deleted", True),
        (PRINTED, "kept", False),
        (LISTED, "kept", False),
        (PRINTED, "dangling link", False),
        ("Removed test file: test/b_test.dart :: the app left", "deleted", False),
        ("Removed test file: test/a_test.dart ::", "deleted", False),
        ("-Removed test file: test/a_test.dart :: the app left", "deleted", False),
    ],
)
def test_a_removed_test_file_line_covers_only_a_deleted_file(
    tmp_path: Path, entry: str, state: str, passes: bool
) -> None:
    root = switch_root(tmp_path, "test/a_test.dart", RETIRED)
    (root / "test/a_test.dart").unlink()
    if state == "kept":
        (root / "test/a_test.dart").write_text("void main() {}\n")
    elif state == "dangling link":
        (root / "test/a_test.dart").symlink_to("gone_test.dart")
    with pytest.raises(ValueError, match=OFF) as error:
        validate_suppressions(root, "HEAD")
    form = str(error.value).split("For a test file gone at the head, add `")[1]
    printed = (
        form.split("`")[0]
        .replace("<path>", "test/a_test.dart")
        .replace("<what still proves it or why it is unneeded>", "the app left")
    )
    (root / "features/x").mkdir(parents=True)
    (root / "features/x/PLAN.md").write_text(
        f"# Plan\n\n{entry.format(printed=printed)}\n"
    )
    if passes:
        validate_suppressions(root, "HEAD")
    else:
        with pytest.raises(ValueError, match=r"tests lose 3 assertion lines net"):
            validate_suppressions(root, "HEAD")


KEPT = "testWidgets('keeps a', (t) async {\n  expect(a(), 1);\n});\n"


CODE_TITLE = "`--dry-run` leaves `output.json`"


@pytest.mark.parametrize(
    ("title", "wrap"),
    [
        ('clears "sent"', "{}"),
        ('clears "sent"', "`{}`"),
        ("::1 is loopback", "{}"),
        (CODE_TITLE, "{}"),
        (CODE_TITLE, "`` {} ``"),
        ('"Sign in"', "{}"),
        ("uses `--dry-run` by default", "``{}``"),
    ],
)
def test_a_named_removal_keeps_quote_marks_and_the_message_prints_the_name(
    tmp_path: Path, title: str, wrap: str
) -> None:
    gone = f"testWidgets('{title}', (t) async {{\n  expect(b(), 1);\n}});\n"
    root = switch_root(tmp_path, "test/a_test.dart", KEPT + gone)
    (root / "test/a_test.dart").write_text(KEPT)
    with pytest.raises(ValueError, match=OFF) as error:
        validate_suppressions(root, "HEAD")
    printed = str(error.value).split("Lost tests (path :: name): ")[1].split(". ")[0]
    assert printed == f"test/a_test.dart :: {title}"
    (root / "features/x").mkdir(parents=True)
    path, name = printed.split(" :: ", 1)
    (root / "features/x/PLAN.md").write_text(
        f"Removed test: {path} :: {wrap.format(name)} :: the form left\n"
    )
    validate_suppressions(root, "HEAD")


def test_a_wrong_unquoted_removal_does_not_excuse_a_quoted_test_title(
    tmp_path: Path,
) -> None:
    gone = "testWidgets('\"Sign in\"', (t) async {\n  expect(b(), 1);\n});\n"
    root = switch_root(tmp_path, "test/a_test.dart", KEPT + gone)
    (root / "test/a_test.dart").write_text(KEPT)
    (root / "features/x").mkdir(parents=True)
    (root / "features/x/PLAN.md").write_text(
        "Removed test: test/a_test.dart :: Sign in :: wrong name\n"
    )
    with pytest.raises(ValueError, match=r'test/a_test\.dart :: "Sign in"'):
        validate_suppressions(root, "HEAD")


def test_a_quoted_removal_does_not_also_excuse_an_unquoted_test_title(
    tmp_path: Path,
) -> None:
    gone = (
        "testWidgets('\"null\"', (t) async {\n  expect(b(), 1);\n});\n"
        "testWidgets('null', (t) async {\n  expect(c(), 1);\n});\n"
    )
    root = switch_root(tmp_path, "test/a_test.dart", KEPT + gone)
    (root / "test/a_test.dart").write_text(KEPT)
    (root / "features/x").mkdir(parents=True)
    (root / "features/x/PLAN.md").write_text(
        'Removed test: test/a_test.dart :: "null" :: only the quoted case left\n'
    )
    with pytest.raises(ValueError, match=r"test/a_test\.dart :: null\b"):
        validate_suppressions(root, "HEAD")
