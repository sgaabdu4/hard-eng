"""The one owner of the result of a named test maps each report of each runner to one of five results (#1634)."""

import json
import subprocess
from pathlib import Path
from typing import cast
from unittest.mock import Mock

import pytest
import regression_reports
from gate_config import Gate, Group
from regression_reports import (
    Ended,
    UnnamedTest,
    ended_run,
    judge_named,
    named_result,
)

import proof_owner

PATHS = {
    "python": "tests/test_tax.py",
    "javascript": "tests/tax.test.ts",
    "dart": "test/tax_test.dart",
    "swift": "Tests/Tax.swift",
}
COLLECT = (
    '<testcase classname="" name="tests.test_tax">'
    '<error message="collection failure"/></testcase>'
)
NO_XML = "# Unhandled error between tests\n\n 0 pass\n 1 fail\n 1 error\n"
MARKS = [
    ("python", "", "passed"),
    ("python", "<failure/>", "failed"),
    ("python", '<error message="failed on setup with x"/>', "error"),
    ("python", '<error message="failed on teardown with x"/>', "error"),
    ("python", '<skipped type="pytest.skip"/>', "skipped"),
    ("python", '<skipped type="pytest.xfail"/>', "skipped"),
    ("javascript", "", "passed"),
    ("javascript", "<failure/>", "failed"),
    ("javascript", "<skipped/>", "skipped"),
    ("javascript", '<skipped message="TODO"/>', "skipped"),
    ("swift", "", "passed"),
    ("swift", "<failure/>", "failed"),
]
OTHER = [
    ("python", COLLECT, "", "error"),
    ("python", '<testcase name="other"><error/></testcase>', "", "error"),
    ("python", '<testcase name="other"/>', "", "not run"),
    ("python", "", "", "not run"),
    ("python", None, NO_XML, "not run"),
    ("javascript", None, NO_XML, "error"),
    ("javascript", None, "1 error", "not run"),
    ("javascript", '<testcase name="(unnamed)"><failure/></testcase>', "", "error"),
    ("javascript", '<testcase name="tax two"><failure/></testcase>', "", "error"),
    ("javascript", '<testcase name="tax two"><skipped/></testcase>', "", "not run"),
    ("swift", None, "error: cannot find net in scope", "not run"),
]


def _result(
    root: Path,
    lang: str,
    cases: str | None,
    out: str,
    tool: str,
    code: int | None = None,
) -> Ended:
    """The result by the report alone, or by the report and the exit code of its run."""
    report = root / "report.xml"
    if cases is not None:
        report.write_text(f"<testsuites><testsuite>{cases}</testsuite></testsuites>")
    gate = cast(Gate, {"name": "tests", "role": "tests", "command": [tool]})
    group = cast(Group, {"path": ".", "language": lang, "checks": [gate]})
    selected = (root, group, gate, "tax")
    if code is None:
        return named_result(selected, report, PATHS[lang], root, out)
    ran = subprocess.CompletedProcess([tool], code, out)
    start = Mock(return_value=ran)
    return ended_run(selected, report, PATHS[lang], root, start, quick=True)[0]


Want = tuple[str, str | None, bool, tuple[str, str] | None]


def _want(
    state: str,
    node: str | None = None,
    *,
    expected: bool = False,
    clash: tuple[str, str] | None = None,
) -> Want:
    return state, node, expected, clash


def _same(ended: Ended, want: Want) -> None:
    assert ended[:3] == want[:3]
    assert ended[3:] == (want[3],) if want[3] else not any(ended[3:])


FAIL = "<failure/>"
XFAIL = '<skipped type="pytest.xfail"/>'
AFTER_ALL = '<testcase name="(unnamed)" classname=""><failure type="Error"/></testcase>'
LOST = '<testcase name="other"><failure/></testcase>'
FINE = '<testcase name="other"/>'
JUNIT = {
    "E1": ("python", "", "", 0, _want("passed", "tax")),
    "E1, Bun": ("javascript", "", "", 0, _want("passed", "tax")),
    "E2": (
        "python",
        "",
        "",
        1,
        _want("error", "tax", clash=("passed", "ended with exit code 1")),
    ),
    "E2, Bun afterAll": (
        "javascript",
        "",
        AFTER_ALL,
        1,
        _want("error", "tax", clash=("passed", "ended with exit code 1")),
    ),
    "E2, SwiftPM": (
        "swift",
        "",
        "",
        1,
        _want("error", "tax", clash=("passed", "ended with exit code 1")),
    ),
    "E3": ("python", FAIL, "", 1, _want("failed", "tax")),
    "E3, Bun": ("javascript", FAIL, AFTER_ALL, 2, _want("failed", "tax")),
    "E4": (
        "python",
        FAIL,
        "",
        0,
        _want("error", "tax", clash=("failed", "ended with exit code 0")),
    ),
    "E4, code 2": (
        "python",
        FAIL,
        "",
        2,
        _want("error", "tax", clash=("failed", "ended with exit code 2")),
    ),
    "E4, Bun": (
        "javascript",
        FAIL,
        "",
        0,
        _want("error", "tax", clash=("failed", "ended with exit code 0")),
    ),
    "E5": ("python", "<error/>", "", 1, _want("error", "tax")),
    "E5, code 0": ("python", "<error/>", "", 0, _want("error", "tax")),
    "E6": ("python", "<skipped/>", "", 0, _want("skipped", "tax")),
    "E6, code 1": ("javascript", "<skipped/>", LOST, 1, _want("skipped", "tax")),
    "E7": ("python", XFAIL, "", 0, _want("skipped", "tax", expected=True)),
    "E7, code 1": ("python", XFAIL, "", 1, _want("skipped", "tax", expected=True)),
    "E8": ("python", None, LOST, 1, _want("error")),
    "E8, code 0": ("javascript", None, AFTER_ALL, 0, _want("error")),
    "E9": ("python", None, FINE, 0, _want("not run")),
    "E9, code 1": ("javascript", None, FINE, 1, _want("not run")),
}


@pytest.mark.parametrize("row", JUNIT)
def test_the_file_of_a_runner_and_its_exit_code_agree_or_prove_nothing(
    tmp_path: Path, row: str
) -> None:
    lang, mark, more, code, ended = JUNIT[row]
    owner = "tests.test_tax" if lang == "python" else ""
    own = f'<testcase classname="{owner}" name="tax">{mark}</testcase>'
    cases = more if mark is None else own + more
    _same(_result(tmp_path, lang, cases, "", "pytest", code), ended)


DART: dict[str, tuple[list[tuple[str, str]], int, Want]] = {
    "E1": ([("tax", "success")], 0, _want("passed", "tax")),
    "E2, a group tearDownAll": (
        [("tax", "success"), ("g (tearDownAll)", "error")],
        1,
        _want("error", clash=("passed", "failed (exit code 1)")),
    ),
    "E2, the last event says failed": (
        [("tax", "success"), ("g (tearDownAll)", "error")],
        0,
        _want("error", clash=("passed", "failed (exit code 0)")),
    ),
    "E2, the exit code": (
        [("tax", "success")],
        1,
        _want("error", "tax", clash=("passed", "ended with exit code 1")),
    ),
    "E3": ([("tax", "failure")], 1, _want("failed", "tax")),
    "E3, beside a passed test": (
        [("tax", "error"), ("tax two", "success")],
        1,
        _want("failed", "tax"),
    ),
    "E3, code 0": ([("tax", "failure")], 0, _want("failed", "tax")),
    "E5": ([("loading test/tax_test.dart", "error")], 1, _want("error")),
    "E6": ([("tax", "skipped")], 0, _want("skipped")),
    "E8, a group setUpAll": ([("h (setUpAll)", "error")], 1, _want("error")),
    "E8, another test": ([("tax two", "failure")], 1, _want("error")),
    "E9": ([("tax two", "success")], 0, _want("not run")),
    "E9, code 79": ([], 79, _want("not run")),
}


@pytest.mark.parametrize("row", DART)
def test_the_events_of_dart_and_their_exit_code_agree_or_prove_nothing(
    tmp_path: Path, row: str
) -> None:
    tests, code, ended = DART[row]
    events: list[dict[str, object]] = [
        {"type": "suite", "suite": {"id": 0, "path": PATHS["dart"]}}
    ]
    for at, (name, result) in enumerate(tests, 1):
        skipped = result == "skipped"
        result = "success" if skipped else result
        test = {"id": at, "name": name, "suiteID": 0}
        done = {"testID": at, "result": result, "skipped": skipped, "hidden": False}
        events += [{"type": "testStart", "test": test}, {"type": "testDone", **done}]
    won = all(result in {"success", "skipped"} for _, result in tests)
    events.append({"type": "done", "success": won})
    out = "\n".join(map(json.dumps, events))
    _same(_result(tmp_path, "dart", None, out, "dart", code), ended)


@pytest.mark.parametrize(("lang", "mark", "state"), MARKS)
def test_a_case_of_the_test_gives_its_result(
    tmp_path: Path, lang: str, mark: str, state: str
) -> None:
    owner = "tests.test_tax" if lang == "python" else ""
    case = f'<testcase classname="{owner}" name="tax">{mark}</testcase>'
    ended = _result(tmp_path, lang, case, "", "pytest")
    assert (ended.state, ended.node is not None) == (state, True)


@pytest.mark.parametrize(
    ("lang", "mark", "expected"),
    [
        ("python", '<skipped type="pytest.xfail" message="[NOTRUN] "/>', True),
        ("python", '<skipped type="pytest.xfail" message=""/>', True),
        ("python", '<skipped type="pytest.skip" message="pytest.xfail"/>', False),
        ("python", '<failure message="[XPASS(strict)] "/>', False),
        ("python", "", False),
        ("javascript", '<skipped message="TODO"/>', False),
    ],
)
def test_only_the_type_of_a_skip_makes_it_an_expected_failure(
    tmp_path: Path, lang: str, mark: str, expected: bool
) -> None:
    owner = "tests.test_tax" if lang == "python" else ""
    case = f'<testcase classname="{owner}" name="tax">{mark}</testcase>'
    assert _result(tmp_path, lang, case, "", "pytest").expected is expected


@pytest.mark.parametrize(("lang", "cases", "out", "state"), OTHER)
def test_a_report_with_no_case_of_the_test_is_an_error_or_not_run(
    tmp_path: Path, lang: str, cases: str | None, out: str, state: str
) -> None:
    assert _result(tmp_path, lang, cases, out, "pytest") == Ended(state)


@pytest.mark.parametrize(
    ("name", "result", "skipped", "done", "state"),
    [
        ("tax", "success", False, True, "passed"),
        ("tax", "failure", False, True, "failed"),
        ("tax", "error", False, True, "failed"),
        ("tax", "success", True, True, "skipped"),
        ("tax", "success", False, False, "not run"),
        ("loading test/tax_test.dart", "error", False, True, "error"),
        ("(setUpAll)", "error", False, True, "error"),
        ("group (setUpAll)", "error", False, True, "error"),
        ("tax two", "failure", False, True, "error"),
        ("tax two", "success", False, True, "not run"),
    ],
)
def test_the_events_of_dart_give_the_result(
    tmp_path: Path, name: str, result: str, skipped: bool, done: bool, state: str
) -> None:
    ended = {"testID": 3, "result": result, "skipped": skipped, "hidden": False}
    events: list[dict[str, object]] = [
        {"type": "suite", "suite": {"id": 0, "path": PATHS["dart"]}},
        {"type": "testStart", "test": {"id": 3, "name": name, "suiteID": 0}},
        {"type": "testDone", **ended},
        {"type": "done", "success": result == "success"},
    ]
    out = "\n".join(map(json.dumps, events if done else events[:-1]))
    assert _result(tmp_path, "dart", None, out, "dart").state == state


@pytest.mark.parametrize(
    ("results", "state"),
    [
        (["Passed"], "passed"),
        (["Failed"], "failed"),
        (["Skipped"], "skipped"),
        (["Passed", "Failed"], "failed"),
        (["Expected Failure"], "not run"),
        ([], "not run"),
    ],
)
def test_the_bundle_of_xcode_gives_the_result(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, results: list[str], state: str
) -> None:
    case = {"nodeType": "Test Case", "nodeIdentifier": "Tests/Tax/tax()"}
    nodes = [{**case, "result": result} for result in results]
    monkeypatch.setattr(
        regression_reports, "_xcode_test_nodes", Mock(return_value=(nodes, tmp_path))
    )
    ended = _result(tmp_path, "swift", None, "", "xcodebuild")
    assert (ended.state, ended.expected) == (state, "Expected Failure" in results)


XCODE = {
    "E1": ("tax", "Passed", 0, _want("passed", "tax")),
    "E2": (
        "tax",
        "Passed",
        65,
        _want("error", "tax", clash=("passed", "ended with exit code 65")),
    ),
    "E3": ("tax", "Failed", 65, _want("failed", "tax")),
    "E3, code 0": ("tax", "Failed", 0, _want("failed", "tax")),
    "E6": ("tax", "Skipped", 0, _want("skipped")),
    "E7": ("tax", "Expected Failure", 0, _want("not run", expected=True)),
    "E8": ("other", "Failed", 65, _want("error")),
    "E9": ("other", "Passed", 0, _want("not run")),
}


@pytest.mark.parametrize("row", XCODE)
def test_the_bundle_of_xcode_and_its_exit_code_agree_or_prove_nothing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, row: str
) -> None:
    name, result, code, ended = XCODE[row]
    case = {"nodeType": "Test Case", "nodeIdentifier": f"Tests/Tax/{name}()"}
    nodes = [{"nodeType": "Test Suite", "children": [{**case, "result": result}]}]
    monkeypatch.setattr(
        regression_reports, "_xcode_test_nodes", Mock(return_value=(nodes, tmp_path))
    )
    _same(_result(tmp_path, "swift", None, "", "xcodebuild", code), ended)


def test_a_pass_of_xcode_beside_a_failure_proves_nothing_and_a_retry_does_not_count(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    case = {"nodeType": "Test Case", "result": "Passed"}
    tries = [{"nodeType": "Repetition", "result": "Failed"}]
    tax = {**case, "nodeIdentifier": "Tests/Tax/tax()", "children": tries}
    other = {**case, "nodeIdentifier": "Tests/Tax/other()", "result": "Failed"}
    nodes = Mock(side_effect=[([tax], tmp_path), ([tax, other], tmp_path)])
    monkeypatch.setattr(regression_reports, "_xcode_test_nodes", nodes)
    ended = _result(tmp_path, "swift", None, "", "xcodebuild", 0)
    _same(ended, _want("passed", "tax"))
    ended = _result(tmp_path, "swift", None, "", "xcodebuild", 65)
    _same(ended, _want("error", clash=("passed", "failed (exit code 65)")))


@pytest.mark.parametrize("state", ["error", "skipped", "not run"])
def test_a_result_with_no_full_name_is_owed_in_the_default_check(state: str) -> None:
    ended, test = Ended(state), ("test/tax_test.dart", "tax", "0" * 40)
    with pytest.raises(UnnamedTest):
        judge_named(ended, (1, '{"type":"done"}'), test, (), quick=False)
    assert not proof_owner._head_end(ended, quick=False)


def test_a_skip_with_a_full_name_is_refused_only_in_the_default_check() -> None:
    ended = Ended("skipped", "tax")
    assert proof_owner._head_end(ended, quick=False)
    assert not proof_owner._head_end(ended, quick=True)


def test_an_expected_failure_with_no_full_name_blocks_only_the_quick_run() -> None:
    ended = Ended("not run", expected=True)
    assert proof_owner._head_end(ended, quick=True)
    assert not proof_owner._head_end(ended, quick=False)


def test_a_pass_of_dart_before_the_fix_counts_only_when_the_last_word_gives_it(
    tmp_path: Path,
) -> None:
    """A formatter behind the runner can end with another exit code, so only the report decides."""
    path, test = PATHS["dart"], {"id": 1, "name": "tax", "suiteID": 0}
    done = {"testID": 1, "result": "success", "skipped": False, "hidden": False}
    gate = cast(Gate, {"name": "tests", "role": "tests", "command": ["dart"]})
    group = cast(Group, {"path": ".", "language": "dart", "checks": [gate]})

    def judged(won: bool) -> str | None:
        events = [
            {"type": "suite", "suite": {"id": 0, "path": path}},
            {"type": "testStart", "test": test},
            {"type": "testDone", **done},
            {"type": "done", "success": won},
        ]
        out = "\n".join(map(json.dumps, events))
        start = Mock(return_value=subprocess.CompletedProcess(["dart"], 1, out))
        selected, none = (tmp_path, group, gate, "tax"), tmp_path / "none"
        ended, _ = ended_run(
            selected, none, path, tmp_path, start, quick=False, head=False
        )
        return judge_named(ended, (1, out), (path, "tax", "0" * 40), (), quick=False)

    assert "passes on the code before the fix" in str(judged(won=True))
    with pytest.raises(UnnamedTest):
        judged(won=False)
