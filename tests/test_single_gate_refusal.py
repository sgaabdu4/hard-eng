"""#1454: `--gate` of a gate that reads coverage in the run is refused, and the refusal judges the gate that the run would start."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from gate_config import Gate
from test_single_gate_coverage import (
    OTHER,
    PERFORMANCE,
    READER,
    REFUSAL,
    SCAN,
    TESTS,
    entry_point,
    fallow_runs,
    project,
)


@pytest.mark.parametrize(
    ("layout", "home"),
    [
        ("fallow-first", "web"),
        ("performance", "web"),
        ("two-packages", "web"),
        ("no-tests-gate", "web"),
        ("shared", "."),
    ],
)
def test_a_single_gate_run_of_a_coverage_reader_is_refused_in_every_layout(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    layout: str,
    home: str,
) -> None:
    checks = {
        "fallow-first": [SCAN, *OTHER, TESTS],
        "performance": [PERFORMANCE, *OTHER, TESTS, SCAN],
        "two-packages": [*OTHER, TESTS, SCAN],
        "no-tests-gate": [SCAN],
        "shared": [SCAN],
    }[layout]
    language = None if layout == "no-tests-gate" else "javascript"
    web = project(tmp_path, monkeypatch, runner, checks, language)
    (web / "calls.txt").write_text("1")
    config = json.loads((tmp_path / "hard-eng.gates.json").read_text())
    if layout == "two-packages":
        (tmp_path / "lib").mkdir()
        (tmp_path / "lib/calls.txt").write_text("1")
        lib: dict[str, object] = {"path": "lib", "depends_on": [], "checks": [TESTS]}
        config["packages"] = [lib, {**config["packages"][0], "depends_on": ["lib"]}]
    if layout == "performance":
        scripts = {"scripts": {"test:performance": "bun test tests/performance"}}
        (web / "package.json").write_text(json.dumps({"name": "web", **scripts}))
    if layout == "shared":
        shared: dict[str, list[Gate]] = {"packages": [], "shared": [SCAN]}
        config = shared
    (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
    name = f"{home}/dead-code-duplicates"
    with pytest.raises(ValueError) as refused:
        runner.check(gate=name)
    assert str(refused.value) == REFUSAL.format(name=name, full="")
    assert capsys.readouterr().out == ""
    assert fallow_runs(tmp_path) == []
    assert not (web / "coverage/junit.xml").exists()


@pytest.mark.parametrize(
    ("packages", "asked", "answer"),
    [
        (
            "two",
            ["--only-language", "javascript"],
            REFUSAL.format(name=READER, full=""),
        ),
        (
            "two",
            [],
            (
                "Gate dead-code-duplicates matches multiple gates: "
                "web/dead-code-duplicates, app/dead-code-duplicates; "
                "pass one of those selectors."
            ),
        ),
        ("one", [], REFUSAL.format(name=READER, full="")),
        (
            "one",
            ["--quick"],
            (
                "Unknown gate: dead-code-duplicates. Available gates: "
                "web/format-lint, web/focused-tests, web/typing-style, web/types"
            ),
        ),
    ],
    ids=["two-languages-filtered", "two-matches", "one-match", "quick"],
)
def test_the_refusal_judges_the_gate_that_the_run_selects(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    packages: str,
    asked: list[str],
    answer: str,
) -> None:
    """The name resolves after the language filter, as the run resolves it: a JavaScript filter leaves the one JavaScript reader beside a Dart one, which is refused; with no filter, two matches get the selector's own answer; a quick run keeps no reader, so the selector answers there too."""
    web = project(tmp_path, monkeypatch, runner, [*OTHER, TESTS, SCAN])
    (web / "calls.txt").write_text("1")
    if packages == "two":
        config = json.loads((tmp_path / "hard-eng.gates.json").read_text())
        app: dict[str, object] = {"path": "app", "depends_on": [], "checks": [SCAN]}
        if asked:
            app["language"] = "dart"
        config["packages"].append(app)
        (tmp_path / "hard-eng.gates.json").write_text(json.dumps(config))
        (tmp_path / "app").mkdir()
    words = [".hooks/hard-eng.py", "check", *asked, "--gate", "dead-code-duplicates"]
    with pytest.raises(ValueError) as refused:
        entry_point(runner, monkeypatch, words)
    assert str(refused.value) == answer
    assert "Language filter" not in capsys.readouterr().out
    assert fallow_runs(tmp_path) == []
