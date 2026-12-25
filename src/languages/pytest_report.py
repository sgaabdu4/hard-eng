"""Writes what pytest collected and how each test ended, because its own reports leave out the tests that a setting removed."""

import json
import os
import resource
import runpy
import signal
from pathlib import Path

import hard_eng_cover  # noqa: F401
import pytest

SEEN = {"failed": [], "skipped": [], "passed": 0}
# Every test that pytest found. One leaves the list when its own code ran, or when it failed or was skipped.
FOUND = {}
FILES = set()
# The file, the first line and the name of each test function that pytest found.
CASES = set()
# The classes and the name of each collected test, by its ID, and the ends of all cases of one test function.
NAMES = {}
ENDS = {}


# Classes that look like tests, by file and name.
CLASSES = {}
# Classes with a test that pytest found, and what they are made of.
USED = set()
# A project can switch these plug-ins off, and then nothing knows the option that this run gives.
OPTIONS = {"xdist": "--numprocesses", "pytest_cov": "--no-cov"}


# The tests that run, for a run of removed tests only. A removed test can fail to end, so each one has a limit.
ONLY = os.environ.get("HARD_ENG_PYTEST_ONLY")
# The place of each of them. A decorator can hide the line of a test, and a class can take a test from another one.
WANTED = {}
SECONDS = 60
MEMORY = 3 * 1024**3


def stop(*_):
    pytest.fail("does not end")


def limit_time():
    if ONLY:
        signal.signal(signal.SIGALRM, stop)
        signal.alarm(SECONDS)


def limit_memory():
    try:
        resource.setrlimit(resource.RLIMIT_AS, (MEMORY, resource.getrlimit(resource.RLIMIT_AS)[1]))
    except (OSError, ValueError):
        return


@pytest.hookimpl(tryfirst=True)
def pytest_collection_modifyitems(items):
    if ONLY:
        lines = json.loads(Path(ONLY).read_text(encoding="utf-8"))
        for item in items:
            place = place_of(item)
            line = lines.get(case_of(item), place["line"])
            if line in lines.values():
                WANTED[item.nodeid] = {"file": place["file"], "line": line}
        items[:] = [item for item in items if item.nodeid in WANTED]
    if DJANGO:
        make_databases(items)


def case_of(item):
    return f"{item.parent.nodeid}::{getattr(item, 'originalname', None) or item.name}"


@pytest.hookimpl(tryfirst=True)
def pytest_runtest_setup():
    limit_time()


def pytest_addoption(parser, pluginmanager):
    for plugin, option in OPTIONS.items():
        if pluginmanager.is_blocked(plugin):
            parser.addoption(option, nargs="?")


# The runner of Django with what its databases were called, for a project whose tests `manage.py` starts.
DJANGO = []


def start_django():
    manage = os.environ.get("HARD_ENG_DJANGO")
    if not manage:
        return
    # It can read a file with values that the settings need.
    runpy.run_path(manage, run_name="manage")
    import django
    from django.conf import settings
    from django.test.utils import get_runner

    django.setup()
    runner = get_runner(settings)(verbosity=0, interactive=False)
    runner.setup_test_environment()
    DJANGO.append([runner, None])


def make_databases(items):
    from django.db import connections
    from django.test import TestCase, TransactionTestCase

    def empties(item):
        kind = getattr(item, "cls", None) or object
        return issubclass(kind, TransactionTestCase) and not issubclass(kind, TestCase)

    # A test that empties the tables goes last, as Django does it.
    items.sort(key=empties)
    wanted = set()
    for item in items:
        used = getattr(getattr(item, "cls", None), "databases", ())
        wanted.update(connections if used == "__all__" else used)
    for name in wanted:
        one = connections[name]
        named = one.settings_dict["TEST"].get("NAME")
        if one.vendor == "sqlite" and named:
            one.settings_dict["TEST"]["NAME"] = f"{named}.{os.getpid()}"
        elif one.vendor != "sqlite":
            one.settings_dict["TEST"]["NAME"] = f"{one.creation._get_test_db_name()}_{os.getpid()}"
    if wanted:
        DJANGO[0][1] = DJANGO[0][0].setup_databases(aliases=wanted)


def end_django():
    for runner, databases in DJANGO:
        if databases:
            runner.teardown_databases(databases)
        runner.teardown_test_environment()


def pytest_configure(config):
    limit_time()
    if ONLY:
        limit_memory()
    config.option.collectonly = False
    # The tests run in the order of the file, each time the same.
    for name in ("randomly_reorganize", "randomly_reset_seed"):
        if hasattr(config.option, name):
            setattr(config.option, name, False)
    start_django()


@pytest.hookimpl(tryfirst=True)
def pytest_pycollect_makeitem(collector, name, obj):
    if name == "load_tests" and os.environ.get("HARD_ENG_PYTEST_PINNED") and hasattr(obj, "__code__"):
        said = "only unittest starts load_tests. Write its cases as tests with subTest"
        CLASSES[obj] = {"file": str(collector.path), "line": obj.__code__.co_firstlineno, "said": said}
    module = getattr(collector.getparent(pytest.Module), "obj", None)
    if isinstance(obj, type) and obj.__module__ == getattr(module, "__name__", None) and is_named(name):
        tests = [getattr(getattr(obj, test, None), "__code__", None) for test in dir(obj) if test.startswith("test")]
        tests = [code for code in tests if code and asserts(code)]
        if tests:
            own = [code.co_firstlineno for code in tests if code.co_filename == str(collector.path)]
            said = f"{name} is no test class for pytest. Start its name with Test"
            line = min(own) if own else None
            CLASSES[obj] = {"file": str(collector.path), "line": line, "said": said, "class": name_of(obj)}


def asserts(code):
    """A helper such as `test_connection` checks nothing by itself. pytest writes each `assert` with names of its own."""
    return any("assert" in name.lower() or name in ("@pytest_ar", "raises", "fail") for name in code.co_names)


def name_of(kind):
    return f"{kind.__module__}:{kind.__qualname__}"


def is_named(name):
    is_shared = any(word in name for word in ("Abstract", "Base", "Common", "Mixin", "Shared"))
    return not is_shared and (name.startswith("Test") or name.endswith(("Test", "Tests", "TestCase")))


def pytest_itemcollected(item):
    kinds = getattr(item, "cls", None)
    groups = tuple(kinds.__qualname__.split(".")) if kinds else ()
    NAMES[item.nodeid] = (str(item.path), groups, getattr(item, "originalname", None) or item.name)
    place = FOUND[item.nodeid] = place_of(item)
    CASES.add((place["file"], place["line"], case_of(item).partition("::")[2]))
    FILES.add(str(item.path))
    USED.update(getattr(getattr(item, "cls", None), "__mro__", ()))


def place_of(item):
    return {"file": str(item.path), "line": (item.location[1] or 0) + 1, "said": item.name}


def unused():
    return [place for one, place in CLASSES.items() if one not in USED]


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


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_makereport(call):
    outcome = yield
    outcome.get_result().hard_eng_end = kind_of(call)


def kind_of(call):
    """How a failed phase ended: by a check of the test, by a time limit or by another error."""
    error = getattr(call.excinfo, "value", None)
    if call.when != "call":
        return "error"
    if isinstance(error, pytest.fail.Exception):
        said = str(error)
        return "time" if said.startswith("Timeout") or said == "does not end" else "check"
    return "check" if isinstance(error, AssertionError) else "error"


def end_of(report):
    if report.failed:
        return getattr(report, "hard_eng_end", "error")
    if report.skipped or hasattr(report, "wasxfail"):
        return "skipped"
    if not report.passed:
        return "error"
    return "passed" if report.when == "call" else None


def pytest_runtest_logreport(report):
    end = end_of(report)
    if end and report.nodeid in NAMES:
        ENDS.setdefault(NAMES[report.nodeid], set()).add(end)
    if report.when == "call" or not report.passed:
        FOUND.pop(report.nodeid, None)
    place = WANTED.get(report.nodeid) or {"file": report.location[0], "line": (report.location[1] or 0) + 1}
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
    end_django()
    told = {**SEEN, "files": sorted(FILES), "left_out": [left(place) for place in FOUND.values()] + unused()}
    # A class of another run can be made of one that this run leaves out.
    told["cases"] = sorted(CASES)
    told["ends"] = [
        {"file": file, "groups": groups, "name": name, "ends": sorted(ends)}
        for (file, groups, name), ends in ENDS.items()
    ]
    told["used"] = sorted({name_of(one) for one in USED if is_named(one.__name__)})
    path = Path(os.environ["HARD_ENG_PYTEST_REPORT"])
    path.write_text(json.dumps({**told, "exit": int(exitstatus)}), encoding="utf-8")
