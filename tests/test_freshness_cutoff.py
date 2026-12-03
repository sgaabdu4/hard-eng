"""One commit gets one freshness answer for each UTC day."""

from freshness import stale_dependencies
from test_freshness import PYPI, Registry, fixture, moment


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
