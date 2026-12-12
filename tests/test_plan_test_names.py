"""#1020: a test name made from a template string matches a plan name when exactly one pattern fits."""

from pathlib import Path

import pytest
from plan_tests import missing_tests

LOOP = "for (const kind of ['a', 'b']) {\n  test(`saves ${kind}`, () => {});\n}\n"
TWO = LOOP + "it(`saves ${other} later`, () => {});\n"
RUNS = LOOP.replace("test(", "test.concurrent(")
FOCUS = LOOP.replace("test(", "test.only(")
LABEL = LOOP.replace("() => {}", "() => click(`Edit ${user}`)")
SUITE = (
    "describe(`checkout for ${role}`, () => {\n  test.step(`pay as ${role}`, s);\n});\n"
)


@pytest.mark.parametrize(
    ("source", "name", "found"),
    [
        (LOOP, "saves a", True),
        (LOOP, "loads a", False),
        (LOOP, "saves ", True),
        (TWO, "saves a later", False),
        (LABEL, "Edit Alice", False),
        (SUITE, "checkout for admin", False),
        (SUITE, "pay as admin", False),
        (RUNS, "saves a", True),
        (FOCUS, "saves a", False),
    ],
    ids=[
        "one-pattern",
        "no-pattern",
        "empty-part",
        "two-patterns",
        "not-a-title",
        "suite",
        "step",
        "concurrent",
        "focused",
    ],
)
def test_a_template_string_test_name_matches_when_one_pattern_fits(
    tmp_path: Path, source: str, name: str, found: bool
) -> None:
    (tmp_path / "web").mkdir()
    (tmp_path / "web/save.test.ts").write_text(source)
    missing = missing_tests(tmp_path, [("web/save.test.ts", name)])
    assert missing == ([] if found else [f"web/save.test.ts::{name}"])
