"""Shrink-only adoption debt for findings that existing code had at install."""

import json
import re
import shlex
import sys
import threading
from collections import Counter
from pathlib import Path
from types import ModuleType

import debt
import debt_change
import pytest
from conftest import commit, git
from gate_config import Gate, Group
from hot_paths import CI_SEND_LIMIT
from project_files import KEPT, keeping
from test_basic_mode import no_provisioning

HINT = "  The debt file has no line numbers. Run the tool of this check on the files of this change to find the new ones."


@pytest.fixture(autouse=True)
def git_folder(tmp_path: Path) -> None:
    """`adopt` runs in a Git checkout, where the rule pass lists the project's files."""
    git(tmp_path, "init", "-q")


FINDINGS = "import pathlib, sys; text = pathlib.Path('findings.txt').read_text(); print(text, end=''); sys.exit(bool(text))"


def run(runner: ModuleType, group: Group, check: Gate, findings: str) -> bool:
    (Path(runner.ROOT) / "findings.txt").write_text(findings)
    return runner.run_gate(group, check, 30, threading.Lock())


def test_only_a_scan_with_send_limits_can_clear_its_debt(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    check: Gate = {
        "name": "security",
        "role": "security",
        "command": ["semgrep", "scan"],
    }
    group: Group = {"path": ".", "checks": [check]}
    key = "src/jobs.ts:N agents.skills.he.semgrep.send-limit-code-scheduled-js HE-SEND-LIMIT: Read a stored send count"
    recorded = Counter({key: 1})
    monkeypatch.setattr(debt, "load", lambda _: {"./security": recorded})
    monkeypatch.setattr(debt, "judge_keeps_gate", lambda *_: False)
    fixed: list[Counter[str]] = []
    monkeypatch.setattr(
        debt_change, "fixed_line_problem", lambda *args: fixed.append(args[-1]) or True
    )
    with keeping("references"):
        assert debt.judge(tmp_path, group, check, False, "") is False
        assert fixed == []
        assert recorded == {key: 1}
        KEPT["references"][CI_SEND_LIMIT] = True
        assert debt.judge(tmp_path, group, check, False, "") is True
        assert fixed == [debt.by_form(recorded)]


def test_old_findings_pass_new_ones_fail_and_fixed_ones_must_be_dropped(
    runner: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    lint: Gate = {
        "name": "lint",
        "role": "lint",
        "command": [sys.executable, "-c", FINDINGS],
    }
    group: Group = {"path": ".", "checks": [lint]}
    runner.RECORDING.set()
    try:
        assert (
            run(runner, group, lint, "\x1b[1ma.py:3:1: F841 unused x\x1b[0m\n") is True
        )
    finally:
        runner.RECORDING.clear()
    assert debt.record(tmp_path, [group], set(runner.FAILED_GATES), debt.OUTPUTS) == 0
    recorded = json.loads((tmp_path / debt.DEBT_FILE).read_text())
    assert recorded == {
        "version": 1,
        "schedules": [{"total": 1, "prs": 0}],
        "gates": {"./lint": {"a.py:N:N: FN unused x": 1}},
        "rules": {},
    }
    capsys.readouterr()

    assert run(runner, group, lint, "a.py:9:1: F841 unused x\n") is False
    assert (
        "DEBT lint @ .: the failure above holds only the 1 lines"
        in capsys.readouterr().out
    )
    assert (
        run(runner, group, lint, "a.py:9:1: F841 unused x\nb.py:2:1: F841 unused y\n")
        is True
    )
    assert "  b.py:2:1: F841 unused y" in capsys.readouterr().out
    assert run(runner, group, lint, "") is True
    assert "1 recorded lines are fixed" in capsys.readouterr().out

    assert debt.record(tmp_path, [group], set(), {}) == 0
    assert not (tmp_path / debt.DEBT_FILE).exists()


def test_a_new_finding_beyond_the_debt_prints_its_real_line(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    lint: Gate = {"name": "lint", "role": "lint", "command": ["biome"]}
    group: Group = {"path": ".", "checks": [lint]}
    kind = "lint/suspicious/noDebugger"
    recorded = {f"src/fN.ts:N:N {kind}": 25}
    (tmp_path / debt.DEBT_FILE).write_text(
        json.dumps({"version": 1, "gates": {"./lint": recorded}})
    )
    old = "".join(
        f"src/f{number:02d}.ts:{number}:5 {kind}\n" for number in range(1, 26)
    )
    assert debt.judge(tmp_path, group, lint, True, old) is False
    capsys.readouterr()
    price = f"{tmp_path}/app/price-list.tsx:41:9 lint/style/useConst\n"
    assert debt.judge(tmp_path, group, lint, True, price) is True
    assert capsys.readouterr().out.splitlines()[1:] == [
        "  ./app/price-list.tsx:41:9 lint/style/useConst"
    ]
    extra = old.splitlines(keepends=True)[0]
    assert debt.judge(tmp_path, group, lint, True, old + extra) is True
    printed = capsys.readouterr().out.splitlines()
    assert printed[1] == "  1 of these 26 lines are new; the others are recorded:"
    assert len(printed) == 3 + 20 + 1
    assert printed[-1] == "  6 more lines not shown"
    two = price + f"{tmp_path}/app/cart.tsx:3:1 lint/style/useConst\n"
    assert debt.judge(tmp_path, group, lint, True, old + extra + two) is True
    mixed = capsys.readouterr().out.splitlines()
    assert mixed[1:3] == [
        "  ./app/price-list.tsx:41:9 lint/style/useConst",
        "  ./app/cart.tsx:3:1 lint/style/useConst",
    ]
    assert mixed[3] == "  1 of these 26 lines are new; the others are recorded:"
    assert mixed[4] == HINT
    assert mixed[-1] == "  8 more lines not shown"


def test_a_later_adoption_only_drops_lines(tmp_path: Path) -> None:
    lint: Gate = {"name": "lint", "role": "lint", "command": ["ruff"]}
    group: Group = {"path": ".", "checks": [lint]}
    assert debt.record(tmp_path, [group], {"./lint"}, {"./lint": "a.py:1 x\n"}) == 0
    more = {"./lint": "a.py:1 x\nb.py:1 y\n"}
    assert debt.record(tmp_path, [group], {"./lint"}, more) == 0
    assert debt.load(tmp_path) == {"./lint": {"a.py:N x": 1}}


def test_adopt_says_how_many_new_findings_it_left_out(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    lint: Gate = {"name": "lint", "role": "lint", "command": ["ruff"]}
    group: Group = {"path": ".", "checks": [lint]}
    assert debt.record(tmp_path, [group], {"./lint"}, {"./lint": "a.py:1 x\n"}) == 0
    assert "Did not record" not in capsys.readouterr().out
    more = {"./lint": "a.py:1 x\nb.py:1 y\nc.py:1 z\n"}
    assert debt.record(tmp_path, [group], {"./lint"}, more) == 0
    said = capsys.readouterr().out
    assert "Recorded 1 old findings in hard-eng.debt.json; at most 1 may stay" in said
    assert (
        "Did not record 2 new findings in ./lint; `check` fails until they are fixed."
        in said
    )


NEVER_DEBT = ["tests", "lockfiles", "secrets-files", "secrets-history"]


@pytest.mark.parametrize("role", NEVER_DEBT)
def test_tests_lockfiles_and_secrets_never_become_debt(
    tmp_path: Path, role: str, capsys: pytest.CaptureFixture[str]
) -> None:
    check: Gate = {"name": role, "role": role, "command": ["tool"]}
    group: Group = {"path": ".", "checks": [check]}
    assert debt.record(tmp_path, [group], {f"./{role}"}, {f"./{role}": "failed\n"}) == 1
    assert not (tmp_path / debt.DEBT_FILE).exists()
    assert "must pass before adoption" in capsys.readouterr().out


@pytest.mark.parametrize("role", NEVER_DEBT)
def test_hand_written_debt_never_passes_tests_lockfiles_or_secrets(
    tmp_path: Path, role: str
) -> None:
    """HE-DEBT-SHRINK-ONLY: an entry written by hand for one of these gates changes nothing."""
    check: Gate = {"name": role, "role": role, "command": ["tool"]}
    group: Group = {"path": ".", "checks": [check]}
    written = {"version": 1, "gates": {f"./{role}": {"failed": 1}}}
    (tmp_path / debt.DEBT_FILE).write_text(json.dumps(written))
    assert debt.judge(tmp_path, group, check, True, "failed\n") is True


def test_a_gate_that_cannot_run_is_never_passed_as_debt(
    runner: ModuleType, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    lint: Gate = {"name": "lint", "role": "lint", "command": [str(tmp_path / "gone")]}
    group: Group = {"path": ".", "checks": [lint]}
    runner.RECORDING.set()
    try:
        assert runner.run_gate(group, lint, 30, threading.Lock()) is True
    finally:
        runner.RECORDING.clear()
    adopted = debt.record(tmp_path, [group], set(runner.FAILED_GATES), debt.OUTPUTS)
    assert runner.run_gate(group, lint, 30, threading.Lock()) is True
    assert adopted == 1
    assert "must pass before adoption" in capsys.readouterr().out


def test_report_findings_count_beside_the_output(tmp_path: Path) -> None:
    report = tmp_path / "coverage/semgrep.json"
    report.parent.mkdir()
    result = {"check_id": "rule", "path": "a.py", "extra": {"lines": "eval(x)"}}
    report.write_text(json.dumps({"results": [result, result]}))
    security: Gate = {
        "name": "security",
        "role": "security",
        "command": ["semgrep"],
        "report": {"type": "semgrep", "path": "coverage/semgrep.json"},
    }
    group: Group = {"path": ".", "checks": [security]}
    found = debt.fingerprints(tmp_path, group, security, f"Ran 3 rules in {tmp_path}\n")
    assert found == {"rule a.py eval(x)": 2, "Ran N rules in .": 1}


@pytest.mark.parametrize(
    ("kind", "report", "expected"),
    [
        (
            "osv",
            {
                "results": [
                    {
                        "packages": [
                            {
                                "package": {"name": "lib", "version": "1.0.2"},
                                "vulnerabilities": [{"id": "GHSA-b"}, {"id": "GHSA-a"}],
                            },
                            {"package": {"name": "safe", "version": "2.0.0"}},
                        ]
                    }
                ]
            },
            "lib 1.0.2 GHSA-a,GHSA-b",
        ),
        (
            "jscpd",
            {
                "duplicates": [
                    {
                        "firstFile": {"name": "a.ts"},
                        "secondFile": {"name": "b.ts"},
                        "fragment": "const x = 1;",
                    }
                ]
            },
            "a.ts b.ts const x = 1;",
        ),
        (
            "deptry",
            [
                {
                    "error": {"code": "DEP001", "message": "missing"},
                    "module": "requests",
                    "location": {"file": "app.py", "line": 1, "column": 0},
                }
            ],
            "DEP001 requests app.py",
        ),
    ],
)
def test_osv_jscpd_and_deptry_reports_become_debt_lines(
    tmp_path: Path, kind: str, report: object, expected: str
) -> None:
    (tmp_path / "report.json").write_text(json.dumps(report))
    check: Gate = {
        "name": kind,
        "role": "dependencies",
        "command": [kind],
        "report": {"type": kind, "path": "report.json"},
    }
    group: Group = {"path": ".", "checks": [check]}
    assert debt.fingerprints(tmp_path, group, check, "") == {expected: 1}


def dead_code(kind: str, line: int, name: str) -> object:
    if kind == "fallow":
        item = {"path": "src/a.ts", "line": line, "export_name": name}
        return {"check": {"unused_exports": [item]}}
    item = {"path": "lib/a.dart", "line": line, "rule_id": "unused", "message": name}
    return {"findings": [item]}


@pytest.mark.parametrize(
    ("kind", "recorded"),
    [
        ("fallow", "src/a.ts:N unused_exports helperN"),
        ("dart-decimate", "lib/a.dart:N unused helperN"),
    ],
)
def test_a_dead_code_report_records_its_findings_by_place(
    tmp_path: Path, kind: str, recorded: str
) -> None:
    report = tmp_path / "coverage/dead-code.json"
    report.parent.mkdir()
    report.write_text(json.dumps(dead_code(kind, 12, "helper1"), indent=2))
    check: Gate = {
        "name": "dead-code",
        "role": "dead-code-duplicates",
        "command": [kind],
        "report": {"type": kind, "path": "coverage/dead-code.json", "stdout": True},
    }
    group: Group = {"path": ".", "checks": [check]}
    output = "Failed: dead-code (1 issues)\n"
    assert debt.record(tmp_path, [group], {"./dead-code"}, {"./dead-code": output}) == 0
    held = debt.parse(json.loads((tmp_path / debt.DEBT_FILE).read_text()))
    assert held.gates == {"./dead-code": {recorded: 1}}
    report.write_text(json.dumps(dead_code(kind, 30, "helper1"), indent=2))
    assert not debt.judge(tmp_path, group, check, True, output)
    report.write_text(json.dumps(dead_code(kind, 12, "other"), indent=2))
    assert debt.judge(tmp_path, group, check, True, output)


def test_an_unreadable_report_is_never_recorded_as_debt(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    report = tmp_path / "coverage/semgrep.json"
    report.parent.mkdir()
    report.write_text("{")
    security: Gate = {
        "name": "security",
        "role": "security",
        "command": ["semgrep"],
        "report": {"type": "semgrep", "path": "coverage/semgrep.json"},
    }
    group: Group = {"path": ".", "checks": [security]}
    output = {"./security": "Ran 3 rules\n"}
    assert debt.record(tmp_path, [group], {"./security"}, output) == 1
    assert "must pass before adoption" in capsys.readouterr().out


def test_a_mismatched_virtual_env_warning_is_not_a_finding(tmp_path: Path) -> None:
    """uv warns when an outer VIRTUAL_ENV is set; that warning must not count as debt."""
    gate: Gate = {"name": "dependencies", "role": "dependencies", "command": ["uv"]}
    group: Group = {"path": ".", "checks": [gate]}
    output = "warning: `VIRTUAL_ENV=/other/.venv` does not match the project environment path `.venv`\n"
    assert debt.fingerprints(tmp_path, group, gate, output) == {}


def test_debt_appears_only_with_the_install_and_never_grows(repository: Path) -> None:
    """HE-DEBT-SHRINK-ONLY: the debt file is added by the install and only shrinks."""
    path = repository / debt.DEBT_FILE
    base = git(repository, "rev-parse", "HEAD")
    path.write_text(json.dumps({"version": 1, "gates": {"./lint": {"a": 1}}}))
    debt.require_shrink(repository, base)
    (repository / ".hooks").mkdir()
    (repository / ".hooks/hard-eng-source.json").write_text("{}")
    path.unlink()
    installed = commit(repository, "install")
    path.write_text(json.dumps({"version": 1, "gates": {"./lint": {"a": 1}}}))
    with pytest.raises(ValueError, match="only the change that installs"):
        debt.require_shrink(repository, installed)
    recorded = commit(repository, "record debt")
    path.write_text(json.dumps({"version": 1, "gates": {"./lint": {"a": 2}}}))
    with pytest.raises(ValueError, match=r"grew for \./lint"):
        debt.require_shrink(repository, recorded)
    path.write_text(json.dumps({"version": 1, "gates": {"./types": {"b": 1}}}))
    with pytest.raises(ValueError, match=r"grew for \./types"):
        debt.require_shrink(repository, recorded)
    path.write_text(json.dumps({"version": 1, "gates": {}}))
    debt.require_shrink(repository, recorded)


def test_a_debt_file_with_no_gate_lines_is_still_refused_after_the_install(
    repository: Path,
) -> None:
    (repository / ".hooks").mkdir()
    (repository / ".hooks/hard-eng-source.json").write_text("{}")
    installed = commit(repository, "install")
    (repository / debt.DEBT_FILE).write_text(json.dumps({"version": 1, "gates": {}}))
    with pytest.raises(ValueError, match="only the change that installs"):
        debt.require_shrink(repository, installed)


def test_adoption_restarts_with_pyyaml_like_the_check(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    import importlib.util
    import os
    from importlib.machinery import ModuleSpec

    class Restarted(Exception):
        pass

    def restart(_file: str, arguments: list[str]) -> None:
        raise Restarted(arguments)

    find_spec = importlib.util.find_spec

    def without_yaml(name: str, package: str | None = None) -> ModuleSpec | None:
        return None if name == "yaml" else find_spec(name, package)

    def adopting(_root: Path) -> None:
        pytest.fail("adopted without PyYAML")

    monkeypatch.setattr(importlib.util, "find_spec", without_yaml)
    monkeypatch.setattr(os, "execvp", restart)
    monkeypatch.setattr(runner, "check_lock", adopting)
    monkeypatch.setattr(sys, "argv", ["hard-eng.py", "adopt"])
    with pytest.raises(Restarted) as restarted:
        runner.main()
    arguments = restarted.value.args[0]
    assert arguments[:5] == ["uv", "run", "--no-project", "--with", "pyyaml"]
    assert arguments[-2:] == ["hard-eng.py", "adopt"]


@pytest.mark.parametrize("tracked", [True, False])
def test_adoption_records_what_the_fixed_code_still_fails_with(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, tracked: bool
) -> None:
    fixing = (
        "import pathlib, sys; p = pathlib.Path('a.py'); t = p.read_text(); "
        "p.write_text(t.replace('old', 'new')); print('a.py:1:1: F1 still wrong'); "
        "print('Fixed 1 error.' if 'old' in t else ''); sys.exit(1)"
    )
    lint = {"name": "lint", "role": "lint", "command": [sys.executable, "-c", fixing]}
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [], "shared": [lint]})
    )
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    commit(tmp_path, "baseline")
    (tmp_path / "a.py").write_text("old\n")
    if tracked:
        commit(tmp_path, "add the source")
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    debt.OUTPUTS.clear()
    assert runner.adopt() == 0
    recorded = json.loads((tmp_path / debt.DEBT_FILE).read_text())["gates"]
    assert recorded == {"./lint": {"a.py:N:N: FN still wrong": 1}}


def adoptable(tmp_path: Path, command: str, installed: bool) -> None:
    lint = {"name": "lint", "role": "lint", "command": [sys.executable, "-c", command]}
    (tmp_path / "hard-eng.gates.json").write_text(
        json.dumps({"packages": [], "shared": [lint]})
    )
    git(tmp_path, "config", "user.name", "Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    if installed:
        (tmp_path / ".hooks").mkdir()
        (tmp_path / ".hooks/hard-eng-source.json").write_text("{}")
    commit(tmp_path, "baseline")
    git(tmp_path, "branch", "-f", "main", "HEAD")


def test_adopt_refuses_first_when_check_would_refuse_the_debt_file(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    ran = tmp_path / "ran.txt"
    failing = f"import pathlib; pathlib.Path({str(ran)!r}).write_text('x'); print('a.py:1:1: F1 bad'); raise SystemExit(1)"
    adoptable(tmp_path, failing, installed=True)
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    debt.OUTPUTS.clear()
    with pytest.raises(
        ValueError, match="HE-DEBT-SHRINK-ONLY: only the change that installs"
    ):
        runner.adopt()
    assert not ran.exists()
    assert not (tmp_path / debt.DEBT_FILE).exists()


def refused(runner: ModuleType) -> str:
    debt.OUTPUTS.clear()
    with pytest.raises(ValueError, match="only the change that installs") as caught:
        runner.adopt()
    return str(caught.value)


def installed_repository(
    tmp_path: Path, only_commit: bool, remote: str | None = None
) -> None:
    adoptable(tmp_path, "print('a.py:1:1: F1 bad'); raise SystemExit(1)", only_commit)
    git(tmp_path, "switch", "-q", "main")
    if not only_commit:
        (tmp_path / ".hooks").mkdir()
        (tmp_path / ".hooks/hard-eng-source.json").write_text("{}")
        commit(tmp_path, "install")
    if remote:
        bare = tmp_path.with_name(tmp_path.name + "-remote.git")
        git(tmp_path, "clone", "-q", "--bare", ".", str(bare))
        if remote == "empty":
            git(tmp_path, "-C", str(bare), "update-ref", "-d", "refs/heads/main")
        git(tmp_path, "remote", "add", "hosted", str(bare))
        git(tmp_path, "fetch", "-q", "hosted")


@pytest.mark.parametrize(
    ("only_commit", "position", "remote"),
    [
        (False, "base", None),
        (False, "other", None),
        (False, "detached", None),
        (True, "base", None),
        (True, "other", None),
        (True, "detached", None),
        (False, "base", "empty"),
        (True, "base", "empty"),
    ],
)
def test_the_step_for_adopt_with_no_remote_can_be_done(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    only_commit: bool,
    position: str,
    remote: str | None,
) -> None:
    installed_repository(tmp_path, only_commit, remote)
    if position != "base":
        git(
            tmp_path,
            "switch",
            "-q",
            *(["-c", "work"] if position == "other" else ["--detach"]),
        )
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    (tmp_path / "mine.txt").write_text("not committed\n")
    (tmp_path / ".git/info/exclude").write_text("mine.txt\n")
    message = refused(runner)
    last: list[str] = []
    if switch := re.search(r"switch to `([^`]+)`", message):
        last = re.findall(r"`(git [^`]+)`", message)
        git(tmp_path, "switch", "-q", switch[1])
        message = refused(runner)
    for step in re.findall(r"`(git [^`]+)`", message):
        git(tmp_path, *shlex.split(step)[1:])
    debt.OUTPUTS.clear()
    assert runner.adopt() == 0
    commit(tmp_path, "install with debt")
    for step in last:
        git(tmp_path, *shlex.split(step)[1:])
    if position == "other" and only_commit:
        git(tmp_path, "merge-base", "main", "work")
    assert (tmp_path / "mine.txt").is_file()
    head = git(tmp_path, "rev-parse", "HEAD")
    git(tmp_path, "switch", "-q", "main")
    git(tmp_path, "merge", "-q", "--no-edit", head)
    assert git(tmp_path, "ls-files", debt.DEBT_FILE) == debt.DEBT_FILE
    assert len(git(tmp_path, "rev-list", "--max-parents=0", "main").split()) == 1


def test_the_adopt_step_stays_out_when_the_remote_has_the_base_branch(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    installed_repository(tmp_path, False, "pushed")
    monkeypatch.setattr(runner, "provision_tools", no_provisioning)
    assert refused(runner).endswith("instead")


def test_the_adopt_step_stays_out_when_the_base_is_given_by_hand(
    runner: ModuleType, tmp_path: Path
) -> None:
    installed_repository(tmp_path, False)
    with pytest.raises(ValueError, match="only the change that installs") as caught:
        debt_change.refuse_new_debt(tmp_path, git(tmp_path, "rev-parse", "HEAD"))
    assert str(caught.value).endswith("instead")


COUNT_WORD_PAIRS = [
    ("Found 3 errors.", "Found 1 error."),
    (
        "3 hidden fixes can be enabled with the `--unsafe-fixes` option.",
        "1 hidden fix can be enabled with the `--unsafe-fixes` option.",
    ),
    ("3 files would be reformatted", "1 file would be reformatted"),
    (" INFO 2 errors", " INFO 1 error"),
    (
        "Checked 3 files in 5ms. No fixes applied.",
        "Checked 1 file in 5ms. No fixes applied.",
    ),
    ("3 issues found.", "1 issue found."),
]


def assert_same_debt_line(repository: Path, recorded: str, current: str) -> None:
    lint: Gate = {"name": "lint", "role": "lint", "command": ["ruff"]}
    group: Group = {"path": ".", "checks": [lint]}
    failed = {"./lint"}
    assert debt.record(repository, [group], failed, {"./lint": recorded + "\n"}) == 0
    base = commit(repository, "record debt")
    written = (repository / debt.DEBT_FILE).read_text()
    assert debt.judge(repository, group, lint, True, current + "\n") is False
    assert debt.record(repository, [group], failed, {"./lint": current + "\n"}) == 0
    assert (repository / debt.DEBT_FILE).read_text() == written
    debt.require_shrink(repository, base)


@pytest.mark.parametrize(("recorded", "current"), COUNT_WORD_PAIRS)
def test_a_count_word_for_one_or_many_is_the_same_debt_line(
    repository: Path, recorded: str, current: str
) -> None:
    assert_same_debt_line(repository, recorded, current)


TIME_PAIRS = [
    (
        "Checked 3 files in 2ms. No fixes applied.",
        "Checked 3 files in 1548\u00b5s. No fixes applied.",
    ),
    (
        "Checked 3 files in 1548\u00b5s. No fixes applied.",
        "Checked 3 files in 2ms. No fixes applied.",
    ),
    ("Finished in 1.5s", "Finished in 300ns"),
    ("Finished in 12.25ms", "Finished in 2us"),
]


@pytest.mark.parametrize(("recorded", "current"), TIME_PAIRS)
def test_a_time_in_another_unit_is_the_same_debt_line(
    repository: Path, recorded: str, current: str
) -> None:
    assert_same_debt_line(repository, recorded, current)


SAMPLES = Path(__file__).parent / "fixtures/debt"
LINT: Gate = {"name": "lint", "role": "lint", "command": ["lint"]}
LINT_GROUP: Group = {"path": ".", "checks": [LINT]}


@pytest.mark.parametrize("tool", ["biome", "ruff"])
def test_a_changed_source_line_in_a_code_frame_is_no_new_finding(
    repository: Path, capsys: pytest.CaptureFixture[str], tool: str
) -> None:
    (repository / debt.DEBT_FILE).write_text(
        (SAMPLES / f"{tool}-recorded-by-base.json").read_text()
    )
    after_fix = (SAMPLES / f"{tool}-one.txt").read_text()
    assert debt.judge(repository, LINT_GROUP, LINT, True, after_fix) is True
    printed = capsys.readouterr().out
    assert "findings beyond" not in printed
    assert "recorded lines are fixed" in printed
    assert debt.record(repository, [LINT_GROUP], {"./lint"}, {"./lint": after_fix}) == 0
    recorded = json.loads((repository / debt.DEBT_FILE).read_text())["gates"]["./lint"]
    assert not [line for line in recorded if re.match(r"[> N]*[\u2502|]", line)]
    assert debt.judge(repository, LINT_GROUP, LINT, True, after_fix) is False


RUFF: Gate = {"name": "annotations", "role": "lint", "command": ["ruff", "check"]}
RUFF_GROUP: Group = {"path": ".", "checks": [RUFF]}
NO_FIX = """ANN201 Missing return type annotation for public function `greeting`
 --> main.py:5:5
  |
5 | def greeting(name):
  |     ^^^^^^^^
6 |     return "Hello from " + name + "!"
  |
help: Add return type annotation

Found 1 error.
"""
WITH_FIX = """ANN201 Missing return type annotation for public function `greeting`
  --> main.py:10:5
   |
10 | def greeting(name):
   |     ^^^^^^^^
11 |     return f"Hello from {name}!"
   |
help: Add return type annotation: `str`
   |
9  |
   - def greeting(name):
10 + def greeting(name) -> str:
11 |     return f"Hello from {name}!"
   |
note: This is an unsafe fix and may change runtime behavior

Found 1 error.
1 unsafe fix available with `--fix --unsafe-fixes`.
"""


@pytest.mark.parametrize(("recorded", "now"), [(NO_FIX, WITH_FIX), (WITH_FIX, NO_FIX)])
def test_a_fix_hint_that_ruff_adds_or_drops_for_an_old_finding_is_no_change(
    repository: Path, capsys: pytest.CaptureFixture[str], recorded: str, now: str
) -> None:
    """An edit near an old finding changes what Ruff can fix, not what it found."""
    failed = {"./annotations"}
    outputs = {"./annotations": recorded}
    assert debt.record(repository, [RUFF_GROUP], failed, outputs) == 0
    capsys.readouterr()
    assert debt.judge(repository, RUFF_GROUP, RUFF, True, now) is False
    assert "no new finding" in capsys.readouterr().out
    second = now.replace("Found 1 error.", NO_FIX.replace("greeting", "total"), 1)
    assert debt.judge(repository, RUFF_GROUP, RUFF, True, second) is True
    printed = capsys.readouterr().out
    assert "findings beyond" in printed and "`total`" in printed


def test_a_record_holds_only_the_lines_the_judge_compares(repository: Path) -> None:
    output = {"./annotations": (SAMPLES / "ruff-two.txt").read_text()}
    assert debt.record(repository, [RUFF_GROUP], {"./annotations"}, output) == 0
    record = debt.load_record(repository)
    assert record is not None
    assert (record.lines(), record.schedules) == (5, [(5, 0)])
    commit(repository, "record")
    git(repository, "branch", "-M", "main")
    git(repository, "switch", "-qc", "work")
    (repository / "notes.txt").write_text("one line\n")
    commit(repository, "one line")
    assert debt.record(repository, [RUFF_GROUP], {"./annotations"}, output) == 0
    counted = debt.load_record(repository)
    assert counted is not None
    assert (counted.lines(), counted.schedules) == (5, [(5, 1)])


def test_a_recorded_ruff_finding_in_another_file_is_new(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    output = (SAMPLES / "ruff-two.txt").read_text()
    found = {"./annotations": output}
    assert debt.record(repository, [RUFF_GROUP], {"./annotations"}, found) == 0
    moved = output.replace(" --> a.py:2:8", " --> b.py:2:8")
    assert debt.judge(repository, RUFF_GROUP, RUFF, True, moved) is True
    assert "b.py:2:8" in capsys.readouterr().out


def test_a_list_line_of_another_tool_is_still_a_finding(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    recorded = {"./lint": "- unused file a.ts\n"}
    assert debt.record(repository, [LINT_GROUP], {"./lint"}, recorded) == 0
    now = "- unused file a.ts\n- unused file b.ts\n"
    assert debt.judge(repository, LINT_GROUP, LINT, True, now) is True
    assert "- unused file b.ts" in capsys.readouterr().out


RUFF_FORMAT: Gate = {
    "name": "format",
    "role": "format",
    "command": ["ruff", "format", "--check", "."],
}
ONE_LINE = """unformatted: File would be reformatted
 --> b.py:1:6
  |
  - x = {  'a':1 }
1 + x = {"a": 1}
  |

1 file would be reformatted
"""
THREE_LINES = """unformatted: File would be reformatted
 --> b.py:1:6
  |
  - x = {  'a':1 }
  - y = [ 1,2,3 ]
  - z=f( a , b )
1 + x = {"a": 1}
2 + y = [1, 2, 3]
3 + z = f(a, b)
  |

1 file would be reformatted
"""


def test_a_new_format_fault_beside_an_old_one_is_a_finding(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """The diff lines of the Ruff format check are its findings, not fix advice."""
    group: Group = {"path": ".", "checks": [RUFF_FORMAT]}
    recorded = {"./format": ONE_LINE}
    assert debt.record(repository, [group], {"./format"}, recorded) == 0
    capsys.readouterr()
    assert debt.judge(repository, group, RUFF_FORMAT, True, THREE_LINES) is True
    assert "- y = [ 1,2,3 ]" in capsys.readouterr().out


def test_a_ruff_check_through_uvx_leaves_out_the_fix_advice_too(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    gate: Gate = {**RUFF, "command": ["uvx", "ruff@latest", "check", "."]}
    group: Group = {"path": ".", "checks": [gate]}
    recorded = {"./annotations": NO_FIX}
    assert debt.record(repository, [group], {"./annotations"}, recorded) == 0
    capsys.readouterr()
    assert debt.judge(repository, group, gate, True, WITH_FIX) is False
    assert "no new finding" in capsys.readouterr().out


def test_a_debt_file_recorded_with_link_codes_still_matches(repository: Path) -> None:
    (repository / debt.DEBT_FILE).write_text(
        (SAMPLES / "biome-recorded-by-base.json").read_text()
    )
    recorded = (repository / debt.DEBT_FILE).read_text()
    assert "\\u001b]N;;https://biomejs.dev" in recorded
    again = (SAMPLES / "biome-two.txt").read_text()
    assert debt.judge(repository, LINT_GROUP, LINT, True, again) is False


MISSING_SUITE = (
    "HE-PERFORMANCE-SUITE: tests/performance does not exist; add a test there"
)
PERFORMANCE: Gate = {
    "name": "performance",
    "role": "performance",
    "command": ["pytest", "tests/performance"],
    "report": {"type": "performance-junit", "path": "perf.xml"},
}


def test_the_missing_performance_suite_is_never_debt(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    group: Group = {"path": ".", "checks": [PERFORMANCE]}
    outputs = {"./performance": MISSING_SUITE + "\n"}
    assert debt.record(tmp_path, [group], {"./performance"}, outputs) == 1
    assert not (tmp_path / debt.DEBT_FILE).exists()
    assert (
        "must pass before adoption; fix them first: ./performance"
        in capsys.readouterr().out
    )
    written = {"version": 1, "gates": {"./performance": {MISSING_SUITE: 1}}}
    (tmp_path / debt.DEBT_FILE).write_text(json.dumps(written))
    assert debt.judge(tmp_path, group, PERFORMANCE, True, MISSING_SUITE + "\n") is True
    assert "DEBT" not in capsys.readouterr().out


def test_a_performance_budget_failure_is_still_recorded(tmp_path: Path) -> None:
    group: Group = {"path": ".", "checks": [PERFORMANCE]}
    outputs = {"./performance": "FAILED tests/performance/test_load.py - over budget\n"}
    assert debt.record(tmp_path, [group], {"./performance"}, outputs) == 0
    assert "./performance" in debt.load(tmp_path)


def semgrep_gate() -> tuple[Gate, Group]:
    security: Gate = {
        "name": "security",
        "role": "security",
        "command": ["semgrep"],
        "report": {"type": "semgrep", "path": "semgrep.json"},
    }
    return security, {"path": ".", "checks": [security]}


def test_a_rule_name_matches_its_record_from_another_temp_folder(
    tmp_path: Path,
) -> None:
    report = tmp_path / "semgrep.json"
    security, group = semgrep_gate()
    stable = "agents.skills.he.semgrep.no-eval"

    def semgrep(rule: str) -> None:
        result = {"check_id": rule, "path": "a.py", "extra": {"lines": "eval(x)"}}
        report.write_text(json.dumps({"results": [result]}))

    semgrep("private.var.folders.a1.b-2.T.tmp0c3d.hard-eng-rules.no-eval")
    assert debt.record(tmp_path, [group], {"./security"}, {"./security": "x\n"}) == 0
    assert debt.load(tmp_path)["./security"] == {f"{stable} a.py eval(x)": 1, "x": 1}
    for rule in (
        "tmp.other.folder9.hard-eng-rules.no-eval",
        "var.folders.zz.T.tmp77.hard-eng-rules.no-eval",
        stable,
    ):
        semgrep(rule)
        assert debt.judge(tmp_path, group, security, True, "x\n") is False
    old = {"./security": {"tmp.old.run.hard-eng-rules.no-eval a.py eval(x)": 1, "x": 1}}
    (tmp_path / debt.DEBT_FILE).write_text(json.dumps({"version": 1, "gates": old}))
    assert debt.judge(tmp_path, group, security, True, "x\n") is False


def test_a_recorded_line_matches_when_its_number_column_gets_narrower(
    repository: Path,
) -> None:
    assert_same_debt_line(repository, "999  +     def f(x):", "989 +     def f(x):")


@pytest.mark.parametrize("mark", ["✖", "×"])
def test_the_summary_line_of_biome_is_no_finding(
    repository: Path, capsys: pytest.CaptureFixture[str], mark: str
) -> None:
    warning = "src/a.ts:1:1 lint/style/useConst"
    error = "src/b.ts:2:2 lint/suspicious/noDebugger"
    recorded = (
        f"{warning}\n{error}\n{mark} Some warnings were emitted while running checks.\n"
    )
    assert debt.record(repository, [LINT_GROUP], {"./lint"}, {"./lint": recorded}) == 0
    capsys.readouterr()
    now = f"{error}\n{mark} Some errors were emitted while running checks.\n"
    assert debt.judge(repository, LINT_GROUP, LINT, True, now) is True
    printed = capsys.readouterr().out
    assert "1 recorded lines are fixed" in printed
    assert "findings beyond" not in printed
    unchanged = f"{warning}\n{now}"
    assert debt.judge(repository, LINT_GROUP, LINT, True, unchanged) is False


def test_new_lines_inside_a_recorded_form_get_a_hint(
    repository: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    tmp_path, lint, group = repository, LINT, LINT_GROUP
    kind = "lint/suspicious/noDebugger"
    recorded = {f"src/fN.ts:N:N {kind}": 2}
    (tmp_path / debt.DEBT_FILE).write_text(
        json.dumps({"version": 1, "gates": {"./lint": recorded}})
    )
    old = f"src/f1.ts:1:5 {kind}\nsrc/f2.ts:2:5 {kind}\n"
    assert debt.judge(tmp_path, group, lint, True, old) is False
    capsys.readouterr()
    assert debt.judge(tmp_path, group, lint, True, old + f"src/f3.ts:3:5 {kind}\n")
    printed = capsys.readouterr().out.splitlines()
    assert printed[1] == "  1 of these 3 lines are new; the others are recorded:"
    assert printed[2] == HINT
    assert debt.judge(tmp_path, group, lint, True, "src/g.ts:1:1 lint/style/useConst\n")
    assert HINT not in capsys.readouterr().out


def test_only_the_performance_gate_reads_the_missing_suite_rule(
    tmp_path: Path,
) -> None:
    quoted = "docs.md:3:1 mentions HE-PERFORMANCE-SUITE in a sentence\n"
    group: Group = {"path": ".", "checks": [LINT, PERFORMANCE]}
    assert debt.record(tmp_path, [group], {"./lint"}, {"./lint": quoted}) == 0
    assert debt.load(tmp_path) == {
        "./lint": {"docs.md:N:N mentions HE-PERFORMANCE-SUITE in a sentence": 1}
    }
    assert debt.judge(tmp_path, group, LINT, True, quoted) is False
    written = {"version": 1, "gates": {"./performance": {MISSING_SUITE: 1}}}
    (tmp_path / debt.DEBT_FILE).write_text(json.dumps(written))
    assert debt.judge(tmp_path, group, PERFORMANCE, True, MISSING_SUITE) is True


def test_timer_findings_never_become_debt(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """HE-HOT-PATH: an old zero-delay or next-frame call fails, however it got into the debt file."""
    report = tmp_path / "semgrep.json"
    security, group = semgrep_gate()
    timer = "tmp.run1.hard-eng-rules.next-frame-call-javascript"
    other = "tmp.run1.hard-eng-rules.no-eval"

    def semgrep(*rules: str) -> None:
        results = [
            {"check_id": rule, "path": "a.ts", "extra": {"lines": "call(x)"}}
            for rule in rules
        ]
        report.write_text(json.dumps({"results": results}))

    semgrep(timer, other)
    outputs = {"./security": "x\n"}
    assert debt.record(tmp_path, [group], {"./security"}, outputs) == 0
    assert "Did not record 1 new findings" in capsys.readouterr().out
    kept = {"agents.skills.he.semgrep.no-eval a.ts call(x)": 1, "x": 1}
    assert debt.load(tmp_path)["./security"] == kept
    semgrep(other)
    assert debt.judge(tmp_path, group, security, True, "x\n") is False
    capsys.readouterr()

    recorded = {"x": 1, f"{timer} a.ts call(x)": 1, f"{other} a.ts call(x)": 1}
    written = {"version": 1, "gates": {"./security": recorded}}
    (tmp_path / debt.DEBT_FILE).write_text(json.dumps(written))
    semgrep(timer, other)
    assert debt.judge(tmp_path, group, security, True, "x\n") is True
    assert "never recorded as old findings" in capsys.readouterr().out
    assert debt.record(tmp_path, [group], {"./security"}, outputs) == 0
    assert debt.load(tmp_path)["./security"] == {
        f"{other} a.ts call(x)": 1,
        "x": 1,
    }


def test_an_install_over_real_dart_analyze_lines_keeps_other_rules_as_debt_and_refuses_the_frame_lint(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """HE-HOT-PATH: the lines of the analyzer gate keep their other rules as debt, and the Flutter frame lint is never recorded."""
    analysis: Gate = {
        "name": "types",
        "role": "types",
        "command": ["dart", "analyze", "--fatal-infos", "."],
    }
    group: Group = {"path": ".", "checks": [analysis]}
    text = (Path(__file__).parent / "fixtures/dart-analyze/frame-lint.txt").read_text()
    frame = [line for line in text.splitlines() if "avoid_frame_deferral" in line]
    assert len(frame) == 3
    key = "./types"
    assert debt.record(tmp_path, [group], {key}, {key: text}) == 0
    assert "Did not record 3 new findings in ./types" in capsys.readouterr().out
    recorded = debt.load(tmp_path)[key]
    rules = {line.rsplit(" - ", 1)[-1] for line in recorded if " - " in line}
    assert "avoid_frame_deferral" not in rules
    assert {"deprecated_member_use", "avoid_magic_literals", "avoid_continue"} <= rules

    assert debt.judge(tmp_path, group, analysis, True, text) is True
    assert (
        "3 zero-delay or next-frame calls are never recorded" in capsys.readouterr().out
    )
    fixed = "\n".join(line for line in text.splitlines() if line not in frame)
    assert debt.judge(tmp_path, group, analysis, True, fixed) is False
    capsys.readouterr()

    written = {"version": 1, "gates": {key: {**recorded, frame[0].strip(): 1}}}
    (tmp_path / debt.DEBT_FILE).write_text(json.dumps(written))
    assert debt.judge(tmp_path, group, analysis, True, text) is True
    assert "never recorded as old findings" in capsys.readouterr().out
