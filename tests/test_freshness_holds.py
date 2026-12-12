"""A freshness hold names one release or a release series."""

from datetime import date
from pathlib import Path

import pytest
from freshness import validate_holds
from test_freshness import check, fixture, hold

BOTH_STALE = "2026-10-28T00:00:00+00:00"


@pytest.mark.parametrize(
    ("version", "held"),
    [("3.*", True), ("3.0.*", True), ("3.0.1", True), ("2.*", False), ("3.1.*", False)],
)
def test_a_hold_on_a_series_holds_each_release_in_it(
    tmp_path: Path, version: str, held: bool
) -> None:
    holds = [hold(version=version), hold(package="left-pad", version="1.3.0")]
    report = fixture("bun-outdated.txt")
    if held:
        check(tmp_path, "bun", report, now=BOTH_STALE, holds=holds)
        return
    with pytest.raises(ValueError, match=r"is-odd 2\.0\.0 → 3\.0\.1"):
        check(tmp_path, "bun", report, now=BOTH_STALE, holds=holds)


@pytest.mark.parametrize("version", ["*", ".*", " .*", "3*", "3.*.1", "3.**"])
def test_a_series_hold_names_a_dotted_prefix(version: str) -> None:
    with pytest.raises(ValueError, match="hold"):
        validate_holds([hold(version=version, until="2026-10-30")], date(2026, 10, 26))
