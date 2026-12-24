"""Writes what pytest collected and how each test ended, because its own reports leave out the tests that a setting removed."""

import json
import os
from pathlib import Path

SEEN = {"failed": [], "skipped": [], "passed": 0}
# Every test that pytest found. One leaves the list when its own code ran, or when it failed or was skipped.
FOUND = {}
FILES = set()


def pytest_configure(config):
    config.option.collectonly = False


def pytest_itemcollected(item):
    FOUND[item.nodeid] = place_of(item)
    FILES.add(str(item.path))


def place_of(item):
    return {"file": str(item.path), "line": (item.location[1] or 0) + 1, "said": item.name}


def left(place):
    said = f"{place['said']} does not run here. Run it, or move it to a file that is not named as a test"
    return {**place, "said": said}


def pytest_collectreport(report):
    if report.skipped:
        SEEN["skipped"].append(
            {"file": report.nodeid.split("::")[0], "line": None, "said": "the whole file"}
        )
    if report.failed:
        SEEN["failed"].append(
            {"file": report.nodeid.split("::")[0], "line": None, "said": last(report.longreprtext)}
        )


def pytest_runtest_logreport(report):
    if report.when == "call" or not report.passed:
        FOUND.pop(report.nodeid, None)
    place = {"file": report.location[0], "line": (report.location[1] or 0) + 1}
    if report.failed:
        name = report.location[2] if report.when == "call" else f"{report.location[2]} ({report.when})"
        SEEN["failed"].append({**place, "said": f"{name}: {cause(report)}"})
    elif report.skipped or hasattr(report, "wasxfail"):
        SEEN["skipped"].append({**place, "said": report.location[2]})
    elif not report.passed:
        SEEN["failed"].append({**place, "said": f"{report.location[2]} ended as {report.outcome}: {cause(report)}"})
    elif report.when == "call":
        SEEN["passed"] += 1


def cause(report):
    crash = getattr(report.longrepr, "reprcrash", None)
    return first(crash.message) if crash else last(report.longreprtext)


def first(text):
    return next((line.strip() for line in text.splitlines() if line.strip()), "")


def last(text):
    return first("\n".join(reversed(text.splitlines())))


def pytest_sessionfinish(session, exitstatus):
    told = {**SEEN, "files": sorted(FILES), "left_out": [left(place) for place in FOUND.values()]}
    path = Path(os.environ["HARD_ENG_PYTEST_REPORT"])
    path.write_text(json.dumps({**told, "exit": int(exitstatus)}), encoding="utf-8")
