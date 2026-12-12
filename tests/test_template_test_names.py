"""A plan names a test that a template string names, when exactly one pattern fits."""

import sys
from pathlib import Path

import pytest
from plan_tests import missing_tests

LOOP = "for (const kind of ['a', 'b']) {{\n  test({name}, () => {{}});\n}}\n"
SAVES = LOOP.format(name="`saves ${kind}`")


@pytest.mark.parametrize(
    ("path", "source", "name", "found"),
    [
        ("web/calls.test.ts", SAVES, "saves a", True),
        ("web/calls.test.ts", SAVES, "saves b", True),
        ("web/calls.test.ts", SAVES, "loads a", False),
        ("web/calls.test.ts", LOOP.format(name="`${kind}`"), "saves a", False),
        ("web/calls.test.ts", LOOP.format(name="`${kind} ${verb}`"), "saves a", False),
        (
            "web/calls.test.ts",
            SAVES + "test(`${verb} a`, () => {});\n",
            "saves a",
            False,
        ),
        ("web/calls.test.ts", SAVES + SAVES, "saves a", True),
        ("web/calls.test.ts", SAVES.replace("`", "'"), "saves a", True),
        ("test/saves_test.dart", "test('saves ${kind}', () {});\n", "saves a", True),
        ("web/calls.test.ts", SAVES.replace("test(", "it.only("), "saves a", False),
        (
            "web/calls.test.ts",
            SAVES.replace("test(", "test.concurrent("),
            "saves a",
            True,
        ),
        ("web/calls.test.ts", SAVES, "saves ", True),
        (
            "web/calls.test.ts",
            "describe(`checkout for ${role}`, s);\n",
            "checkout for x",
            False,
        ),
        ("web/calls.test.ts", "test.step(`pay as ${role}`, s);\n", "pay as x", False),
        (
            "web/calls.test.ts",
            "test('edits', () => click(`Edit ${user}`));\n",
            "Edit x",
            False,
        ),
        (
            "web/calls.test.ts",
            "expect(page).toHaveText(`saves ${kind}`);\n",
            "saves a",
            False,
        ),
        (
            "web/calls.test.ts",
            "expect(title.test(`saves ${kind}`)).toBe(true);\n",
            "saves a",
            False,
        ),
        (
            "src/test/kotlin/SaveTest.kt",
            'test("saves ${kind}") {}\n',
            "saves a",
            False,
        ),
    ],
    ids=[
        "first",
        "second",
        "other-text",
        "no-fixed-text",
        "only-blank-text",
        "two-patterns",
        "same-pattern-twice",
        "single-quotes",
        "dart",
        "focused-call",
        "concurrent-call",
        "empty-part",
        "suite",
        "step",
        "label-in-body",
        "assertion-text",
        "regexp-test",
        "kotlin",
    ],
)
def test_a_template_string_test_name_matches_a_plan_name_only_when_one_pattern_fits(
    tmp_path: Path, path: str, source: str, name: str, found: bool
) -> None:
    (tmp_path / path).parent.mkdir(parents=True)
    (tmp_path / path).write_text(source)
    assert_found(tmp_path, path, name, found)


def assert_found(root: Path, path: str, name: str, found: bool) -> None:
    missing = missing_tests(root, [(path, name)])
    assert missing == ([] if found else [f"{path}::{name}"])


GROUPED = 'describe("calls", () => {\n  ' + SAVES + "});\n"


TEMPLATE_GROUP = GROUPED.replace('"calls"', "`calls ${kind}`")


@pytest.mark.parametrize(
    ("source", "name", "found"),
    [
        (GROUPED, "calls > saves a", True),
        (GROUPED, "visits > saves a", False),
        (GROUPED, "calls > loads a", False),
        (GROUPED, "saves a > calls", False),
        (TEMPLATE_GROUP, "calls desktop > saves a", False),
    ],
    ids=["leaf", "other-group", "other-leaf", "wrong-order", "template-group"],
)
def test_a_group_path_reads_a_template_string_test_name(
    tmp_path: Path, source: str, name: str, found: bool
) -> None:
    (tmp_path / "web").mkdir()
    (tmp_path / "web/calls.test.ts").write_text(source)
    assert_found(tmp_path, "web/calls.test.ts", name, found)


def test_a_missing_name_in_a_file_with_no_template_hole_loads_no_matcher(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delitem(sys.modules, "template_names", raising=False)
    (tmp_path / "web").mkdir()
    (tmp_path / "web/calls.test.ts").write_text("test('saves a', () => {});\n")
    assert_found(tmp_path, "web/calls.test.ts", "loads a", False)
    assert "template_names" not in sys.modules
