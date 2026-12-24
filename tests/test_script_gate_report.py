"""A gate behind a package script records from Fallow's report, and the debt record is no source (#1826)."""

import json
from collections import Counter
from pathlib import Path
from types import ModuleType

import debt
import gate_config
import pytest
import update
from comments import validate_suppressions
from conftest import commit, git
from debt import Record
from gate_config import DEBT_FILE, SOURCE_FILE, Gate, GateConfig
from gate_schedule import STATIC_RUN
from reports import quick_groups
from test_basic_mode import no_provisioning
from test_comments import switch_root
from test_debt_schedule import made_up_release
from test_debt_update import answers
from test_key_literals import KEY as PROVIDER_KEY
from test_native_reports import FIXTURES, fake_tool
from test_setup import repository
from update_runner import UPDATE_BRANCH

SCRIPT = "fallow --only dead-code,health --max-file-size 0 --fail-on-issues"
REPORT = "coverage/fallow-lint-boundaries.json"
GATE: Gate = {
    "name": "lint:boundaries",
    "role": "boundaries",
    "command": ["bun", "run", "lint:boundaries"],
}
FLAGS = ["--format", "json", "--output-file", REPORT]
KEY = "./lint:boundaries"
FOUND = "src/lib.ts:N unused_types Unused"
TEXT_RECORD = {
    "● Unused type exports (N)": 1,
    "✗ N type (N.Ns)": 1,
    "Failed: dead-code (N issue)": 1,
}


def installed_gate(installer: ModuleType, root: Path) -> Gate:
    """The gate as setup and update leave it in a project whose script runs Fallow."""
    repository(root)
    manifest = {"private": True, "scripts": {"lint:boundaries": SCRIPT}}
    (root / "package.json").write_text(json.dumps(manifest))
    (root / "app.ts").write_text("export const value = 1;\n")
    config = installer.gate_config(root)
    config["packages"][0]["checks"].append(dict(GATE))
    (root / "hard-eng.gates.json").write_text(json.dumps(config))
    installer.install(root)
    checks = json.loads((root / "hard-eng.gates.json").read_text())["packages"][0]
    (gate,) = [g for g in checks["checks"] if g["name"] == "lint:boundaries"]
    return gate


def test_an_update_moves_a_script_gate_text_record_to_the_report_lines(
    installer: ModuleType,
    runner: ModuleType,
    tmp_path: Path,
    tmp_path_factory: pytest.TempPathFactory,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """The update gives the gate behind a package script its report, its recorded text lines become one line for the unused type, and the update PR check passes."""
    updated = installed_gate(installer, tmp_path_factory.mktemp("installed"))
    assert updated == {
        **GATE,
        "command": [*GATE["command"], *FLAGS],
        "report": {"type": "fallow", "path": REPORT},
    }
    tools = tmp_path_factory.mktemp("tools")
    fake_tool(tools, monkeypatch, "fallow", FIXTURES / "fallow/combined-unused-type", 1)
    gates = tmp_path / "hard-eng.gates.json"
    gates.write_text(json.dumps({"packages": [], "shared": [GATE]}))
    (tmp_path / "package.json").write_text(
        json.dumps({"scripts": {"lint:boundaries": SCRIPT}})
    )
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    (tmp_path / ".hooks").mkdir()
    (tmp_path / SOURCE_FILE).write_text(json.dumps({"revision": "a" * 40}))
    (tmp_path / ".hooks/tool_setup.py").write_text(
        "TOOL_VERSIONS: dict[str, str] = {}\n"
    )
    before = Record({KEY: Counter(TEXT_RECORD)}, {})
    (tmp_path / DEBT_FILE).write_text(before.text())
    base = commit(tmp_path, "an older release recorded the scan text")
    git(tmp_path, "branch", "-f", "main", "HEAD")
    git(tmp_path, "switch", "-qc", UPDATE_BRANCH)
    (tmp_path / SOURCE_FILE).write_text(json.dumps({"revision": "b" * 40}))
    gates.write_text(json.dumps({"packages": [], "shared": [updated]}))
    (tmp_path / DEBT_FILE).write_text(Record(before.gates, {}, None, "main").text())
    commit(tmp_path, "Update Hard Eng")
    made_up_release(monkeypatch, frozenset({"hard-eng.gates.json"}))
    monkeypatch.setattr(update, "verified_revision", answers(True))
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    # One gate stands for the project, so no package group is asked of its manifest.
    monkeypatch.setattr(gate_config, "package_manifests", lambda *_: set[object]())
    assert runner.adopt(update=True) == 0
    record = debt.load_record(tmp_path)
    assert record is not None
    assert record.gates == {KEY: Counter({FOUND: 1})}
    git(tmp_path, "add", "--", DEBT_FILE)
    git(tmp_path, "commit", "-q", "--amend", "--no-edit", "--only", "--", DEBT_FILE)
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    assert runner.adopt(judged=base) == 0


RUN = ["bun", "run", "scan"]
ADDED = [*("--format", "json"), "--output-file", "coverage/fallow-scan.json"]
JSON = [*("--format", "json")]


def refreshed(
    root: Path, command: list[str], scripts: dict[str, str], *others: Gate
) -> Gate:
    """The `scan` gate after the setup step that brings scanner gates up to date."""
    # Imported here, so the update test also runs on a tree that has no such module.
    from script_reports import refresh_scanner_gates

    (root / "package.json").write_text(json.dumps({"scripts": scripts}))
    gate: Gate = {"name": "scan", "command": list(command)}
    config: GateConfig = {"packages": [], "shared": [*others, gate]}
    refresh_scanner_gates(root, config)
    return gate


@pytest.mark.parametrize(
    ("command", "script", "added", "report"),
    [
        (RUN, SCRIPT, ADDED, "coverage/fallow-scan.json"),
        (["bun", "scan"], SCRIPT, ADDED, "coverage/fallow-scan.json"),
        (RUN, f"bunx fallow@3.59.1 {SCRIPT[7:]}", ADDED, "coverage/fallow-scan.json"),
        (RUN, f"{SCRIPT} --format json", ADDED[2:], "coverage/fallow-scan.json"),
        (RUN, f"{SCRIPT} --format=json", ADDED[2:], "coverage/fallow-scan.json"),
        ([*RUN, *JSON], SCRIPT, ADDED[2:], "coverage/fallow-scan.json"),
        (RUN, f"{SCRIPT} --output-file coverage/own.json", JSON, "coverage/own.json"),
        (
            RUN,
            f"{SCRIPT} --format json --output-file=coverage/own.json",
            [],
            "coverage/own.json",
        ),
    ],
    ids=[
        *("run", "no-run", "bunx", "json", "json-equals"),
        *("json-in-gate", "own-report", "own-report-and-json"),
    ],
)
def test_each_gate_command_and_script_has_one_result(
    tmp_path: Path,
    command: list[str],
    script: str,
    added: list[str],
    report: str,
) -> None:
    """A gate that Hard Eng can read gets the report a direct gate gets, keeps its script and keeps its other words."""
    gate = refreshed(tmp_path, command, {"scan": script})
    run = command if command[1] == "run" else RUN
    assert gate == {
        "name": "scan",
        "command": [*run, *added],
        "report": {"type": "fallow", "path": report},
    }


@pytest.mark.parametrize(
    ("command", "scripts"),
    [
        (["npm", "run", "scan"], {"scan": SCRIPT}),
        (["pnpm", "run", "scan"], {"scan": SCRIPT}),
        (["pnpm", "scan"], {"scan": SCRIPT}),
        (["yarn", "run", "scan"], {"scan": SCRIPT}),
        (["yarn", "scan"], {"scan": SCRIPT}),
        (["bun", "run", "--silent", "scan"], {"scan": SCRIPT}),
        (RUN, {"scan": "bun run real", "real": SCRIPT}),
        (RUN, {"scan": f"bun x fallow@3.59.1 {SCRIPT[7:]}"}),
        (RUN, {"scan": f"{SCRIPT} && echo done"}),
        (RUN, {"scan": f"echo start; {SCRIPT}"}),
        (RUN, {"scan": f"{SCRIPT} | cat"}),
        (RUN, {"scan": SCRIPT, "prescan": "echo start"}),
        (RUN, {"scan": SCRIPT, "postscan": "echo done"}),
        (RUN, {"scan": f"uv run {SCRIPT}"}),
        (RUN, {"scan": "uvx fallow@3.59.1 --fail-on-issues"}),
        (RUN, {"scan": "node scan.mjs"}),
        (RUN, {"scan": "fallow dead-code --fail-on-issues"}),
        (RUN, {"scan": "fallow architecture --fail-on-issues"}),
        (RUN, {"scan": f"{SCRIPT} src"}),
        (RUN, {"scan": f"{SCRIPT} --format compact"}),
        (RUN, {"scan": f"{SCRIPT} -f compact"}),
        ([*RUN, "--format", "compact"], {"scan": f"{SCRIPT} --format human"}),
        (RUN, {"scan": f"{SCRIPT} --output-file ../outside.json"}),
        (RUN, {"scan": f"{SCRIPT} --output-file"}),
        (RUN, {}),
    ],
)
def test_a_form_that_hard_eng_cannot_read_keeps_its_gate(
    tmp_path: Path, command: list[str], scripts: dict[str, str]
) -> None:
    assert refreshed(tmp_path, command, scripts) == {
        "name": "scan",
        "command": command,
    }


def test_a_script_gate_takes_no_other_gates_report_file(tmp_path: Path) -> None:
    """Two checks may not write one report file, so the second gate stays as it was."""
    other: Gate = {
        "name": "first",
        "command": ["true"],
        "report": {"type": "fallow", "path": "coverage/own.json"},
    }
    script = f"{SCRIPT} --output-file coverage/own.json"
    gate = refreshed(tmp_path, RUN, {"scan": script}, other)
    assert gate == {"name": "scan", "command": RUN}


def test_static_runs_a_scripted_gate_as_one_fallow_command(tmp_path: Path) -> None:
    """`--static` keeps the gate that gained a report: it runs the script's Fallow command with no coverage."""
    scripts = {"lint:boundaries": f"{SCRIPT} --coverage coverage/coverage-final.json"}
    (tmp_path / "package.json").write_text(json.dumps({"scripts": scripts}))
    gate: Gate = {
        "name": "dead-code",
        "role": "dead-code",
        "command": ["bun", "run", "lint:boundaries", *FLAGS],
        "report": {"type": "fallow", "path": REPORT},
    }
    try:
        (group,) = quick_groups(
            tmp_path, [{"path": ".", "checks": [gate]}], static=True
        )
    finally:
        STATIC_RUN.clear()
    assert group["checks"] == [{**gate, "command": [*SCRIPT.split(), *FLAGS]}]


HINT = "To suppress: // fallow-" + "ignore-next-line unused-type"
# Other lines a tool can print that the switch-off forms also match.
PRINTED = [
    HINT,
    "set " + "FALLOW_" + "CONFIG=ci.toml to change it",
    "rerun with HYPOTHESIS_" + "MAX_EXAMPLES=1 to reproduce",
]
RECORD = Record({KEY: Counter(dict.fromkeys(PRINTED, 1))}, {}).text()


@pytest.mark.parametrize("full", [False, True], ids=["changed-lines", "whole-project"])
def test_the_debt_record_may_quote_a_suppression_hint(
    tmp_path: Path, full: bool
) -> None:
    """The record only repeats tool output, so a hint that Fallow prints is no switch-off there."""
    root = switch_root(tmp_path, "notes.txt", "")
    (root / DEBT_FILE).write_text(RECORD)
    if full:
        commit(root, "record")
    validate_suppressions(root, "HEAD", full=full)


def with_field(name: str, value: object) -> str:
    return json.dumps({**json.loads(RECORD), name: value}, indent=2)


@pytest.mark.parametrize(
    ("name", "text"),
    [
        (DEBT_FILE, with_field("ignore", HINT)),
        (DEBT_FILE, with_field("schedules", [{"total": 1, "prs": 0, "why": HINT}])),
        (DEBT_FILE, RECORD.replace('"rules": {}', f'"rules": "{HINT}", "rules": {{}}')),
        (f"web/{DEBT_FILE}", RECORD),
        (f"{DEBT_FILE}.json", RECORD),
    ],
    ids=["field", "schedule-field", "key-twice", "folder", "other-name"],
)
@pytest.mark.parametrize("full", [False, True], ids=["changed-lines", "whole-project"])
def test_a_debt_file_that_holds_more_than_the_record_is_read(
    tmp_path: Path, name: str, text: str, full: bool
) -> None:
    """Only the record itself is left out; a suppression in any other file of that kind is refused."""
    root = switch_root(tmp_path, "notes.txt", "")
    (root / name).parent.mkdir(exist_ok=True)
    (root / name).write_text(text)
    if full:
        commit(root, "record")
    verb = "holds" if full else "adds"
    with pytest.raises(ValueError, match=f"{name}:[0-9]+ {verb} 'fallow-"):
        validate_suppressions(root, "HEAD", full=full)


def test_a_debt_file_that_is_no_record_is_read(tmp_path: Path) -> None:
    root = switch_root(tmp_path, "notes.txt", "")
    (root / DEBT_FILE).write_text(f"// {HINT}\n{RECORD}")
    with pytest.raises(ValueError, match=f"{DEBT_FILE}:1 adds 'fallow-"):
        validate_suppressions(root, "HEAD")


def test_the_secret_rule_still_reads_the_debt_record(tmp_path: Path) -> None:
    root = switch_root(tmp_path, "notes.txt", "")
    record = Record({KEY: Counter({PROVIDER_KEY: 1})}, {})
    (root / DEBT_FILE).write_text(record.text())
    with pytest.raises(ValueError, match=f"{DEBT_FILE}:[0-9]+ adds a secret value"):
        validate_suppressions(root, "HEAD")
