"""A check names the copy of a pinned tool that it starts, refuses a Fallow copy of another version, and calls a missing tool missing (#1383)."""

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path
from types import ModuleType

import debt
import pytest
import scan_findings
from conftest import configure
from fallow_settings import checked_fallow
from gate_config import Gate
from test_gate_tools import clean_typescript_report
from tool_setup import PACKAGES, TOOL_VERSIONS

PIN = TOOL_VERSIONS["fallow"]
OLD = "3.54.0"
RUNS_COPY = "import shutil; shutil.copy('wrote.json', 'fallow.json')"
STEP = "write the gate as `fallow <arguments>`"


def fallow_gate(root: Path, version: str | None, status: int = 0) -> str:
    """A gate that starts Fallow in a form that Hard Eng cannot read, with a copy in the package folder."""
    report = clean_typescript_report(None)
    if version is not None:
        report["version"] = version
        package = root / "node_modules/fallow/package.json"
        package.parent.mkdir(parents=True)
        package.write_text(json.dumps({"name": "fallow", "version": version}))
    (root / "wrote.json").write_text(json.dumps(report))
    command = [sys.executable, "-c", f"{RUNS_COPY}; raise SystemExit({status})"]
    gate: dict[str, object] = {
        "name": "unused",
        "command": command,
        "report": {"type": "fallow", "path": "fallow.json"},
    }
    configure(root, [gate])
    return str((root / "node_modules/fallow").resolve())


@pytest.mark.parametrize("status", [0, 1])
def test_a_fallow_copy_of_another_version_is_refused_with_both_versions_and_its_path(
    runner: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str], status: int
) -> None:
    path = fallow_gate(tmp_path, OLD, status)
    assert runner.check(timeout=120) == 1
    line = next(
        line for line in capsys.readouterr().out.splitlines() if "FAIL unused" in line
    )
    assert f"fallow {OLD} ran from {path}" in line
    assert f"Hard Eng pins fallow {PIN}" in line
    assert STEP in line
    assert scan_findings.scan_unjudged(debt.OUTPUTS["./unused"])


@pytest.mark.parametrize("version", [PIN, None])
def test_a_fallow_report_of_the_pinned_version_or_of_no_version_passes(
    runner: ModuleType, tmp_path: Path, version: str | None
) -> None:
    fallow_gate(tmp_path, version)
    assert runner.check(timeout=120) == 0


def test_a_copy_outside_the_folders_of_the_gate_is_said_to_be_unseen(
    runner: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    fallow_gate(tmp_path, OLD)
    shutil.rmtree(tmp_path / "node_modules")
    assert runner.check(timeout=120) == 1
    said = "ran from a copy that Hard Eng cannot see from the gate's folder"
    assert said in capsys.readouterr().out


def test_a_missing_tool_is_called_missing_with_its_step_and_is_never_recorded(
    runner: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    words = ["sh", "-c", "PATH=/nowhere; dart-decimate check ."]
    configure(tmp_path, [{"name": "copies", "command": words}])
    assert runner.check(timeout=120) == 1
    shown = capsys.readouterr().out
    pin = TOOL_VERSIONS["dart-decimate"]
    assert (
        "This gate did not run: exit 127 means that `dart-decimate` was not found. "
        f"Hard Eng installs dart-decimate {pin} only for a gate whose command it can read: "
        "write the gate as `dart-decimate <arguments>`, or as `bun run <script>` where "
        "the script is exactly that command; then run the check again."
    ) in shown.splitlines()
    assert scan_findings.scan_unjudged(debt.OUTPUTS["./copies"])
    assert not scan_findings.scan_unjudged("some finding")


SHELLS = [name for name in ("sh", "dash", "bash", "zsh", "ksh") if shutil.which(name)]


@pytest.mark.parametrize(
    "command",
    [*([shell, "-c", "no-such-tool x"] for shell in SHELLS), ["env", "no-such-tool"]],
    ids=[*SHELLS, "env"],
)
def test_the_missing_program_is_read_from_the_words_of_each_real_shell(
    command: list[str],
) -> None:
    from tool_copies import missing_program

    done = subprocess.run(command, capture_output=True, text=True, check=False)
    assert done.returncode == 127
    assert missing_program(done.stderr) == "no-such-tool"


@pytest.mark.parametrize(
    ("output", "name"),
    [
        ("sh: 1: dart-decimate: not found", "dart-decimate"),
        ("sh: line 1: jscpd: command not found", "jscpd"),
        ("sh: jscpd: command not found", "jscpd"),
        ("zsh:1: command not found: jscpd", "jscpd"),
        ("bun: command not found: vitest", "vitest"),
        ("env: jscpd: No such file or directory", "jscpd"),
        ("cat: notes.txt: No such file or directory", None),
        ("error while loading shared libraries: libssl.so.3", None),
        ("not found", None),
        ("", None),
    ],
)
def test_only_the_words_of_a_missing_program_name_one(
    output: str, name: str | None
) -> None:
    from tool_copies import missing_program, missing_tool_note

    assert missing_program(f"some text\n{output}\n") == name
    assert bool(missing_tool_note(output)) == (name is not None)


def test_a_missing_program_that_hard_eng_does_not_pin_gets_the_install_step() -> None:
    from tool_copies import missing_tool_note

    assert (
        "`vitest` was not found. Install `vitest`, or add it to the project's "
        "dependencies and install them; then run the check again."
    ) in missing_tool_note("bun: command not found: vitest")


def test_a_check_prints_the_version_and_the_path_of_each_tool_it_prepared(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    import tool_setup

    tool = tmp_path / "bin/fallow"
    tool.parent.mkdir()
    tool.write_text("#!/bin/sh\n")
    tool.chmod(0o755)

    def prepared(*_: object, **__: object) -> None:
        monkeypatch.setenv("PATH", f"{tool.parent}{os.pathsep}{os.environ['PATH']}")

    monkeypatch.setattr(tool_setup, "provision_pinned", prepared)
    monkeypatch.setattr(tool_setup, "bun_node", prepared)
    tool_setup.provision_batch([f"{PACKAGES['fallow']}@{PIN}"], 30, offline=False)
    assert f"Tool: fallow {PIN} at {tool}" in capsys.readouterr().out.splitlines()


def test_a_report_that_cannot_be_read_keeps_its_own_error(tmp_path: Path) -> None:
    from tool_copies import refuse_other_version

    report = tmp_path / "fallow.json"
    refuse_other_version(report, tmp_path)
    report.write_text("[]")
    refuse_other_version(report, tmp_path)
    gate: Gate = {"name": "unused", "command": ["fallow"]}
    with pytest.raises((ValueError, AttributeError, TypeError)):
        checked_fallow(report, tmp_path, gate, ["fallow"])


def project_files(root: Path, files: dict[str, object]) -> None:
    for name, content in files.items():
        text = content if isinstance(content, str) else json.dumps(content)
        (root / name).write_text(text)


RANGE: dict[str, object] = {"devDependencies": {"fallow": "^3.0.0"}}
OWN_PINS: dict[str, dict[str, object]] = {
    "manifest": {"package.json": {"devDependencies": {"fallow": OLD}}},
    "bun.lock": {
        "package.json": RANGE,
        "bun.lock": f'{{"packages": {{"fallow": ["fallow@{OLD}", "", {{}}, "sha"],}},}}',
    },
    "package-lock": {
        "package.json": RANGE,
        "package-lock.json": {"packages": {"node_modules/fallow": {"version": OLD}}},
    },
    "pnpm": {
        "package.json": RANGE,
        "pnpm-lock.yaml": "importers:\n\n  .:\n    devDependencies:\n      fallow:\n"
        f"        specifier: ^3.0.0\n        version: {OLD}\n",
    },
}


def judged(root: Path) -> str:
    """The refusal of the report that the gate of `fallow_gate` writes, or nothing."""
    from tool_copies import refuse_other_version

    try:
        refuse_other_version(root / "wrote.json", root)
    except ValueError as error:
        return str(error)
    return ""


@pytest.mark.parametrize("source", list(OWN_PINS))
def test_a_copy_of_the_version_that_the_project_pins_is_accepted(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, source: str
) -> None:
    fallow_gate(tmp_path, OLD)
    project_files(tmp_path, OWN_PINS[source])
    assert judged(tmp_path) == ""
    monkeypatch.setitem(TOOL_VERSIONS, "fallow", "99.0.0")
    assert judged(tmp_path) == ""


@pytest.mark.parametrize("ci", ["", "true"])
def test_a_copy_that_matches_neither_pin_is_refused_in_words_that_are_true_in_ci(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, ci: str
) -> None:
    path = fallow_gate(tmp_path, OLD)
    project_files(tmp_path, {"package.json": {"devDependencies": {"fallow": "3.50.0"}}})
    monkeypatch.setenv("CI", ci)
    said = judged(tmp_path)
    assert f"fallow {OLD} ran from {path}" in said
    assert f"Hard Eng pins fallow {PIN}" in said
    assert "this project pins fallow 3.50.0" in said
    assert "CI gets" not in said


@pytest.mark.parametrize(
    "command",
    [
        ["bash", "-c", "node_modules/.bin/no-such-tool"],
        ["bash", "-c", "./no-such-tool test"],
    ],
    ids=["bash-bin", "bash-local"],
)
def test_the_missing_program_is_read_from_bash_paths(
    tmp_path: Path, command: list[str]
) -> None:
    from tool_copies import missing_program

    done = subprocess.run(
        command, capture_output=True, text=True, check=False, cwd=tmp_path
    )
    assert done.returncode == 127
    name = missing_program(done.stderr)
    assert name is not None
    assert name.endswith("no-such-tool")


@pytest.mark.parametrize(
    ("said", "name"),
    [
        (
            "timeout: failed to run command 'no-such-tool': No such file or directory",
            "no-such-tool",
        ),
        (
            "timeout: failed to run command ‘no-such-tool’: No such file or directory",
            "no-such-tool",
        ),
        ("nice: 'no-such-tool': No such file or directory", "no-such-tool"),
        ("nice: ‘no-such-tool’: No such file or directory", "no-such-tool"),
        (
            "timeout: failed to execute process: No such file or directory (os error 2)",
            None,
        ),
        ("nice: No such file or directory", None),
    ],
)
def test_a_starter_that_names_the_missing_program_is_read(
    said: str, name: str | None
) -> None:
    """The words of GNU `timeout` and `nice`, plain and in a UTF-8 locale, and of the Rust ones, which name no program."""
    from tool_copies import missing_program

    assert missing_program(f"{said}\n") == name


def test_the_missing_program_of_an_env_shebang_is_read(tmp_path: Path) -> None:
    from tool_copies import missing_program

    script = tmp_path / "start"
    script.write_text("#!/usr/bin/env no-such-tool\n")
    script.chmod(0o755)
    done = subprocess.run([str(script)], capture_output=True, text=True, check=False)
    assert done.returncode == 127
    assert missing_program(done.stderr) == "no-such-tool"
