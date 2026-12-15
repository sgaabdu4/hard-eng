import io
import json
import shutil
import subprocess
from pathlib import Path
from types import ModuleType

import debt
import pytest
from gate_config import Gate, Group
from reports import validate_scanner_log
from requirement_registry import RULE_PROOFS, registry_entries
from scan_findings import semgrep_findings
from tool_setup import command_uv_env

SOURCE = Path(__file__).resolve().parents[1]
FIXTURES = SOURCE / "tests/fixtures/send-limit"
REQUIREMENT = "HE-SEND-LIMIT"
RULE = "send-limit-code-scheduled-js"
SECURITY: Gate = {
    "name": "security",
    "role": "security",
    "command": [
        "semgrep",
        "scan",
        "--metrics=off",
        "--disable-version-check",
        "--jobs=2",
        "--error",
        "--json",
        "--output",
        "semgrep.json",
        ".",
    ],
    "report": {"type": "semgrep", "path": "semgrep.json"},
}
ROOT_GROUP: Group = {"path": ".", "checks": [SECURITY]}


def scan(runner: ModuleType, *names: str) -> bool:
    for name in names:
        shutil.copyfile(FIXTURES / name, runner.ROOT / name)
    command = runner.prepare_command(ROOT_GROUP, SECURITY, 900)
    run = subprocess.run(
        command,
        cwd=runner.ROOT,
        env=command_uv_env(command),
        capture_output=True,
        text=True,
        check=False,
        timeout=900,
    )
    assert run.returncode in (0, 1), run.stderr
    validate_scanner_log("semgrep", io.StringIO(run.stderr))
    report = json.loads((runner.ROOT / "semgrep.json").read_text())
    assert report["errors"] == []
    assert {name for name in names if name.endswith((".js", ".ts"))} <= set(
        report["paths"]["scanned"]
    )
    return run.returncode == 1


@pytest.mark.scan
@pytest.mark.parametrize(
    ("files", "expected"),
    [
        (("deno-cron.ts",), ["deno-cron.ts:6", "deno-cron.ts:19"]),
        (("listeners.js",), ["listeners.js:10", "listeners.js:6"]),
        (("worker.ts", "capped-worker.ts"), ["worker.ts:10", "worker.ts:7"]),
        (("near-misses.ts", "appwrite.json"), ["near-misses.ts:67"]),
    ],
    ids=["deno-cron", "listeners", "worker", "near-misses"],
)
def test_the_security_gate_reports_only_unbounded_unattended_email(
    runner: ModuleType, files: tuple[str, ...], expected: list[str]
) -> None:
    failed = scan(runner, *files)
    findings = semgrep_findings(runner.ROOT / "semgrep.json")
    matching = [line for line in findings if REQUIREMENT in line or RULE in line]
    assert sorted(line.split()[0] for line in matching) == sorted(expected)
    assert all(REQUIREMENT in line and RULE in line for line in matching)
    assert failed


@pytest.mark.scan
def test_a_send_limit_finding_can_be_recorded_as_gate_debt(
    runner: ModuleType,
) -> None:
    failed = {"./security"} if scan(runner, "near-misses.ts") else set()
    assert debt.record(runner.ROOT, [ROOT_GROUP], failed, {}) == 0
    recorded = debt.load(runner.ROOT).get("./security", dict[str, int]())
    assert sum(count for line, count in recorded.items() if RULE in line) == 1


def test_send_limit_has_a_registered_check() -> None:
    entries, errors = registry_entries(SOURCE)
    assert not errors
    assert entries[REQUIREMENT][0] == "check"
    assert REQUIREMENT in RULE_PROOFS
