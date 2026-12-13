"""Inputs that reviewers reported keep every expected Semgrep finding."""

import json
from pathlib import Path
from unittest.mock import patch

import pytest
from hot_paths import findings, require_parsed
from test_hot_paths import SCAN_JOBS, SOURCE, coordinates

REVIEWER_INPUTS = SOURCE / "tests/fixtures/reviewer-inputs"
REVIEWER_PARSE_GAPS = [
    ("f3_q4_py_generic.py", 52, "PartialParsing"),
    ("f3_q4fmt_py_generic.py", 70, "PartialParsing"),
    ("r22_opus_p21e_nested_iter.swift", 5, "PartialParsing"),
    ("r22_opus_p21e_nested_iter.swift", 14, "PartialParsing"),
    ("r22_twin_opus_p21e_nested_iter.swift", 5, "PartialParsing"),
    ("r22_twin_opus_p21e_nested_iter.swift", 14, "PartialParsing"),
    ("r23_opus_p22_py_py.py", 19, "PartialParsing"),
    ("r23_twin_opus_p22_py_py.py", 23, "PartialParsing"),
]


def reviewer_fixtures() -> list[Path]:
    return list(REVIEWER_INPUTS.glob("*.txt"))


@pytest.mark.scan
def test_exact_reported_inputs_keep_all_expected_findings(tmp_path: Path) -> None:
    expected = json.loads((REVIEWER_INPUTS / "expected.json").read_text())
    for fixture in reviewer_fixtures():
        (tmp_path / fixture.name.removesuffix(".txt")).write_bytes(fixture.read_bytes())
    with patch("hot_paths.require_parsed") as parsed:
        results = findings(tmp_path, [*SCAN_JOBS, "."], 900)
    parsed.assert_called_once()
    errors = parsed.call_args.args[0]
    require_parsed(errors, tmp_path)
    assert (
        sorted(
            (Path(span["file"]).name, span["start"]["line"], error["type"][0])
            for error in errors
            for span in error["spans"]
        )
        == REVIEWER_PARSE_GAPS
    )
    actual = coordinates(results)
    assert sorted(actual) == sorted(
        (name, rule, line)
        for name, rules in expected.items()
        for rule, lines in rules.items()
        for line in lines
    )


def test_the_reported_input_chunks_cover_every_input_and_every_expectation() -> None:
    files = reviewer_fixtures()
    names = {path.name.removesuffix(".txt") for path in files}
    assert files and len(names) == len(files)
    expected = json.loads((REVIEWER_INPUTS / "expected.json").read_text())
    assert set(expected) <= names
    assert {row[0] for row in REVIEWER_PARSE_GAPS} <= names
