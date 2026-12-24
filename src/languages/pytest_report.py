"""Writes what pytest collected and how each test ended, because its own reports leave out the tests that a setting removed."""

import json
import os
from pathlib import Path

import pytest

SEEN = {"files": [], "failed": [], "left_out": [], "skipped": [], "passed": 0}
# The tests that pytest left out, and those that it found and did not start yet.
TOLD = set()
WAITING = {}


def pytest_configure(config):
    config.option.collectonly = False


@pytest.hookimpl(wrapper=True, tryfirst=True)
def pytest_collection_modifyitems(items):
    """A hook of the project can take a test off the list and tell nobody."""
    found = list(items)
    result = yield
    kept = {item.nodeid for item in items} | TOLD
    pytest_deselected([item for item in found if item.nodeid not in kept])
    return result


def pytest_collection_finish(session):
    WAITING.update({item.nodeid: place_of(item) for item in session.items})
    SEEN["files"] = sorted({str(item.path) for item in session.items})


def place_of(item):
    return {"file": str(item.path), "line": (item.location[1] or 0) + 1, "said": item.name}


def left(place):
    said = f"{place['said']} does not run here. Run it, or move it to a file that is not named as a test"
    return {**place, "said": said}


def pytest_deselected(items):
    TOLD.update(item.nodeid for item in items)
    SEEN["left_out"].extend(left(place_of(item)) for item in items)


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
    WAITING.pop(report.nodeid, None)
    place = {"file": report.location[0], "line": (report.location[1] or 0) + 1}
    if report.failed:
        name = report.location[2] if report.when == "call" else f"{report.location[2]} ({report.when})"
        SEEN["failed"].append({**place, "said": f"{name}: {cause(report)}"})
    elif report.skipped or hasattr(report, "wasxfail"):
        SEEN["skipped"].append({**place, "said": report.location[2]})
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
    SEEN["left_out"].extend(left(place) for place in WAITING.values())
    path = Path(os.environ["HARD_ENG_PYTEST_REPORT"])
    path.write_text(json.dumps({**SEEN, "exit": int(exitstatus)}), encoding="utf-8")
