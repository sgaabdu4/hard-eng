"""A plan's `Removed test:` and `Removed test file:` lines and the lost-assertion text that asks for them."""

from pathlib import Path

import pytest
from comments import validate_suppressions
from test_comments import ASSERTS, OFF, switch_root


@pytest.mark.parametrize(
    ("path", "kept", "removed", "name"),
    [
        (
            "tests/test_a.py",
            "def test_keeps():\n    assert a() == 1\n",
            "def test_two():\n    assert a() == 1\n",
            "test_two",
        ),
        (
            "src/a.test.ts",
            "it('keeps a', () => {\n  expect(a()).toBe(1);\n});\n",
            "it('adds two numbers', () => {\n  expect(a()).toBe(1);\n});\n",
            "adds two numbers",
        ),
        (
            "test/a_test.dart",
            "testWidgets('keeps a', (t) async {\n  expect(a(), 1);\n});\n",
            "testWidgets('shows a title', (t) async {\n  expect(a(), 1);\n});\n",
            "shows a title",
        ),
    ],
)
def test_a_record_written_the_way_the_message_says_is_accepted(
    tmp_path: Path, path: str, kept: str, removed: str, name: str
) -> None:
    root = switch_root(tmp_path, path, kept + removed)
    (root / path).write_text(kept)
    with pytest.raises(ValueError, match=OFF) as error:
        validate_suppressions(root, "HEAD")
    message = str(error.value)
    assert "the function name for a Python test" in message
    assert "the text between the quotes for it(), test() and testWidgets()" in message
    (root / "features/x").mkdir(parents=True)
    record = f"Removed test: {path} :: {name} :: test keeps proves it"
    (root / "features/x/PLAN.md").write_text(f"# Plan\n\n{record}\n")
    validate_suppressions(root, "HEAD")


def test_the_lost_assertion_message_says_what_the_record_covers(
    tmp_path: Path,
) -> None:
    name, text = ASSERTS[0]
    root = switch_root(tmp_path, name, text)
    (root / name).write_text(text.replace("assert g()\n", ""))
    with pytest.raises(ValueError, match=OFF) as error:
        validate_suppressions(root, "HEAD")
    message = str(error.value)
    assert "To remove a whole test, add `Removed test:" in message
    assert "the test name is the function name for a Python test" in message
    assert "For a test file gone at the head, add `Removed test file:" in message
    assert "An assertion in a test that stays must stay" in message
    assert "get an equal check" in message


TWO_TESTS = (
    "test('keeps a', () => {\n  expect(a()).toBe(1);\n});\n"
    "test('duplicate of a', () => {\n  expect(a()).toBe(1);\n});\n"
)


@pytest.mark.parametrize(
    ("entry", "passes"),
    [
        (
            "Removed test: src/a.test.ts :: duplicate of a :: 'keeps a' proves the same",
            True,
        ),
        (
            "- Removed test: `src/a.test.ts` :: `duplicate of a` :: same as keeps a",
            True,
        ),
        ("Removed test: src/a.test.ts :: duplicate of a ::", False),
        ("Removed test: src/a.test.ts :: keeps a :: wrong test named", False),
        ("Removed test: src/b.test.ts :: duplicate of a :: wrong file", False),
        ("Removed test: src/a.test.ts :: duplicate :: shared prefix only", False),
        ("Removed test: src/a.test.ts :: toBe :: name only in the body", False),
    ],
)
def test_planned_removal_with_a_reason_allows_only_the_named_test(
    tmp_path: Path, entry: str, passes: bool
) -> None:
    root = switch_root(tmp_path, "src/a.test.ts", TWO_TESTS)
    (root / "src/a.test.ts").write_text(TWO_TESTS.split("test('duplicate")[0])
    (root / "features/x").mkdir(parents=True)
    (root / "features/x/PLAN.md").write_text(f"# Plan\n\n{entry}\n")
    if passes:
        validate_suppressions(root, "HEAD")
    else:
        with pytest.raises(ValueError, match=r"tests lose 1 assertion lines net"):
            validate_suppressions(root, "HEAD")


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


@pytest.mark.parametrize("wrap", ["", "`"])
def test_a_named_removal_keeps_quote_marks_and_the_message_prints_the_name(
    tmp_path: Path, wrap: str
) -> None:
    root = switch_root(tmp_path, "test/a_test.dart", RETIRED)
    kept = RETIRED.replace(
        "  testWidgets('clears \"sent\"', (t) async {\n    expect(a(), 1);\n  });\n", ""
    )
    (root / "test/a_test.dart").write_text(kept)
    with pytest.raises(ValueError, match=OFF) as error:
        validate_suppressions(root, "HEAD")
    printed = str(error.value).split("Lost tests (path :: name): ")[1].split(". ")[0]
    assert printed == 'test/a_test.dart :: clears "sent"'
    (root / "features/x").mkdir(parents=True)
    path, name = printed.split(" :: ")
    (root / "features/x/PLAN.md").write_text(
        f"Removed test: {path} :: {wrap}{name}{wrap} :: the form left\n"
    )
    validate_suppressions(root, "HEAD")


KEEP = "test('keeps a', () => {\n  expect(a()).toBe(1);\n});\n"


@pytest.mark.parametrize(
    ("before", "passes"),
    [
        (
            KEEP
            + "test(\n  'duplicate of a',\n  () => {\n    expect(a()).toBe(1);\n  },\n);\n",
            True,
        ),
        (
            KEEP
            + "test.each([null, ''])(\n  'duplicate of a',\n  (v) => {\n"
            + "    expect(a(v)).toBe(1);\n  },\n);\n",
            True,
        ),
        (
            KEEP
            + "test.each([1])('duplicate of a again', (v) => {\n  expect(a(v)).toBe(1);\n});\n",
            False,
        ),
        (
            KEEP.replace("});", "  expect('duplicate of a').toBe(name());\n});"),
            False,
        ),
    ],
)
def test_planned_removal_names_only_a_deleted_declaration(
    tmp_path: Path, before: str, passes: bool
) -> None:
    root = switch_root(tmp_path, "src/a.test.ts", before)
    (root / "src/a.test.ts").write_text(KEEP)
    (root / "features/x").mkdir(parents=True)
    (root / "features/x/PLAN.md").write_text(
        "Removed test: src/a.test.ts :: duplicate of a :: keeps a proves it\n"
    )
    if passes:
        validate_suppressions(root, "HEAD")
    else:
        with pytest.raises(ValueError, match=r"tests lose 1 assertion lines net"):
            validate_suppressions(root, "HEAD")


NESTED = (
    "def test_keeps_a():\n    assert a()\n\n\n"
    "def test_duplicate_of_a():\n    def {helper}(value):\n        return value\n\n"
    "    assert {helper}(a())\n"
)
CASE = (
    "def test_keeps_a():\n    assert a()\n\n\n"
    "class DuplicateOfA(TestCase):\n    def runTest(self):\n"
    "        self.assertTrue(a())\n"
)


@pytest.mark.parametrize(
    ("before", "name", "passes"),
    [
        (NESTED.format(helper="check"), "test_duplicate_of_a", True),
        (NESTED.format(helper="check"), "check", False),
        (NESTED.format(helper="test_client"), "test_duplicate_of_a", True),
        (CASE, "runTest", True),
        (
            NESTED.format(helper="check").replace(
                "test_duplicate_of_a():",
                "test_duplicate_of_a(\n    value: int,\n) -> None:",
            ),
            "test_duplicate_of_a",
            True,
        ),
        (
            NESTED.format(helper="check")
            + "\n\nif LINUX:\n\n    def test_on_linux():\n        assert b()\n",
            "test_duplicate_of_a",
            False,
        ),
    ],
)
def test_planned_removal_covers_helpers_nested_in_the_named_test(
    tmp_path: Path, before: str, name: str, passes: bool
) -> None:
    root = switch_root(tmp_path, "tests/test_a.py", before)
    (root / "tests/test_a.py").write_text("def test_keeps_a():\n    assert a()\n")
    (root / "features/x").mkdir(parents=True)
    (root / "features/x/PLAN.md").write_text(
        f"Removed test: tests/test_a.py :: {name} :: test_keeps_a proves it\n"
    )
    if passes:
        validate_suppressions(root, "HEAD")
    else:
        with pytest.raises(ValueError, match=r"tests lose 1 assertion lines net"):
            validate_suppressions(root, "HEAD")
