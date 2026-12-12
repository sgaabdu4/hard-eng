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


FILE_LINE = "Removed test file: test/a_test.dart :: the app left"
LISTED = "- Removed test file: `test/a_test.dart` :: the app left"


@pytest.mark.parametrize(
    ("entry", "state", "passes"),
    [
        (FILE_LINE, "deleted", True),
        (LISTED, "deleted", True),
        (FILE_LINE, "kept", False),
        (LISTED, "kept", False),
        (FILE_LINE, "dangling link", False),
        (FILE_LINE.replace("a_test", "b_test"), "deleted", False),
        ("Removed test file: test/a_test.dart ::", "deleted", False),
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
    (root / "features/x").mkdir(parents=True)
    (root / "features/x/PLAN.md").write_text(f"# Plan\n\n{entry}\n")
    if passes:
        validate_suppressions(root, "HEAD")
    else:
        with pytest.raises(ValueError, match=r"tests lose 3 assertion lines net"):
            validate_suppressions(root, "HEAD")


KEPT = "testWidgets('keeps a', (t) async {\n  expect(a(), 1);\n});\n"


@pytest.mark.parametrize(
    ("title", "wrap"),
    [('clears "sent"', ""), ('clears "sent"', "`"), ("::1 is loopback", "")],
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
        f"Removed test: {path} :: {wrap}{name}{wrap} :: the form left\n"
    )
    validate_suppressions(root, "HEAD")
