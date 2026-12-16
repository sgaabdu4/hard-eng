"""Semgrep checks a rule file with its own engine before a scan; a fall back to the weaker check fails the security gate, and so does a log that could hide it."""

import io
import json
import subprocess
from collections.abc import Sequence
from pathlib import Path

import debt
import pytest
import reports
import yaml
from gate_config import Gate, Group
from hot_paths import LANGUAGE_FILES, RULES, Present, filtered_rules
from scan_findings import SEMGREP_FELL_BACK
from tool_setup import command_uv_env, managed_command

SOURCE = Path(__file__).resolve().parents[1]
SHIPPED_RULES = sorted((SOURCE / ".agents/skills/he").glob("*/*.yaml"))
FELL_BACK = SEMGREP_FELL_BACK + " (RuleParseError)\n"
REUSED_TEXT = """rules:
  - id: first
    languages: [python]
    severity: ERROR
    message: First.
    patterns:
      - pattern-not-inside: &inside |
          def $F(...):
            ...
      - pattern: slow(...)
  - id: second
    languages: [python]
    severity: ERROR
    message: Second.
    patterns:
      - pattern-not-inside: *inside
      - pattern: slower(...)
"""


def load_log(rules: Sequence[Path], root: Path, *flags: str) -> str:
    """What Semgrep prints when it loads one or more rule files and scans one empty file."""
    (root / "empty.py").write_text("")
    configs = [arg for path in rules for arg in ("--config", str(path))]
    command = managed_command(["semgrep", "scan", *configs, "--metrics=off"])
    result = subprocess.run(
        [*command, *flags, "--json", "--output", "report.json", "empty.py"],
        cwd=root,
        env=command_uv_env(command),
        capture_output=True,
        text=True,
        timeout=900,
        check=False,
    )
    assert result.returncode == 0, result.stderr[-2000:]
    return result.stdout + result.stderr


def test_a_semgrep_log_that_shows_the_weaker_rule_check_fails_the_gate() -> None:
    for summary in ("│ Scan Status │\nScanning 3\n", "  | Scan Summary |  \n"):
        reports.validate_scanner_log("semgrep", io.StringIO(summary))
    with pytest.raises(ValueError, match="weaker check"):
        reports.validate_scanner_log(
            "semgrep", io.StringIO("Scan Status\n" + FELL_BACK)
        )


NO_SUMMARY_LOGS = [
    "",
    "Scanning 3 files\n",
    FELL_BACK,
    '{"paths": {"scanned": ["docs/Scan Summary.py", "Scan Status"]}}\n',
    "Findings in Scan Summary.py\n",
]


@pytest.mark.parametrize("log", NO_SUMMARY_LOGS)
def test_a_semgrep_log_without_a_scan_summary_fails_the_gate(log: str) -> None:
    """Quiet mode prints no summary and hides the line of the weaker check, so a log without a summary proves nothing. A title counts only on a line of its own, so a scanned path that holds the words does not."""
    with pytest.raises(ValueError, match="printed no scan summary"):
        reports.validate_scanner_log("semgrep", io.StringIO(log))


def security_gate(root: Path) -> tuple[Group, Gate]:
    """A security gate with a clean Semgrep report on disk."""
    gate: Gate = {
        "name": "security",
        "role": "security",
        "command": ["semgrep", "scan", "."],
        "report": {"type": "semgrep", "path": "coverage/semgrep.json"},
    }
    (root / "coverage").mkdir(exist_ok=True)
    (root / "coverage/semgrep.json").write_text(json.dumps({"results": []}))
    return {"path": ".", "checks": [gate]}, gate


UNJUDGED_LOGS = {
    "weaker rule check": "Scan Status\n" + FELL_BACK + "Semgrep could not check\n",
    "no scan summary": "Semgrep printed no scan summary: it stopped before the scan\n",
}


@pytest.mark.parametrize("output", UNJUDGED_LOGS.values(), ids=UNJUDGED_LOGS)
def test_a_scan_that_could_not_be_judged_is_never_recorded_or_forgiven_as_an_old_finding(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], output: str
) -> None:
    """A first adoption records what a gate fails with today. A check that Semgrep could not make in full is not a finding to keep."""
    group, gate = security_gate(tmp_path)
    assert debt.record(tmp_path, [group], {"./security"}, {"./security": output}) == 1
    assert "must pass before adoption" in capsys.readouterr().out
    assert not (tmp_path / debt.DEBT_FILE).exists()
    recorded = dict.fromkeys(output.splitlines(), 1)
    (tmp_path / debt.DEBT_FILE).write_text(
        json.dumps({"version": 1, "gates": {"./security": recorded}})
    )
    assert debt.judge(tmp_path, group, gate, True, output) is True


@pytest.mark.parametrize("output", UNJUDGED_LOGS.values(), ids=UNJUDGED_LOGS)
def test_a_later_adoption_keeps_the_recorded_findings_of_a_scan_it_could_not_judge(
    tmp_path: Path, output: str
) -> None:
    """The record can only shrink by a finding that is gone. A run that could not judge the scan has shown no finding gone."""
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    group, _ = security_gate(tmp_path)
    recorded = {"src/app.py:N python.lang.old-rule An old finding": 2}
    file = tmp_path / debt.DEBT_FILE
    file.write_text(json.dumps({"version": 1, "gates": {"./security": recorded}}))
    assert debt.record(tmp_path, [group], {"./security"}, {"./security": output}) == 0
    assert json.loads(file.read_text())["gates"] == {"./security": recorded}


def test_the_shipped_rule_files_are_the_known_ones() -> None:
    names = [path.relative_to(SOURCE).as_posix() for path in SHIPPED_RULES]
    assert names == [
        ".agents/skills/he/security/dart.yaml",
        ".agents/skills/he/security/swift.yaml",
        ".agents/skills/he/semgrep/performance.yaml",
        ".agents/skills/he/semgrep/python.yaml",
        ".agents/skills/he/semgrep/send-limit.yaml",
    ]
    assert all("rules" in yaml.safe_load(path.read_text()) for path in SHIPPED_RULES)


@pytest.mark.scan
def test_semgrep_checks_each_shipped_rule_file_with_its_own_engine(
    tmp_path: Path,
) -> None:
    total_rules = sum(
        len(yaml.safe_load(path.read_text())["rules"]) for path in SHIPPED_RULES
    )
    log = load_log(SHIPPED_RULES, tmp_path)
    assert f"with {total_rules} Code rules" in log
    reports.validate_scanner_log("semgrep", io.StringIO(log))


@pytest.mark.scan
def test_each_filtered_rule_copy_passes_semgreps_own_rule_check(
    tmp_path: Path,
) -> None:
    original = RULES.read_text()
    copies: list[Path] = []
    total_rules = 0
    for language in (*LANGUAGE_FILES, "generic"):
        present = Present(
            frozenset() if language == "generic" else frozenset({language}),
            frozenset({".sql", ".prisma", ".js"})
            if language == "generic"
            else frozenset(),
        )
        copy_dir = tmp_path / language
        copy_dir.mkdir()
        copy = copy_dir / "filtered.yaml"
        text = filtered_rules(original, present)
        assert text != original
        total_rules += len(yaml.safe_load(text)["rules"])
        copy.write_text(text)
        copies.append(copy)
    log = load_log(copies, tmp_path)
    assert f"with {total_rules} Code rules" in log
    reports.validate_scanner_log("semgrep", io.StringIO(log))


@pytest.mark.scan
def test_real_semgrep_in_quiet_mode_fails_the_gate(tmp_path: Path) -> None:
    """Quiet mode hides the line of the weaker check on a rule file that has the fault; the missing summary still fails the gate."""
    rules = tmp_path / "rules.yaml"
    rules.write_text(REUSED_TEXT)
    log = load_log([rules], tmp_path, "--quiet")
    assert SEMGREP_FELL_BACK not in log
    with pytest.raises(ValueError, match="printed no scan summary"):
        reports.validate_scanner_log("semgrep", io.StringIO(log))


@pytest.mark.scan
def test_real_semgrep_still_names_the_weaker_check_the_way_the_gate_reads_it(
    tmp_path: Path,
) -> None:
    """A text value that a rule reuses through a YAML alias as a pattern is one cause; if Semgrep changes its wording, this test fails and the gate rule is updated with it."""
    rules = tmp_path / "rules.yaml"
    rules.write_text(REUSED_TEXT)
    with pytest.raises(ValueError, match="weaker check"):
        reports.validate_scanner_log(
            "semgrep", io.StringIO(load_log([rules], tmp_path))
        )
