"""A gate that reads the coverage of a tests gate that this run leaves out says why, or is left out with it."""

import json
from pathlib import Path

import pytest
from conftest import git, init
from fallow_resolved import proved_hits
from gate_config import Gate, Group
from gate_schedule import CI_LEAVES

MAP = "coverage/coverage-final.json"
ONLY = "Fallow may read only the coverage-final.json that a tests gate writes in this group, and never a committed file"


@pytest.mark.parametrize(
    ("value", "tracked", "in_run", "words"),
    [
        (MAP, False, True, None),
        (
            MAP,
            False,
            False,
            "which a tests gate of this group writes, but not in this run",
        ),
        (MAP, True, True, "which is tracked by Git"),
        (MAP, True, False, "which is tracked by Git"),
        ("other/coverage-final.json", False, False, ""),
        ("other/coverage-final.json", True, True, ""),
    ],
)
def test_each_coverage_refusal_names_its_own_cause(
    tmp_path: Path, value: str, tracked: bool, in_run: bool, words: str | None
) -> None:
    root = tmp_path / "repository"
    init(root)
    path = root / value
    path.parent.mkdir(parents=True)
    path.write_text("{}")
    if tracked:
        git(root, "add", value)
    configured = ["coverage/lcov.info"]
    hits = proved_hits(
        {"health": {"coverage": value}},
        root,
        (configured if in_run else [], None, configured),
    )
    if words is None:
        assert hits == []
    elif words:
        assert hits[0].startswith(f"health.coverage is {value}, {words}")
    else:
        assert hits == [f"health.coverage is {value}; {ONLY}"]


FLAG = f"fallow dead-code --coverage {MAP}"


def group(root: Path, script: str, coverage: bool = True) -> Group:
    report = {"type": "lcov-tests", "tests": "coverage/junit.xml"}
    if coverage:
        report["coverage"] = "coverage/lcov.info"
    tests: Gate = {
        "name": "tests",
        "role": "tests",
        "command": ["bun", "run", "test"],
        "report": report,
    }
    scan: Gate = {
        "name": "boundaries",
        "role": "boundaries",
        "command": ["bun", "run", "boundaries"],
    }
    (root / "package.json").write_text(json.dumps({"scripts": {"boundaries": script}}))
    return {"path": ".", "language": "javascript", "checks": [scan, tests]}


@pytest.mark.parametrize(
    ("script", "settings", "coverage", "left"),
    [
        (FLAG, None, True, True),
        (f"fallow dead-code --coverage={MAP}", None, True, True),
        ("fallow dead-code", {"health": {"coverage": MAP}}, True, True),
        ("fallow dead-code", {"health": {}}, True, False),
        ("fallow dead-code", None, True, False),
        ("fallow dead-code --coverage other/coverage-final.json", None, True, False),
        (FLAG, None, False, False),
        ("eslint .", {"health": {"coverage": MAP}}, True, False),
        ("echo fallow", {"health": {"coverage": MAP}}, True, False),
        ("fallow dead-code && eslint .", {"health": {"coverage": MAP}}, True, False),
        ("vite build", None, True, False),
        ("fallow dead-code", {"extends": "plain.json"}, True, False),
        ("fallow dead-code", {"extends": "map.json"}, True, True),
        ("fallow dead-code", {"extends": "npm:absent-settings"}, True, False),
        ("fallow dead-code", {"extends": "absent.json"}, True, False),
        ("fallow dead-code", {"health": {"coverage": "other/map.json"}}, True, False),
        (
            "fallow dead-code",
            {"extends": "map.json", "health": {"coverage": "other/map.json"}},
            True,
            False,
        ),
        (
            "fallow dead-code --config plain.json",
            {"health": {"coverage": MAP}},
            True,
            False,
        ),
    ],
)
def test_a_script_reader_of_coverage_is_left_to_ci_with_its_tests_gate(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    script: str,
    settings: dict[str, object] | None,
    coverage: bool,
    left: bool,
) -> None:
    from reports import quick_groups

    (tmp_path / "plain.json").write_text("{}")
    (tmp_path / "map.json").write_text(json.dumps({"health": {"coverage": MAP}}))
    if settings is not None:
        (tmp_path / ".fallowrc.json").write_text(json.dumps(settings))
    groups = [group(tmp_path, script, coverage)]
    try:
        kept = quick_groups(tmp_path, groups, quick=False, ci_owned=True)
    finally:
        CI_LEAVES.clear()
    names = [gate["name"] for gate in kept[0]["checks"]]
    assert names == ([] if left else ["boundaries"])
    named = "boundaries, tests" if left else "tests"
    assert f"These gates did not run here: {named}." in capsys.readouterr().out
