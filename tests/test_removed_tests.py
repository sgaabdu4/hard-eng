"""The assertion balance on removed tests: deleted packages, plan names and helpers."""

import contextlib
import shutil
import subprocess
import sys
from pathlib import Path

import generated_marks
import pytest
import removed_tests
from comments import assertion_lines, validate_suppressions
from conftest import SOURCE, git, seed_repo
from project_files import keeping
from test_gate_speed import counted_git, started

LOSS = r"tests lose \d+ assertion lines net"
KEEP_TS = "test('keeps a', () => {\n  expect(a()).toBe(1);\n});\n"
KEEP_DART = "  test('keeps a', () {\n    expect(a(), 1);\n  });\n"


def put(root: Path, name: str, text: str) -> None:
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text(text)


def repo_with(tmp_path: Path, files: dict[str, str]) -> Path:
    return seed_repo(tmp_path, {"README.md": "fixture\n", **files})


def judged(root: Path, passes: bool, base: str = "HEAD") -> None:
    if passes:
        validate_suppressions(root, base)
    else:
        with pytest.raises(ValueError, match=LOSS):
            validate_suppressions(root, base)


def removal(
    tmp_path: Path, path: str, before: str, after: str | None, names: list[str]
) -> Path:
    root = repo_with(tmp_path, {path: before})
    if after is not None:
        put(root, path, after)
    return removal_of(root, path, names, after is None)


def removal_of(root: Path, path: str, names: list[str], deleted: bool = True) -> Path:
    records = "".join(
        f"Removed test: {path} :: {name} :: kept tests\n" for name in names
    )
    put(root, "features/x/PLAN.md", f"# Plan\n\n{records}")
    if deleted:
        (root / path).unlink()
    return root


def dart(*tests: str) -> str:
    return "void main() {\n" + "".join(tests) + "}\n"


PAID = "  test(\"shows label 'Paid'\", () {\n    expect(label(), 'Paid');\n  });\n"
SENT = (
    "  test('saving the form clears \"sent already\"', () {\n"
    "    expect(sent(), isFalse);\n  });\n"
)


@pytest.mark.parametrize(
    ("removed", "name", "passes"),
    [
        (PAID, "shows label 'Paid'", True),
        (PAID, "`shows label 'Paid'`", True),
        (PAID, "\"shows label 'Paid'\"", False),
        (SENT, 'saving the form clears "sent already"', True),
        (SENT, '`saving the form clears "sent already"`', True),
        (PAID, "shows label 'Paid", False),
    ],
)
def test_a_plan_name_that_ends_in_a_quote_matches_its_test(
    tmp_path: Path, removed: str, name: str, passes: bool
) -> None:
    before, after = dart(KEEP_DART, removed), dart(KEEP_DART)
    judged(removal(tmp_path, "test/a_test.dart", before, after, [name]), passes)


CARD = (
    "  testWidgets('${row.wide ? 'a' : 'b'} shows the row', (tester) async {\n"
    "    expect(find.text('a'), findsOneWidget);\n  });\n"
)


CARDS = {
    "test/a_test.dart": (dart(KEEP_DART, CARD), dart(KEEP_DART)),
    "src/a.test.ts": (
        KEEP_TS + "test(`${row.wide ? 'a' : 'b'} shows the row`, () => {\n"
        "  expect(row()).toBe(1);\n});\n",
        KEEP_TS,
    ),
    "src/a.test.js": (
        KEEP_TS + 'it(`${row.wide ? "a" : "b"} shows the row`, () => {\n'
        "  expect(row()).toBe(1);\n});\n",
        KEEP_TS,
    ),
}


@pytest.mark.parametrize(
    ("path", "name", "passes"),
    [
        ("test/a_test.dart", "${row.wide ? 'a' : 'b'} shows the row", True),
        ("test/a_test.dart", "`${row.wide ? 'a' : 'b'} shows the row`", True),
        ("test/a_test.dart", "shows the row", False),
        ("src/a.test.ts", "${row.wide ? 'a' : 'b'} shows the row", True),
        ("src/a.test.ts", "shows the row", False),
        ("src/a.test.js", '${row.wide ? "a" : "b"} shows the row', True),
    ],
)
def test_a_name_with_quotes_inside_an_interpolation_is_read_whole(
    tmp_path: Path, path: str, name: str, passes: bool
) -> None:
    before, after = CARDS[path]
    judged(removal(tmp_path, path, before, after, [name]), passes)


ROW_TEST = "  test('checks the row', () {\n    expectRow();\n  });\n"
DART_HELPER = (
    dart(KEEP_DART, ROW_TEST) + "\nvoid expectRow() {\n  expect(row(), 1);\n}\n"
)
SUMMARY = dart(
    KEEP_DART,
    "\n  void _expectSummary(Object tester) {\n    expect(summary(tester), 1);\n  }\n\n",
    "  testWidgets('shows summary', (tester) async {\n    _expectSummary(tester);\n  });\n",
)
SWIFT_KEEP = (
    "final class RowTests: XCTestCase {\n    func testKeeps() {\n"
    "        XCTAssertEqual(a(), 1)\n    }\n}\n"
)
SWIFT_HELPER = "func assertRow(_ row: Row) {\n    XCTAssertEqual(row.total, 1)\n}\n\n"
SWIFT_SUITE = (
    '@Suite("Rows") struct RowTests {\n    @Test func keeps() throws {\n'
    "        try #require(a() == 1)\n    }\n}\n"
)
PYTHON_KEEP = "def test_keeps():\n    assert a() == 1\n"


@pytest.mark.parametrize(
    ("path", "before", "after", "names", "passes"),
    [
        ("test/a_test.dart", DART_HELPER, None, ["keeps a", "expectRow"], True),
        ("test/a_test.dart", DART_HELPER, None, ["keeps a", "checks the row"], False),
        ("test/a_test.dart", SUMMARY, dart(KEEP_DART), ["_expectSummary"], True),
        (
            "src/a.test.js",
            KEEP_TS + "\nconst checkRow = row => {\n  expect(row.total).toBe(1);\n};\n",
            KEEP_TS,
            ["checkRow"],
            True,
        ),
        (
            "Tests/AppTests/RowTests.swift",
            f"import XCTest\n\n{SWIFT_HELPER}{SWIFT_KEEP}",
            None,
            ["assertRow"],
            False,
        ),
        (
            "Tests/AppTests/RowTests.swift",
            f"import Testing\n\n{SWIFT_HELPER}{SWIFT_SUITE}",
            None,
            ["assertRow"],
            False,
        ),
        (
            "Tests/AppTests/RowTests.swift",
            (
                "import XCTest\n\nfinal class RowTests: XCTestCase {\n"
                "    func testDecodes() throws {\n"
                "        struct Payload: Decodable {\n            let id: Int\n        }\n"
                "        XCTAssertEqual(try decode(Payload.self).id, 1)\n    }\n}\n"
            ),
            None,
            ["RowTests"],
            True,
        ),
        (
            "test/a_test.dart",
            dart(
                KEEP_DART,
                "\n  void expectRow(Row row) {\n    expect(row.total, 1);\n  }\n",
            ),
            dart(KEEP_DART),
            ["expectRow"],
            True,
        ),
        (
            "src/a.test.ts",
            "const checkRows = <T>(rows: T[]) => {\n  expect(rows.length).toBe(1);\n};\n\n"
            + KEEP_TS,
            KEEP_TS,
            ["checkRows"],
            True,
        ),
        (
            "src/a.test.ts",
            "function expectRow(row: Row) {\n  expect(row.total).toBe(1);\n}\n\n"
            + KEEP_TS,
            KEEP_TS,
            ["expectRow"],
            True,
        ),
        (
            "src/a.test.ts",
            "const expectRow = (row: Row): void => {\n  expect(row.total).toBe(1);\n};\n\n"
            + KEEP_TS,
            KEEP_TS,
            ["expectRow"],
            True,
        ),
        (
            "src/a.test.js",
            "async function expectRow(row) {\n  expect(await row.total()).toBe(1);\n}\n\n"
            + KEEP_TS,
            KEEP_TS,
            ["expectRow"],
            True,
        ),
        (
            "Tests/AppTests/RowTests.swift",
            f"import XCTest\n\n{SWIFT_HELPER}{SWIFT_KEEP}",
            f"import XCTest\n\n{SWIFT_KEEP}",
            ["assertRow"],
            True,
        ),
        (
            "tests/test_a.py",
            f"def check_row(row):\n    assert row.total == 1\n\n\n{PYTHON_KEEP}",
            PYTHON_KEEP,
            ["check_row"],
            True,
        ),
    ],
)
def test_a_helper_with_assertions_is_named_by_its_function_name(
    tmp_path: Path,
    path: str,
    before: str,
    after: str | None,
    names: list[str],
    passes: bool,
) -> None:
    judged(removal(tmp_path, path, before, after, names), passes)


@pytest.mark.parametrize(
    ("line", "name"),
    [
        ("export default async function* rows<T>(", "rows"),
        ("function *rows(", None),
        ("exporter function rows(", None),
        ("@objc(rows) private static func rows(", "rows"),
        ("@objc(rows)func rows(", None),
        ("privatefunc rows(", None),
        ("Map<String, int>? rows<T>(", "rows"),
        ("int? rows(", None),
        ("integer rows(", None),
        ("void main(", None),
        ("export const rows: Rows = async (", "rows"),
        ("const rows = functional", None),
        ("const rows = row => {", "rows"),
        ("const rows = async row => {", "rows"),
        ("const rows = row.map(cell => cell)", None),
        ("const rows = row >= 1", None),
        ("const rows = <T>(", "rows"),
        ("const rows = <Row />", None),
        ("const rows == (", None),
    ],
)
def test_a_line_names_a_helper_only_in_a_helper_form(
    line: str, name: str | None
) -> None:
    assert removed_tests.helper_name(line) == name


@pytest.mark.parametrize(
    ("line", "function", "block"),
    [
        ("    async  def check():", True, True),
        ("    asyncdef check():", False, False),
        ("    def", False, False),
        ("    class Row:", False, True),
        ("    classy = 1", False, False),
        ("    async fn run() {", False, False),
    ],
)
def test_a_python_line_opens_a_function_or_block_only_in_its_own_form(
    line: str, function: bool, block: bool
) -> None:
    started = removed_tests.test_start(line.lstrip())
    found = (
        bool(started and started[0] == "def"),
        bool(started and started[0] in ("def", "class")),
    )
    assert found == (function, block)


@pytest.mark.parametrize(
    ("line", "start"),
    [
        ("pub(crate) async fn adds() {", ("fn", "adds", None)),
        ("pub(crate)fn adds() {", None),
        ("pubfn adds() {", None),
        ("pub fn", None),
        ("fn\t1x()", ("fn", "1x", None)),
        ("testWidgets('shows', (tester) async {", ("call", None, "'")),
        ("test.each([1])('adds', () => {", ("call", None, None)),
        ("test.('adds', () => {", None),
        ("itemize('adds')", None),
        ('Deno.test( "reads", () => {', ("call", None, '"')),
        ("describe ('rows', () {", None),
        ("Glados<int>(any.int).test('adds', (x) {", ("call", None, None)),
        ("Glados²(any.int).test('adds', (x) {", None),
        ("Glados(any.int).test", None),
        ("final class RowTests: XCTestCase {", ("class", "RowTests", None)),
        ("final  class Rows {", ("class", "Rows", None)),
        ("final classes = rows;", None),
        ("finalclass Rows {", None),
        ('@Suite("Rows") struct RowTests {', ("class", "RowTests", None)),
        ("@MainActor public final class Rows {", ("class", "Rows", None)),
        ("@pytest.fixture", None),
        ("@Suite structs Rows {", None),
        ("structure = rows", None),
        ("public func rows() {", None),
    ],
)
def test_a_line_starts_a_test_only_in_a_test_start_form(
    line: str, start: tuple[str, str | None, str | None] | None
) -> None:
    assert removed_tests.test_start(line) == start


@pytest.mark.parametrize(
    ("line", "records"),
    [
        (
            "- Removed test: `a.py` :: 'checks the row' :: kept",
            {("a.py", "'checks the row'")},
        ),
        (
            "- Removed test: `a.py` :: `checks the row` :: kept",
            {("a.py", "`checks the row`"), ("a.py", "checks the row")},
        ),
        ("Removed test:a.py::b :: c :: d", {("a.py", "b")}),
        ("-Removed test: a.py :: b :: c", set()),
        ("Removed test: a.py :: b ::  ", set()),
        ("Removed test: a.py :: b", set()),
        ("- Removed test: a.py ::: x :: y", {("a.py", ": x")}),
        ("- Removed test:  :: x :: y", {(" ", "x")}),
    ],
)
def test_a_plan_line_records_a_removed_test_only_in_the_full_form(
    line: str, records: set[tuple[str, str]]
) -> None:
    added = {"features/x/PLAN.md": [(1, line)]}
    assert removed_tests.recorded_removals(added) == records


@pytest.mark.parametrize(
    ("lines", "name"),
    [
        (["  test.each([1, 2])('adds %s', (n) => {"], "adds %s"),
        (["  test.eachx([1])('adds', () => {"], None),
        (['Glados2(any.int, (any.str)).test("adds", (x, y) {'], "adds"),
        (["Glados(((a))).test('adds', (x) {"], None),
        (["pub(crate) async fn adds() {"], "adds"),
        (["  test(", "    'adds',"], "adds"),
        (["  it('adds", "  more"], None),
        (["def ", "    adds():"], "adds"),
        (["  test('it\\'s', () {"], "it\\'s"),
        (["  test('a', () {", "  })", "  test('b"], "a"),
    ],
)
def test_a_test_start_gives_its_name_only_in_a_named_form(
    lines: list[str], name: str | None
) -> None:
    assert removed_tests.test_name(list(enumerate(lines))) == name


@pytest.mark.parametrize(
    ("line", "names"),
    [
        ("final label = 'class Row';", ["label"]),
        ("final label = 'it\\'s'; class Row {", ["label", "Row"]),
        ("final label = 'open; class Row {", ["label", "Row"]),
    ],
)
def test_a_definition_inside_a_closed_string_is_not_a_name(
    line: str, names: list[str]
) -> None:
    assert removed_tests.defined_names(line) == names


@pytest.mark.parametrize(
    ("line", "names"),
    [
        ("let a, b = 1", ["b"]),
        ("let a,b = 1", []),
        ("final Map<String, int> counts = {};", ["counts"]),
        ("export const handler: Handler = () => 1;", ["handler"]),
        ("exports const x = 1", []),
        ("type Row<T> = {", ["Row"]),
        ("count: int = 0", ["count"]),
        ("x == y", []),
        ("build() {", ["build"]),
        ("Future<void> main() async {", ["main"]),
        ("int\tvalue(", ["value"]),
        ("static int get(x) { class Inner", ["get", "Inner"]),
        ("undef x", []),
    ],
)
def test_a_line_defines_a_name_only_in_a_definition_form(
    line: str, names: list[str]
) -> None:
    assert removed_tests.defined_names(line) == names


@pytest.mark.parametrize(
    ("name", "line", "counted"),
    [
        ("test/a_test.dart", "    expect(value(), 1);", True),
        ("test/a_test.dart", "    // expect(value(), 1);", False),
        ("test/a_test.dart", "    expect (value(), 1);", False),
        ("test/a_test.dart", "    final link = 'http://x'; expect(a, 1);", True),
        ("src/a.test.ts", "  assert.equal(a, 1);", True),
        ("Tests/A.swift", "    XCTAssertEqual(a, 1)", True),
        ("Tests/A.swift", "    #require(a)", True),
        ("Tests/A.swift", "    // XCTAssertEqual(a, 1)", False),
        ("tests/test_a.py", "    assert a == 1", True),
        ("tests/test_a.py", "    # assert a == 1", False),
        ("tests/test_a.py", "    expect(a)", False),
        ("tests/test_a.py", "    a = 1  # assert later", True),
    ],
)
def test_a_line_counts_as_an_assertion_only_outside_a_comment(
    name: str, line: str, counted: bool
) -> None:
    assert bool(assertion_lines(name, [(1, line)])) == counted


ROBOT = (
    "\nclass Robot {\n  void expectShown() {\n    expect(shown(), isTrue);\n  }\n}\n"
)


@pytest.mark.parametrize(
    ("path", "before", "after", "name"),
    [
        (
            "test/a_test.dart",
            dart(
                KEEP_DART,
                "  test('checks the row', () {\n    void check() {\n"
                "      expect(row(), 1);\n    }\n    check();\n  });\n",
            ),
            dart(KEEP_DART),
            "checks the row",
        ),
        (
            "src/a.test.ts",
            KEEP_TS + "test('checks the row', () => {\n  function check() {\n"
            "    expect(row()).toBe(1);\n  }\n  check();\n});\n",
            KEEP_TS,
            "checks the row",
        ),
        ("test/a_test.dart", dart(KEEP_DART) + ROBOT, None, "Robot"),
    ],
)
def test_a_helper_inside_a_test_or_class_stays_with_it(
    tmp_path: Path, path: str, before: str, after: str | None, name: str
) -> None:
    judged(removal(tmp_path, path, before, after, ["keeps a", name]), True)


def test_the_loss_message_says_how_to_name_a_helper(tmp_path: Path) -> None:
    before = KEEP_TS + KEEP_TS.replace("keeps a", "keeps b")
    root = removal(tmp_path, "src/a.test.ts", before, KEEP_TS, [])
    with pytest.raises(ValueError, match=LOSS) as error:
        validate_suppressions(root, "HEAD")
    assert "or for a helper with assertions" in str(error.value)
    assert "`Removed test: <path> :: <test name> :: " in str(error.value)


KEEP_CODE = {"keep/value.py": "def value():\n    return 2\n"}
OWNER_FORMS = (
    dart(
        "  test('saving the form clears \"sent already\"', () {\n"
        "    expect(value(), 1);\n  });\n",
        "  testWidgets('${row.wide ? 'a' : 'b'} shows the row', (tester) async {\n"
        "    _expectSummary(tester);\n  });\n",
    )
    + "\nvoid _expectSummary(Object tester) {\n  expect(value(), 1);\n}\n"
)
PACKAGES = {
    "pubspec.yaml": {
        "pkg/pubspec.yaml": "name: pkg\n",
        "pkg/lib/value.dart": "int value() => 1;\n",
        "pkg/test/value_test.dart": f"import 'package:pkg/value.dart';\n\n{OWNER_FORMS}",
    },
    "package.json": {
        "pkg/package.json": '{"name": "pkg"}\n',
        "pkg/src/value.ts": "export const value = () => 1;\n",
        "pkg/src/value.test.ts": "import { value } from './value';\n\n"
        "test('reads the value', () => {\n  expect(value()).toBe(1);\n});\n",
    },
    "deno.json": {
        "pkg/deno.json": "{}\n",
        "pkg/value.ts": "export const value = () => 1;\n",
        "pkg/value_test.ts": "import { value } from './value.ts';\n\n"
        "Deno.test('reads the value', () => {\n  assertEquals(value(), 1);\n});\n",
    },
    "Cargo.toml": {
        "pkg/Cargo.toml": '[package]\nname = "pkg"\n',
        "pkg/src/lib.rs": "pub fn value() -> i32 {\n    1\n}\n",
        "pkg/tests/value.rs": "use pkg::value;\n\n#[test]\n"
        "fn reads_the_value() {\n    assert_eq!(value(), 1);\n}\n",
    },
    "pyproject.toml": {
        "pkg/pyproject.toml": '[project]\nname = "pkg"\n',
        "pkg/src/value.py": "def value():\n    return 1\n",
        "pkg/tests/test_value.py": "from value import value\n\n\n"
        "def test_reads_the_value():\n    assert value() == 1\n",
    },
    "deno.jsonc": {
        "pkg/deno.jsonc": "{\n  // tasks\n}\n",
        "pkg/value.ts": "export const value = () => 1;\n",
        "pkg/value_test.ts": "import { value } from './value.ts';\n\n"
        "Deno.test('reads the value', () => {\n  assertEquals(value(), 1);\n});\n",
    },
    "go.mod": {
        "pkg/go.mod": "module example.com/pkg\n\ngo 1.22\n",
        "pkg/value.go": "package pkg\n\nfunc Value() int {\n\treturn 1\n}\n",
        "pkg/tools/value.py": "def value():\n    return 1\n",
        "pkg/tools/test_value.py": "from value import value\n\n\n"
        "def test_reads_the_value():\n    assert value() == 1\n",
    },
    "Package.swift": {
        "pkg/Package.swift": "// swift-tools-version:5.9\nimport PackageDescription\n\n"
        'let package = Package(name: "pkg")\n',
        "pkg/Sources/pkg/value.swift": "public func value() -> Int {\n    1\n}\n",
        "pkg/Tests/pkgTests/valueTests.swift": "import XCTest\n@testable import pkg\n\n"
        "final class valueTests: XCTestCase {\n    func testReads() {\n"
        "        XCTAssertEqual(value(), 1)\n    }\n}\n",
    },
}


def package_root(tmp_path: Path, manifest: str = "pubspec.yaml") -> tuple[Path, str]:
    files = {**KEEP_CODE, "pkg/.gitignore": "build/\n", **PACKAGES[manifest]}
    root = repo_with(tmp_path, files)
    return root, git(root, "rev-parse", "HEAD")


@pytest.mark.parametrize("form", ["git rm", "rm", "rm files", "commit", "untrack"])
@pytest.mark.parametrize("manifest", sorted(PACKAGES))
def test_deleting_a_whole_package_excuses_its_removed_tests(
    tmp_path: Path, manifest: str, form: str
) -> None:
    root, base = package_root(tmp_path, manifest)
    put(root, "pkg/build/out.txt", "built\n")
    if form == "rm":
        shutil.rmtree(root / "pkg")
    elif form == "rm files":
        for name in git(root, "ls-files", "pkg").splitlines():
            (root / name).unlink()
    elif form == "untrack":
        git(root, "rm", "-rq", "--cached", "pkg")
        put(root, ".gitignore", "pkg/\n")
    else:
        git(root, "rm", "-rq", "pkg")
    if form == "commit":
        git(root, "commit", "-qm", "delete the package")
    judged(root, True, base)


def test_a_package_with_an_empty_manifest_is_excused_when_deleted(
    tmp_path: Path,
) -> None:
    root, _ = package_root(tmp_path)
    put(root, "pkg/pubspec.yaml", "")
    git(root, "commit", "-qam", "empty the manifest")
    git(root, "rm", "-rq", "pkg")
    judged(root, True, git(root, "rev-parse", "HEAD"))


@pytest.mark.parametrize("renames", ["true", "false"])
@pytest.mark.parametrize("committed", [False, True])
def test_a_package_whose_code_moved_keeps_its_test_balance(
    tmp_path: Path, committed: bool, renames: str
) -> None:
    root, base = package_root(tmp_path)
    git(root, "config", "diff.renames", renames)
    (root / "app/lib").mkdir(parents=True)
    git(root, "mv", "pkg/lib/value.dart", "app/lib/value.dart")
    git(root, "rm", "-rq", "pkg")
    if committed:
        git(root, "commit", "-qm", "move the code, delete the rest")
    judged(root, False, base)


def test_a_go_package_whose_code_moved_keeps_its_test_balance(tmp_path: Path) -> None:
    root, base = package_root(tmp_path, "go.mod")
    git(root, "mv", "pkg/value.go", "value.go")
    git(root, "rm", "-rq", "pkg")
    judged(root, False, base)


def test_a_swift_package_whose_c_target_moved_keeps_its_test_balance(
    tmp_path: Path,
) -> None:
    root, _ = package_root(tmp_path, "Package.swift")
    put(root, "pkg/Sources/clib/value.c", "int value(void) { return 1; }\n")
    git(root, "add", ".")
    git(root, "commit", "-qm", "a C target")
    base = git(root, "rev-parse", "HEAD")
    (root / "clib").mkdir()
    git(root, "mv", "pkg/Sources/clib/value.c", "clib/value.c")
    git(root, "rm", "-rq", "pkg")
    judged(root, False, base)


def test_a_manifest_paired_with_a_new_package_is_not_moved_code(tmp_path: Path) -> None:
    root, base = package_root(tmp_path, "Package.swift")
    manifest = (root / "pkg/Package.swift").read_text()
    git(root, "rm", "-rq", "pkg")
    put(root, "new/Package.swift", manifest)
    put(root, "new/Sources/new/other.swift", "public func other() -> Int {\n    2\n}\n")
    git(root, "add", "new")
    judged(root, True, base)


def test_a_move_to_untracked_files_passes_until_they_are_added(tmp_path: Path) -> None:
    root, base = package_root(tmp_path)
    put(root, "app/lib/value.dart", (root / "pkg/lib/value.dart").read_text())
    git(root, "rm", "-rq", "pkg")
    judged(root, True, base)
    git(root, "add", "app")
    judged(root, False, base)


@pytest.mark.parametrize(
    ("files", "deleted"),
    [
        (PACKAGES["pubspec.yaml"], ["pkg/pubspec.yaml", "pkg/test"]),
        (
            {
                name.removeprefix("pkg/"): text
                for name, text in PACKAGES["package.json"].items()
            },
            ["package.json", "src"],
        ),
    ],
)
def test_deleting_part_of_a_package_still_counts_its_tests(
    tmp_path: Path, files: dict[str, str], deleted: list[str]
) -> None:
    root = repo_with(tmp_path, {**KEEP_CODE, **files})
    git(root, "rm", "-rq", *deleted)
    judged(root, False)


PUBSPEC = "description: A package.\nversion: 1.0.0\nenvironment:\n  sdk: ^3.5.0\n"
TWO_TESTS = (
    "import 'package:{0}/value.dart';\n\nvoid main() {{\n"
    "  test('reads the value', () {{\n    expect(value(), 1);\n  }});\n"
    "  test('reads it twice', () {{\n    expect(value(), 1);\n  }});\n}}\n"
)


TEMPLATE = (
    "import 'package:flutter/material.dart';\n\nvoid main() {{\n"
    "  runApp(const MaterialApp(home: Text('{0}')));\n}}\n"
)


@pytest.mark.parametrize(
    ("paired", "template", "passes"),
    [
        pytest.param(False, False, True, id="new names"),
        pytest.param(True, False, True, id="same test name"),
        pytest.param(False, True, False, id="code from one template reads as a move"),
    ],
)
def test_a_package_replaced_by_a_similar_new_one_takes_its_tests(
    tmp_path: Path, paired: bool, template: bool, passes: bool
) -> None:
    files = {
        "old/pubspec.yaml": f"name: old\n{PUBSPEC}",
        "old/lib/value.dart": "int value() => 1;\n",
        "old/lib/main.dart": TEMPLATE.format("old"),
        "old/test/value_test.dart": TWO_TESTS.format("old"),
    }
    root, base = package_root(tmp_path)
    for name, text in files.items():
        put(root, name, text)
    git(root, "add", ".")
    git(root, "commit", "-qm", "the old package")
    base = git(root, "rev-parse", "HEAD")
    git(root, "rm", "-rq", "old")
    put(root, "new/pubspec.yaml", f"name: new\n{PUBSPEC}")
    put(root, "new/lib/other.dart", "String other(String a, String b) => a + b;\n")
    kept = TWO_TESTS.format("new").split("  test('reads it twice'")[0] + "}\n"
    put(root, f"new/test/{'value' if paired else 'other'}_test.dart", kept)
    if template:
        put(root, "new/lib/main.dart", TEMPLATE.format("new"))
    git(root, "add", "new")
    judged(root, passes, base)


EDITED = {
    "pkg/pubspec.yaml": "name: other\n",
    "pkg/test/value_test.dart": "void main() {}\n",
}
TRIMMED = {**EDITED, "pkg/pubspec.yaml": ""}


@pytest.mark.parametrize(
    ("deleted", "edited", "diffs"),
    [
        ("pkg", {}, 1),
        ("pkg/test", {}, 0),
        (None, EDITED, 0),
        ("pkg/test", {"pkg/pubspec.yaml": "name: other\n"}, 0),
        (None, TRIMMED, 0),
    ],
)
def test_a_rename_diff_starts_only_when_a_manifest_is_deleted(
    tmp_path: Path, deleted: str | None, edited: dict[str, str], diffs: int
) -> None:
    root, _ = package_root(tmp_path)
    if deleted:
        git(root, "rm", "-rq", deleted)
    for name, text in edited.items():
        put(root, name, text)
    with counted_git() as starts, contextlib.suppress(ValueError):
        validate_suppressions(root, "HEAD")
    assert started(starts, "--name-status") == diffs, starts


LONE = {
    "lone/pubspec.yaml": "name: lone\n",
    "lone/lib/lone.dart": "int loneValue() => 1;\n",
    "lone/test/lone_test.dart": "import 'package:lone/lone.dart';\n\nvoid main() {\n"
    "  test('reads it', () {\n    expect(loneValue(), 1);\n  });\n}\n",
}


def test_a_package_whose_tests_use_only_its_own_names_starts_no_rename_diff(
    tmp_path: Path,
) -> None:
    root = repo_with(tmp_path, {**KEEP_CODE, **LONE})
    git(root, "rm", "-rq", "lone")
    with counted_git() as starts:
        validate_suppressions(root, "HEAD")
    assert started(starts, "--name-status") == 0, starts


def test_a_check_from_the_branch_point_reads_moves_from_its_own_diff(
    tmp_path: Path,
) -> None:
    root, _ = package_root(tmp_path)
    git(root, "rm", "-rq", "pkg")
    with counted_git() as starts:
        validate_suppressions(root, None)
    assert started(starts, "--name-status") == 0, starts


def test_a_refused_package_move_starts_one_rename_diff_in_a_check(
    tmp_path: Path,
) -> None:
    root, _ = package_root(tmp_path)
    git(root, "branch", "-M", "main")
    git(root, "mv", "pkg", "moved")
    put(root, "moved/test/value_test.dart", dart("  test('keeps it', () {});\n"))
    with (
        keeping("references"),
        counted_git() as starts,
        pytest.raises(ValueError, match=LOSS),
    ):
        validate_suppressions(root, "HEAD")
    assert started(starts, "--name-status") == 1, starts


LEGACY_TEST = (
    "import { legacy } from './legacy';\n\n"
    "function render(ui) {\n  expect(ui.shown).toBe(true);\n}\n\n"
    "test('legacy works', () => {\n  render(legacy());\n});\n"
)


@pytest.mark.parametrize(("names", "passes"), [([], False), (["render"], True)])
def test_a_helper_beside_the_import_of_retired_code_needs_its_own_line(
    tmp_path: Path, names: list[str], passes: bool
) -> None:
    files = {"src/legacy.ts": "export const legacy = () => ({ shown: true });\n"}
    root = repo_with(tmp_path, {**files, "src/legacy.test.ts": LEGACY_TEST})
    (root / "src/legacy.ts").unlink()
    judged(removal_of(root, "src/legacy.test.ts", names), passes)


SIZE_CHECK = """
import sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import change_size
print(change_size.size_verdict(Path(sys.argv[2]), point="HEAD")[1])
print("removed_tests" in sys.modules)
"""


def test_a_test_line_edit_loads_no_removed_test_helpers(tmp_path: Path) -> None:
    root = repo_with(
        tmp_path, {"tests/test_app.py": "def test_value():\n    assert 1\n"}
    )
    put(root, "tests/test_app.py", "def test_value():\n    assert 2\n")
    command = [sys.executable, "-c", SIZE_CHECK, str(SOURCE / ".hooks"), str(root)]
    result = subprocess.run(command, capture_output=True, text=True, check=True)
    assert result.stdout.splitlines() == [
        "it removes lines from the test file tests/test_app.py",
        "False",
    ]


BALANCE_LOADS = """
import contextlib
import sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import comments
with contextlib.suppress(ValueError):
    comments.validate_suppressions(Path(sys.argv[2]), "HEAD")
print("removed_tests" in sys.modules)
"""


@pytest.mark.parametrize(
    ("gone", "plan", "loaded"),
    [
        (["src/value.test.ts"], "", "True"),
        (
            ["src/value.test.ts"],
            "- Removed test: src/value.test.ts :: reads it :: gone\n",
            "True",
        ),
        (["src/value.test.ts", "src/value.ts"], "", "True"),
        (["src/value.ts"], "", "False"),
    ],
)
def test_only_a_removal_of_a_test_loads_the_removed_test_helpers(
    tmp_path: Path, gone: list[str], plan: str, loaded: str
) -> None:
    root = repo_with(
        tmp_path,
        {
            "src/value.ts": "export const value = () => 1;\n",
            "src/value.test.ts": "test('reads it', () => {\n  expect(value()).toBe(1);\n});\n",
            "features/x/PLAN.md": "# X\n",
        },
    )
    for name in gone:
        (root / name).unlink()
    put(root, "features/x/PLAN.md", f"# X\n\n{plan}")
    command = [sys.executable, "-c", BALANCE_LOADS, str(SOURCE / ".hooks"), str(root)]
    result = subprocess.run(command, capture_output=True, text=True, check=True)
    assert result.stdout.split() == loaded.split()


def test_only_a_removal_of_code_lists_the_files_that_still_use_its_names(
    tmp_path: Path,
) -> None:
    files = {"src/value.ts": "export const value = () => 1;\n"}
    listings = []
    for gone in (["src/value.test.ts"], ["src/value.test.ts", "src/value.ts"]):
        root = repo_with(
            tmp_path / str(len(gone)), {**files, "src/value.test.ts": KEEP_TS}
        )
        for name in gone:
            (root / name).unlink()
        with counted_git() as starts, contextlib.suppress(ValueError):
            validate_suppressions(root, "HEAD")
        listings.append(started(starts, "ls-files", "--cached", "--others"))
    assert listings[0] == 0 < listings[1], listings


def code_removal(tmp_path: Path, kept: str, held: bool) -> Path:
    files = {
        "src/value.ts": "export const value = () => 1;\n",
        "src/kept.ts": kept,
        "src/value.test.ts": "test('reads it', () => {\n  expect(value()).toBe(1);\n});\n",
    }
    root = repo_with(tmp_path, files)
    (root / "src/value.test.ts").unlink()
    (root / "src/value.ts").unlink()
    if held:
        generated_marks.listed_with_blobs(root)
    return root


@pytest.mark.parametrize("held", [False, True])
@pytest.mark.parametrize(
    ("kept", "passes"),
    [("export const values = [];\n", True), ("export const value = 2;\n", False)],
)
def test_a_removed_name_counts_as_retired_only_when_no_kept_word_is_it(
    tmp_path: Path, kept: str, passes: bool, held: bool
) -> None:
    judged(code_removal(tmp_path, kept, held), passes)


@pytest.mark.parametrize(
    ("start", "held"), [("repo", True), ("repo/src", False), ("link", True)]
)
def test_a_listing_is_held_only_for_the_repository_top(
    tmp_path: Path, start: str, held: bool
) -> None:
    root = repo_with(tmp_path, {"src/value.ts": "export const value = 1;\n"})
    (tmp_path / "link").symlink_to(root)
    generated_marks.reset()
    generated_marks.listed_with_blobs(tmp_path / start)
    assert (generated_marks.held_listing(tmp_path / start) is not None) == held
    assert (generated_marks.held_listing(root) is not None) == held


def test_a_removal_of_code_reads_the_file_listing_the_check_already_holds(
    tmp_path: Path,
) -> None:
    root = code_removal(tmp_path, "export const values = [];\n", True)
    with counted_git() as starts:
        validate_suppressions(root, "HEAD")
    assert started(starts, "ls-files", "--cached", "--others") == 0, starts
