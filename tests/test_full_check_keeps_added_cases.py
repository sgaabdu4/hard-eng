"""The full check skips the changed-file comment check and the added-line switch-off scan, so its whole-project pass must refuse every case they refuse."""

import re
from collections.abc import Callable
from pathlib import Path

import comments
import pytest
from conftest import commit, git, init
from switch_off_forms import RETRY_FORMS, RETRY_LINES, RUFF_FORMS, SWITCHES, TEST_FLAGS

FINDING = re.compile(r"([^\s;]+:\d+) (?:adds|holds) ([^;\n]+)")
LOSS = re.compile(r"tests lose \d+ assertion lines net")
CONFIG = ".gitleaks.toml"

FORMS = [
    ("a.py", "x = 1  # no" + "qa\n"),
    ("a.ts", "// @ts-" + "ignore\nconst a = 1;\n"),
    ("a.md", "see gitleaks" + ":allow here\n"),
    ("a.yml", "key: x  # gitleaks" + ":allow\n"),
    ("a.json", '{"k": "gitleaks' + ':allow"}\n'),
    ("a.txt", "no" + "semgrep here\n"),
    ("a.py", "# first\n# second\nx = 1\n"),
    ("a.sh", "echo\n# first\n# second\n"),
    ("sub/.gitleaksignore", "abc:config.yml:generic-api-key:1\n"),
    (".semgrepignore", "src/\n"),
]

SWIFT_XCODE_FORMS = [
    (
        "ios/Runner/Box.swift",
        "let a = 1\n// swift-format-" + "ignore: AlwaysUseLowerCamelCase\n",
    ),
    ("ios/RunnerTests/RunnerTests.swift", "let a = 1\ntry XCT" + 'Skip("later")\n'),
    (
        "ios/RunnerTests/RunnerTests.swift",
        "let a = 1\n@Test(.dis" + 'abled("later")) func a() {}\n',
    ),
    (
        "ios/RunnerTests/RunnerTests.swift",
        "@Test(\n  .tags(.slow),\n  .dis"
        + 'abled(\n    "reason"\n  )\n)\nfunc a() {}\n',
    ),
    (
        "ios/Runner.xcodeproj/xcshareddata/xcschemes/Runner.xcscheme",
        "let a = 1\n<Skipped" + "Tests>\n",
    ),
    (
        "ios/Runner.xcodeproj/xcshareddata/xcschemes/Runner.xcscheme",
        "let a = 1\n<Selected" + "Tests>\n",
    ),
    (
        "ios/Runner.xcodeproj/xcshareddata/xcschemes/Runner.xcscheme",
        'let a = 1\nskipped = "YES"\n',
    ),
    ("ios/Runner.xctestplan", 'let a = 1\n"skippedTests" : [\n'),
    ("ios/RunnerTests/Basic.swift", "@Test(.dis" + "abled())\nfunc a() {}\n"),
    ("ios/RunnerTests/Suite.swift", "@Suite(.dis" + "abled(if: ready))\nstruct A {}\n"),
    (
        "ios/RunnerTests/Closes.swift",
        '@Test("closes )", .dis' + 'abled("later"))\nfunc a() {}\n',
    ),
    ("ios/Runner/Comments.swift", "// first\n// second\nlet a = 1\n"),
    ("ios/Runner/Docs.swift", "/// Opens.\n/// Twice.\nlet a = 1\n"),
]

EXTRA_FORMS = [
    ("app.py", "ok = 1\nx = 1  # pyre-ig" + "nore\n"),
    ("app.py", "ok = 1\nx = 1  # pyre-ig" + "nore[16]\n"),
    ("app.py", "ok = 1\nx = 1  # pyre-fix" + "me[16]\n"),
    *(
        (name, f"{table}\nminversion = '8'\nre" + f"tries{sign}2\n")
        for name, table, sign in (
            ("pyproject.toml", "[tool.pytest.ini_options]", " = "),
            ("pyproject.toml", "[tool.pytest]", " = "),
            ("pyproject.toml", "[ tool.pytest.ini_options ]", " = "),
            ("pytest.ini", "[pytest]", " = "),
            ("pytest.ini", "[pytest]", ": "),
            ("setup.cfg", "[tool:pytest]", " = "),
            ("pytest.toml", "[pytest]", " = "),
            (".pytest.toml", "[pytest]", " = "),
            (".pytest.ini", "[pytest]", " = "),
        )
    ),
    ("pyproject.toml", "[tool.pytest.ini_options]\nre" + "runs = 2\n"),
    ("src/list.test.ts", "const run = flag ? it.sk" + "ip : it;\n"),
    ("src/list.ts", "it.sk" + "ip('x', () => {});\n"),
    ("test/page_test.dart", "test('t', () {}, ski" + "p: offset);\n"),
    *(
        ("a.test.ts", f"{caller}.{form}(cond)('s', () => {{}});\n")
        for caller in ("it", "test", "describe")
        for form in (
            "to" + "do",
            "to" + "doIf",
            "fai" + "ling",
            "fa" + "ils",
            "i" + "f",
            "run" + "If",
        )
    ),
    *(
        ("a.test.ts", f"{form}'s', () => {{}});\n")
        for form in (
            "test.concurrent.sk" + "ip(",
            "it.concurrent.to" + "do(",
            "describe.sequential.sk" + "ip(",
            "describe.shuffle.on" + "ly(",
            "test.concurrent.sequential.fix" + "me(",
        )
    ),
]


def findings(message: str) -> set[tuple[str, str]]:
    found: set[tuple[str, str]] = set()
    for place, what in FINDING.findall(message):
        name = place.rsplit(":", 1)[0]
        found.add((name, "") if name.endswith(CONFIG) else (place, what.strip()))
    return found | {("loss", text) for text in LOSS.findall(message)}


def refused_findings(check: Callable[[], object]) -> set[tuple[str, str]]:
    try:
        check()
    except ValueError as refused:
        return findings(str(refused))
    return set()


@pytest.mark.parametrize("folder", ["", ".hooks/", ".agents/", ".claude/", "gen/"])
@pytest.mark.parametrize(("name", "text"), FORMS)
def test_both_checks_refuse_the_same_files_in_owned_exempt_and_generated_folders(
    tmp_path: Path, folder: str, name: str, text: str
) -> None:
    """The exempt folders, generated output and files that are not source files get the same answer from both checks."""
    root = tmp_path / "repo"
    init(root)
    (root / "README.md").write_text("fixture\n")
    (root / ".gitattributes").write_text(
        "".join(f"gen/{name} linguist-generated=true\n" for name, _ in FORMS)
    )
    commit(root, "baseline")
    (root / folder / name).parent.mkdir(parents=True, exist_ok=True)
    (root / folder / name).write_text(text)

    def changed() -> None:
        comments.validate_comments(root, "HEAD")
        comments.validate_suppressions(root, "HEAD")

    def full() -> None:
        comments.validate_rules(root, "HEAD", True, True)

    assert refused_findings(changed) == refused_findings(full)


def _unique_path(index: int, name: str) -> str:
    if name.startswith(".github/workflows/"):
        return f".github/workflows/case_{index}_{Path(name).name}"
    return f"case_{index}/{name}"


def test_full_check_matches_location_and_pattern_of_switch_offs_retries_and_xcode_cases(
    tmp_path: Path,
) -> None:
    """Every switch-off, retry config, comment block and Xcode/Swift form refused by the changed-file checks gets the same location and pattern from the full check."""
    root = tmp_path / "repo"
    init(root)
    (root / "README.md").write_text("fixture\n")
    commit(root, "baseline")
    cases = [
        *((name, text) for name, text, _ in SWITCHES),
        *(("app.py", f"x = 1  {form}\n") for form, _ in RUFF_FORMS),
        *(("t.py", text) for text, line in TEST_FLAGS if line is not None),
        *((name, text) for name, text, _ in RETRY_FORMS),
        *((name, text) for name, text, line in RETRY_LINES if line is not None),
        *SWIFT_XCODE_FORMS,
        *EXTRA_FORMS,
    ]
    placed: list[str] = []
    for index, (name, text) in enumerate(cases):
        target = _unique_path(index, name)
        placed.append(target)
        (root / target).parent.mkdir(parents=True, exist_ok=True)
        (root / target).write_text(text)

    wanted = refused_findings(
        lambda: comments.validate_comments(root, "HEAD")
    ) | refused_findings(lambda: comments.validate_suppressions(root, "HEAD"))
    full = refused_findings(lambda: comments.validate_rules(root, "HEAD", True, True))
    reported_files = {place.rsplit(":", 1)[0] for place, _ in wanted}
    assert set(placed) <= reported_files
    assert wanted <= full


def test_full_check_matches_swift_and_push_range_assertion_loss(tmp_path: Path) -> None:
    """Full check matches changed-file net assertion loss for Swift tests and branch push ranges."""
    swift_root = tmp_path / "swift"
    init(swift_root)
    swift_test = swift_root / "ios/RunnerTests/RunnerTests.swift"
    swift_test.parent.mkdir(parents=True)
    swift_test.write_text(
        "import XCTest\nfinal class T: XCTestCase {\n"
        "  func testOpen() { XCTAssertEqual(1, 1) }\n}\n"
    )
    commit(swift_root, "baseline")
    swift_test.write_text(
        "import XCTest\nfinal class T: XCTestCase {\n  func testOpen() { _ = 1 }\n}\n"
    )
    swift_wanted = refused_findings(
        lambda: comments.validate_suppressions(swift_root, "HEAD")
    )
    swift_full = refused_findings(
        lambda: comments.validate_rules(swift_root, "HEAD", True, True)
    )
    assert ("loss", "tests lose 1 assertion lines net") in swift_wanted
    assert swift_wanted <= swift_full

    push_root = tmp_path / "push"
    init(push_root)
    (push_root / "tests").mkdir()
    kept = "def test_kept():\n    assert a() == 1\n    assert b() == 2\n"
    (push_root / "tests/test_a.py").write_text(kept)
    commit(push_root, "baseline")
    git(push_root, "branch", "-M", "main")
    git(push_root, "switch", "-qc", "feature")
    (push_root / "NOTES.md").write_text("notes\n")
    pushed = commit(push_root, "unrelated push")
    (push_root / "tests/test_a.py").write_text(
        kept.replace("    assert b() == 2\n", "")
    )
    commit(push_root, "drop an assertion")
    push_wanted = refused_findings(
        lambda: comments.validate_suppressions(push_root, pushed)
    )
    push_full = refused_findings(
        lambda: comments.validate_rules(push_root, pushed, True, True)
    )
    assert ("loss", "tests lose 1 assertion lines net") in push_wanted
    assert push_wanted <= push_full
