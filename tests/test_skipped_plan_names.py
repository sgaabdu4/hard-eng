"""A skipped test that a plan names fails the check under each name form that the proof accepts."""

import json
import xml.sax.saxutils as xml
from pathlib import Path

import change_size
import gate_config
import pytest
from conftest import commit, init, plan_document

UNPROVED = "- [x] Observe the configured command exit → N/A — fixture plan has no product test."
BUN = "test/tax.test.ts"
DART = "test/tax_test.dart"
SWIFT = "Tests/TaxTests/TaxTests.swift"
SOURCES = {
    BUN: "describe('g', () => { it.skip('tax', () => {}); });\n",
    DART: "void main() { group('g', () { test('tax', () {}, skip: true); }); }\n",
    SWIFT: "@Test func tax() {}\n",
}
LANGUAGES = {BUN: "javascript", DART: "dart", SWIFT: "swift"}


def junit(name: str, classname: str, file: str, skipped: bool) -> str:
    marker = "<skipped/>" if skipped else ""
    return (
        f"<testsuites><testsuite><testcase name={xml.quoteattr(name)} "
        f"classname={xml.quoteattr(classname)} file={xml.quoteattr(file)}>{marker}"
        "</testcase></testsuite></testsuites>"
    )


def dart(name: str, suite: str, skipped: bool) -> str:
    events = [
        {"type": "suite", "suite": {"id": 0, "path": suite}},
        {"type": "testStart", "test": {"id": 1, "suiteID": 0, "name": name}},
        {
            "type": "testDone",
            "testID": 1,
            "result": "success",
            "hidden": False,
            "skipped": skipped,
        },
        {"type": "done", "success": True},
    ]
    return "".join(f"{json.dumps(event)}\n" for event in events)


@pytest.mark.parametrize(
    ("test_path", "planned", "report", "fails"),
    [
        (BUN, "tax", junit("tax", "g", BUN, True), True),
        (BUN, "g tax", junit("tax", "g", BUN, True), True),
        (BUN, "g > tax", junit("tax", "g", BUN, True), True),
        (BUN, "g > tax", junit("tax", "g", BUN, False), False),
        (BUN, "h > tax", junit("tax", "g", BUN, True), False),
        (BUN, "g > tax rate", junit("tax", "g", BUN, True), False),
        (BUN, "g > tax", junit("tax", "g", "test/other.test.ts", True), False),
        (DART, "tax", dart("g tax", DART, True), True),
        (DART, "g tax", dart("g tax", DART, True), True),
        (DART, "tax", dart("g tax", DART, False), False),
        (DART, "tax", dart("h tax", DART, True), False),
        (DART, "tax", dart("g tax rate", DART, True), False),
        (DART, "tax", dart("g tax", "test/other_test.dart", True), False),
        (SWIFT, "tax", junit("tax()", "TaxTests", "", True), True),
        (SWIFT, "tax", junit("tax()", "TaxTests", "", False), False),
        (SWIFT, "tax", junit("taxRate()", "TaxTests", "", True), False),
    ],
)
def test_a_skipped_plan_test_fails_in_each_name_form(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    test_path: str,
    planned: str,
    report: str,
    fails: bool,
) -> None:
    root = tmp_path / "project"
    init(root)
    (root / "a.py").write_text("value = 0\n")
    commit(root, "base")
    (root / test_path).parent.mkdir(parents=True)
    (root / test_path).write_text(SOURCES[test_path])
    (root / "PLAN.md").write_text(
        plan_document().replace(UNPROVED, f"- [x] Skip → `{test_path}::{planned}`.")
    )
    (root / "report").write_text(report)
    check: gate_config.Gate = {
        "name": "tests",
        "role": "tests",
        "command": ["true"],
        "report": {
            "tests": "report",
            "type": "dart-tests" if test_path == DART else "lcov-tests",
        },
    }
    groups: list[gate_config.Group] = [
        {"path": ".", "language": LANGUAGES[test_path], "checks": [check]}
    ]
    assert change_size.plan_skips(root, None, groups, 0) == ([planned] if fails else [])
    printed = capsys.readouterr().out
    assert (f"FAIL plan acceptance tests were skipped: {planned}\n" == printed) is fails
