"""The full check skips the changed-file comment check and the added-line switch-off scan, so its whole-project pass must refuse every case they refuse."""

import re
from collections.abc import Callable
from pathlib import Path

import comments
import pytest
from conftest import commit, git, init
from switch_off_forms import (
    ASSERTS,
    COMMENT_BLOCKS,
    DART_SKIP_ARG_REFUSAL,
    JS_CHAINED_FORMS,
    JS_CONDITIONAL_CALLERS,
    JS_CONDITIONAL_FORMS,
    PYRE_FORMS,
    RETRY_FORMS,
    RETRY_LINES,
    RETRY_TABLES,
    RUFF_FORMS,
    SWIFT_DISABLED_CASES,
    SWIFT_SWITCH_OFFS,
    SWITCHES,
    TEST_FLAGS,
    TS_SKIP_REFUSALS,
)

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

EXTRA_FORMS = [
    ("pyproject.toml", "[tool.pytest.ini_options]\nre" + "runs = 2\n"),
    *TS_SKIP_REFUSALS,
    DART_SKIP_ARG_REFUSAL,
    ("ios/Runner/Comments.swift", "// first\n// second\nlet a = 1\n"),
    ("ios/Runner/Docs.swift", "/// Opens.\n/// Twice.\nlet a = 1\n"),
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


def _all_refusal_cases() -> list[tuple[str, str]]:
    return [
        *((name, text) for name, text, _ in SWITCHES),
        *(("app.py", f"x = 1  {form}\n") for form, _ in RUFF_FORMS),
        *(("t.py", text) for text, line in TEST_FLAGS if line is not None),
        *((name, text) for name, text, _ in RETRY_FORMS),
        *((name, text) for name, text, line in RETRY_LINES if line is not None),
        *(
            (name, f"{table}\nminversion = '8'\nre" + f"tries{sign}2\n")
            for name, table, sign in RETRY_TABLES
        ),
        *(("app.py", f"ok = 1\n{text}\n") for text, _ in PYRE_FORMS),
        *(
            ("a.test.ts", f"{caller}.{form}(cond)('s', () => {{}});\n")
            for caller in JS_CONDITIONAL_CALLERS
            for form in JS_CONDITIONAL_FORMS
        ),
        *(("a.test.ts", f"{form}'s', () => {{}});\n") for form in JS_CHAINED_FORMS),
        *((name, f"let a = 1\n{line}\n") for name, line in SWIFT_SWITCH_OFFS),
        *(
            ("ios/Runner/Box.swift", text)
            for text, flagged in SWIFT_DISABLED_CASES
            if flagged
        ),
        *((name, text) for name, text, line in COMMENT_BLOCKS if line is not None),
        *EXTRA_FORMS,
    ]


def test_full_check_matches_location_and_pattern_of_switch_offs_retries_and_xcode_cases(
    tmp_path: Path,
) -> None:
    """Every shared switch-off, retry, comment-block (including older blocks in touched files), and Xcode/Swift form gets the same location and pattern from the full check."""
    root = tmp_path / "repo"
    init(root)
    old_block = "# written long ago\n# across two lines\nx = 1\n"
    (root / "README.md").write_text("fixture\n")
    (root / "touched.py").write_text(old_block)
    commit(root, "baseline")
    (root / ".hooks").mkdir()
    (root / ".hooks/hard-eng.py").write_text("")
    (root / "touched.py").write_text(old_block + "y = 2\n# new a\n# new b\nz = 3\n")

    placed = ["touched.py"]
    for index, (name, text) in enumerate(_all_refusal_cases()):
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
    assert {"touched.py:1", "touched.py:5"} <= {place for place, _ in wanted}
    assert wanted <= full


def test_full_check_matches_swift_and_push_range_assertion_loss(tmp_path: Path) -> None:
    """Full check matches changed-file net assertion loss across Python, JS, Dart, Swift, deleted test files, and branch push ranges."""
    loss_cases = [
        *ASSERTS,
        (
            "ios/RunnerTests/RunnerTests.swift",
            (
                "import XCTest\nfinal class T: XCTestCase {\n"
                "  func testOpen() { XCTAssertEqual(1, 1) }\n}\n"
            ),
        ),
    ]
    for index, (name, text) in enumerate(loss_cases):
        root = tmp_path / f"loss_{index}"
        init(root)
        (root / name).parent.mkdir(parents=True)
        (root / name).write_text(text)
        commit(root, "baseline")
        (root / name).write_text(
            text.replace("assert g()\n", "")
            .replace("expect(f()).toBe(1);", "f();")
            .replace("expect(f(), 1);", "f();")
            .replace("XCTAssertEqual(1, 1)", "_ = 1")
        )
        wanted = refused_findings(
            lambda r=root: comments.validate_suppressions(r, "HEAD")
        )
        full = refused_findings(
            lambda r=root: comments.validate_rules(r, "HEAD", True, True)
        )
        assert ("loss", "tests lose 1 assertion lines net") in wanted
        assert wanted <= full

    del_root = tmp_path / "deleted"
    init(del_root)
    (del_root / "tests").mkdir()
    (del_root / "tests/test_a.py").write_text("def t():\n    assert f()\n")
    commit(del_root, "baseline")
    (del_root / "tests/test_a.py").unlink()
    del_wanted = refused_findings(
        lambda: comments.validate_suppressions(del_root, "HEAD")
    )
    del_full = refused_findings(
        lambda: comments.validate_rules(del_root, "HEAD", True, True)
    )
    assert ("loss", "tests lose 1 assertion lines net") in del_wanted
    assert del_wanted <= del_full

    push_root = tmp_path / "push"
    init(push_root)
    (push_root / "tests").mkdir()
    kept = "def test_kept():\n    assert a() == 1\n    assert b() == 2\n"
    added = "def test_added():\n    assert c() == 3\n    assert d() == 4\n"
    (push_root / "tests/test_a.py").write_text(kept)
    commit(push_root, "baseline")
    git(push_root, "branch", "-M", "main")
    git(push_root, "switch", "-qc", "feature")
    (push_root / "tests/test_new.py").write_text(added)
    pushed = commit(push_root, "add branch test")
    (push_root / "tests/test_new.py").unlink()
    commit(push_root, "drop branch test")
    assert (
        refused_findings(lambda: comments.validate_suppressions(push_root, pushed))
        == set()
    )
    assert (
        refused_findings(lambda: comments.validate_rules(push_root, pushed, True, True))
        == set()
    )
    (push_root / "tests/test_a.py").write_text(
        kept.replace("    assert b() == 2\n", "")
    )
    commit(push_root, "drop baseline assertion")
    push_wanted = refused_findings(
        lambda: comments.validate_suppressions(push_root, pushed)
    )
    push_full = refused_findings(
        lambda: comments.validate_rules(push_root, pushed, True, True)
    )
    assert ("loss", "tests lose 1 assertion lines net") in push_wanted
    assert push_wanted <= push_full


def test_full_check_matches_combined_suppression_loss_and_moved_package_delete(
    tmp_path: Path,
) -> None:
    """Full check matches changed-file checks when one edit adds a suppression while dropping an assertion, and when moved package code is deleted in a later push."""
    from test_removed_tests import KEEP_CODE, PACKAGES

    combo = tmp_path / "combo"
    init(combo)
    (combo / "tests").mkdir()
    text = "def test_a():\n    assert f()\n    assert g()\n"
    (combo / "tests/test_a.py").write_text(text)
    commit(combo, "baseline")
    (combo / "tests/test_a.py").write_text(
        text.replace("assert g()", "g()  # no" + "qa")
    )
    combo_wanted = refused_findings(
        lambda: comments.validate_suppressions(combo, "HEAD")
    )
    combo_full = refused_findings(
        lambda: comments.validate_rules(combo, "HEAD", True, True)
    )
    assert ("loss", "tests lose 1 assertion lines net") in combo_wanted
    assert ("tests/test_a.py:3", "'# no" + "qa'") in combo_wanted
    assert combo_wanted <= combo_full

    moved = tmp_path / "moved"
    init(moved)
    (moved / "README.md").write_text("fixture\n")
    for rel, body in {**KEEP_CODE, **PACKAGES["pubspec.yaml"]}.items():
        (moved / rel).parent.mkdir(parents=True, exist_ok=True)
        (moved / rel).write_text(body)
    commit(moved, "baseline")
    git(moved, "branch", "-M", "main")
    git(moved, "switch", "-qc", "feature")
    (moved / "app/lib").mkdir(parents=True)
    git(moved, "mv", "pkg/lib/value.dart", "app/lib/value.dart")
    pushed = commit(moved, "move code")
    git(moved, "rm", "-rq", "pkg")
    commit(moved, "delete moved package")
    moved_wanted = refused_findings(
        lambda: comments.validate_suppressions(moved, pushed)
    )
    moved_full = refused_findings(
        lambda: comments.validate_rules(moved, pushed, True, True)
    )
    assert ("loss", "tests lose 2 assertion lines net") in moved_wanted
    assert moved_wanted <= moved_full
