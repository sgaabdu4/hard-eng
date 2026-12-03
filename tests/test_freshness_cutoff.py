"""One commit gets one freshness answer for each UTC day."""

import json
from pathlib import Path

import pytest
from freshness import stale_dependencies, validate_freshness
from test_freshness import PYPI, Registry, fixture, freshness_gate, moment


def test_a_release_that_turns_two_days_old_mid_day_keeps_its_verdict_until_utc_midnight() -> (
    None
):
    report = fixture("uv-tree.txt")
    records = {
        PYPI + "httpx/json": fixture("pypi-httpx.json"),
        PYPI + "pytest/json": fixture("pypi-pytest.json"),
    }
    verdicts = [
        stale_dependencies("uv", report, Registry(records), moment(stamp))
        for stamp in (
            "2024-12-08T00:00:00+00:00",
            "2024-12-08T15:37:22+00:00",
            "2024-12-08T23:59:59+00:00",
            "2024-12-09T00:00:00+00:00",
        )
    ]
    assert verdicts[0] == verdicts[1] == verdicts[2]
    assert ("httpx", "0.27.0", "0.28.0") in verdicts[1]
    assert ("httpx", "0.27.0", "0.28.1") in verdicts[3]


def test_the_passing_summary_names_the_cutoff_that_the_verdict_used(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    path = tmp_path / "freshness.report"
    path.write_text(json.dumps({"packages": []}))
    validate_freshness(
        path,
        freshness_gate("flutter"),
        Registry({}),
        moment("2026-11-07T21:00:00+00:00"),
    )
    assert capsys.readouterr().out == (
        "Every direct dependency is on its newest release dated at or before "
        "2026-11-05 00:00 UTC (the two-day cutoff counted from the start of the UTC day)\n"
    )
