"""A failed check ends with one block that lists every failure of the run (#1634)."""

import inspect
import json
import subprocess
import sys
from collections.abc import Sequence
from pathlib import Path
from types import ModuleType
from unittest.mock import patch

import change_size
import debt
import gate_config
import gate_schedule
import plans
import process_group
import project_files
import pytest
import regression_red
import test_shards
from conftest import commit, git
from gate_config import DEBT_FILE, Gate, Group
from plan_order import RegressionCandidate
from test_debt_layouts import APPLE, update_project
from test_plan_e2e import E2E_ROW, MISSING, _plans_in_one_change
from test_plan_order import PLAN, ROW, fix_plan, plan, write
from test_regression_red import _python_group, _setup_calc_fix, _write_py_report
from test_regression_red_round10 import _bun_group

import proof_owner

shard_project = test_shards.shard_project
BLOCK = "Hard Eng: every failure of this run"
TWO = "2 failures that are not gates are listed above"
LINT = "./lint"
PASSES = "passes on the code before the fix at `abc123456789`; it does not reproduce the bug."
PROOFS = [f"`tests/test_a.py::test_x` {PASSES}", f"`tests/test_b.py::test_y` {PASSES}"]
BLOCKED = "the next stage is blocked."


def _nothing(*_args: object, **_kwargs: object) -> None:
    return None


def _finish(
    repo: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    gates: Sequence[str],
    proofs: Sequence[str] = (),
    scope: tuple[bool, bool, str | None, str | None] = (False, False, None, None),
    push: str | None = None,
    refused: tuple[Sequence[str], Sequence[str]] = ((), ()),
    *,
    ci: bool = False,
) -> list[str]:
    def red(*_args: object, **_kwargs: object) -> list[str]:
        return list(proofs)

    def no_edits(*_args: object, **_kwargs: object) -> bool:
        return False

    monkeypatch.setattr("proof_owner.regression_red_problems", red)
    monkeypatch.setattr(process_group, "save_installed", _nothing)
    monkeypatch.setattr(process_group, "record_pass", _nothing)
    monkeypatch.setattr(process_group, "ci_duties", no_edits)
    if ci:
        monkeypatch.setenv("GITHUB_ACTIONS", "true")
    else:
        monkeypatch.setattr(process_group, "ci_repro_note", _nothing)
    monkeypatch.setattr(sys, "argv", ["hard-eng.py", "check"])
    if push is None:
        monkeypatch.delenv("HARD_ENG_PUSH_REF", raising=False)
    else:
        monkeypatch.setenv("HARD_ENG_PUSH_REF", push)
    base = git(repo, "rev-parse", "HEAD")
    capsys.readouterr()
    with (repo / ".git/recap-lock").open("w+") as lock:
        failed = process_group.finish_check(
            lock,
            repo,
            base,
            (None, frozenset(), 0.0, True),
            (
                bool(gates or any(refused)),
                "Complete",
                list(gates),
                list(refused[0]),
                list(refused[1]),
            ),
            (*scope, [_python_group()]),
        )
    assert failed is bool(gates or proofs or any(refused))
    return capsys.readouterr().out.splitlines()


def test_a_failed_gate_and_two_failed_proofs_end_with_three_lines_and_the_count(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    out = _finish(repository, capsys, monkeypatch, [LINT], PROOFS)
    assert out[-5:] == [
        f"{BLOCK} (3):",
        f"  gate failed: {LINT}",
        f"  regression proof failed: {PROOFS[0]}",
        f"  regression proof failed: {PROOFS[1]}",
        (
            f"Hard Eng: verification failed in {LINT}; 2 failures that are not gates "
            f"are listed above; {BLOCKED}"
        ),
    ]


def test_two_rule_refusals_are_two_entries_and_count_as_two(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    base = git(repository, "rev-parse", "HEAD")
    off, marker = "# no" + "qa", "TO" + "DO"
    code = (
        f"def total(x: int) -> int:\n    # {marker}: tax\n    return x  {off}: E501\n"
    )
    (repository / "a.py").write_text(code)
    commit(repository, "change")
    _, rules = debt.checked_rules(repository, base, False, False, None)
    assert [(rule.split(":")[0], rule.splitlines()[1:]) for rule in rules] == [
        ("HE-NO-SWITCH-OFF", [f"  a.py:3 holds '{off}'"]),
        ("HE-COMMENT-LINES", [f"  a.py:2 holds a {marker} marker"]),
    ]
    out = _finish(repository, capsys, monkeypatch, [], refused=([], rules))
    assert out[-4:] == [
        f"{BLOCK} (2):",
        *(f"  rule refusal: {rule.splitlines()[0]}" for rule in rules),
        f"Hard Eng: verification failed; {TWO}; {BLOCKED}",
    ]
    assert debt.refused_at_end(rules)
    err = capsys.readouterr().err.splitlines()
    assert [line for line in err if line.startswith("Hard Eng: ")] == [
        f"Hard Eng: {rule.splitlines()[0]}" for rule in rules
    ]


def test_a_failed_run_with_nothing_to_list_prints_no_block(
    capsys: pytest.CaptureFixture[str],
) -> None:
    plans.report_stage(True, None, [], others=([], [], [], [], False))
    assert capsys.readouterr().out.splitlines() == [
        "Hard Eng: verification failed; the next stage is blocked."
    ]


def test_two_plans_with_no_journeys_line_are_two_entries_and_count_as_two(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    _plans_in_one_change(repository, monkeypatch, {n: (E2E_ROW, "") for n in "ab"})
    _, late = change_size.deferred_stage(repository, "HEAD", "Ready", True, True)
    assert late == [f"features/{name}/PLAN.md: {MISSING}" for name in "ab"]
    out = _finish(repository, capsys, monkeypatch, [], refused=(late, []))
    assert out[-4:] == [
        f"{BLOCK} (2):",
        *(f"  plan fault: {fault}" for fault in late),
        f"Hard Eng: verification failed; {TWO}; {BLOCKED}",
    ]


def test_a_plan_fault_and_a_skipped_plan_test_are_both_listed(
    capsys: pytest.CaptureFixture[str],
) -> None:
    assert "others" in inspect.signature(plans.report_stage).parameters
    fault = "features/tax/PLAN.md: the Status line is missing\nsecond line"
    plans.report_stage(True, None, [], others=([fault], [], [], ["test_skip"], False))
    assert capsys.readouterr().out.splitlines() == [
        f"{BLOCK} (2):",
        "  plan fault: features/tax/PLAN.md: the Status line is missing",
        "  plan test skipped: test_skip",
        (
            f"Hard Eng: verification failed; 2 failures that are not gates are listed "
            f"above; {BLOCKED}"
        ),
    ]


def test_one_failed_gate_keeps_the_final_line(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    out = _finish(repository, capsys, monkeypatch, [LINT])
    assert out[-3:] == [
        f"{BLOCK} (1):",
        f"  gate failed: {LINT}",
        f"Hard Eng: verification failed in {LINT}; {BLOCKED}",
    ]


def test_each_kind_of_failure_has_its_line(
    capsys: pytest.CaptureFixture[str],
) -> None:
    late = ["plan: a deferred fault"]
    rules = ["HE-COMMENT-LINES: a comment in a.py"]
    red = ["features/tax/PLAN.md: regression first, a late test"]
    plans.report_stage(
        True, None, [LINT, "./types"], others=(late, rules, red, ["test_a"], True)
    )
    assert capsys.readouterr().out.splitlines() == [
        f"{BLOCK} (7):",
        "  gate failed: ./lint",
        "  gate failed: ./types",
        "  plan fault: plan: a deferred fault",
        "  rule refusal: HE-COMMENT-LINES: a comment in a.py",
        "  regression proof failed: features/tax/PLAN.md: regression first, a late test",
        "  plan test skipped: test_a",
        "  a gate changed pushed files",
        (
            "Hard Eng: verification failed in ./lint, ./types; 5 failures that are not "
            f"gates are listed above; {BLOCKED}"
        ),
    ]


def test_a_raised_update_judgement_reaches_the_block_with_the_failed_gate(
    runner: ModuleType,
    shard_project: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    base = _no_record(runner, shard_project, monkeypatch)
    block, problems = _late_block(runner, base, capsys)
    assert "lacks 1 it finds" in problems[0]
    assert block == _no_record_block(problems[0])


def _no_record(runner: ModuleType, root: Path, monkeypatch: pytest.MonkeyPatch) -> str:
    base, _ = update_project(runner, root, monkeypatch, None, False)
    record = json.loads((root / DEBT_FILE).read_text())
    del record["gates"]["app/swift-lint"]
    (root / DEBT_FILE).write_text(json.dumps(record))
    git(root, "commit", "-qam", "a Swift gate with no record")
    return base


def _no_record_block(problem: str) -> list[str]:
    rule = (
        "HE-DEBT-SHRINK-ONLY: a new hard-eng.debt.json starts with one schedule of "
        "its 1 lines and prs 0; run `python3 .hooks/hard-eng.py adopt`"
    )
    return [
        f"{BLOCK} (3):",
        "  gate failed: app/swift-lint",
        f"  rule refusal: {rule}",
        f"  update judgement failed: {problem}",
    ]


def test_on_ci_a_raised_judgement_prints_the_repro_line_then_the_block_last(
    runner: ModuleType,
    shard_project: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    base = _no_record(runner, shard_project, monkeypatch)
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    out, problems = _late_run(runner, base, capsys)
    start = out.index(f"{BLOCK} (3):")
    repro = [n for n, line in enumerate(out) if line.startswith("Hard Eng CI repro: ")]
    assert (repro, out[start:]) == ([start - 1], _no_record_block(problems[0]))
    assert "lacks 1 it finds" in problems[0]


def test_on_ci_a_failed_run_prints_the_repro_line_before_the_block(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A run with no base names the commit it compared with, and its local command gets no `--base`."""
    base = git(repository, "rev-parse", "HEAD")
    assert _finish(repository, capsys, monkeypatch, [LINT], ci=True)[-4:] == [
        (
            f"Hard Eng CI repro: base={base}; rules=full ({LINT}); local: "
            "python3 .hooks/hard-eng.py check --full"
        ),
        f"{BLOCK} (1):",
        f"  gate failed: {LINT}",
        f"Hard Eng: verification failed in {LINT}; {BLOCKED}",
    ]


def test_one_update_judgement_with_two_problems_gives_two_block_lines(
    runner: ModuleType,
    shard_project: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    base, _ = update_project(runner, shard_project, monkeypatch, None, False)
    config = json.loads((shard_project / "hard-eng.gates.json").read_text())
    groups = config["packages"]
    swift = next(group for group in groups if group["path"] == "app")
    swift["checks"][0]["command"] = [sys.executable, "-c", "raise SystemExit(1)"]
    monkeypatch.setattr(gate_config, "load_groups", test_shards.serve(groups))
    block, problems = _late_block(runner, base, capsys)
    assert (len(problems), block) == (
        2,
        [
            f"{BLOCK} (3):",
            "  gate failed: app/swift-lint",
            *(f"  update judgement failed: {problem}" for problem in problems),
        ],
    )


def _late_run(
    runner: ModuleType, base: str, capsys: pytest.CaptureFixture[str]
) -> tuple[list[str], list[str]]:
    capsys.readouterr()
    with pytest.raises(ValueError) as raised:
        runner.check(base=base, verify_plan=False, languages=APPLE, full=True)
    return capsys.readouterr().out.splitlines(), str(raised.value).splitlines()


def _late_block(
    runner: ModuleType, base: str, capsys: pytest.CaptureFixture[str]
) -> tuple[list[str], list[str]]:
    out, problems = _late_run(runner, base, capsys)
    start = next((n for n, line in enumerate(out) if line.startswith(BLOCK)), len(out))
    return out[start:], problems


@pytest.mark.parametrize(
    ("quick", "static", "shard", "gate"),
    [
        (False, False, None, None),
        (True, False, None, None),
        (True, True, None, None),
        (False, False, None, "lint"),
        (False, False, "1", None),
        (False, False, "rest", None),
    ],
    ids=["full", "quick", "static", "gate", "shard", "rest"],
)
def test_every_kind_of_failed_run_prints_the_block(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    quick: bool,
    static: bool,
    shard: str | None,
    gate: str | None,
) -> None:
    scope = (quick, static, shard, gate)
    out = _finish(repository, capsys, monkeypatch, [LINT], scope=scope)
    assert out[-3:-1] == [f"{BLOCK} (1):", f"  gate failed: {LINT}"]


def test_a_failed_push_run_prints_the_block(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    out = _finish(repository, capsys, monkeypatch, [LINT], push="refs/heads/fix/tax")
    assert out[-3:-1] == [f"{BLOCK} (1):", f"  gate failed: {LINT}"]


def test_a_passing_run_prints_no_block(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    out = _finish(repository, capsys, monkeypatch, [])
    assert not [line for line in out if line.startswith(BLOCK)]


CALC = "tests/test_calc.py"
TAX = f"{CALC}::test_tax"
FORM = (
    f"{PLAN}: the Same cause line names a fix, so it needs an acceptance row that "
    "starts `- [ ] Regression:` and names, each in backticks, the test as "
    "`<test path>::<test>` and each file that the fix changes; the test fails before "
    "the fix. A change that fixes no bug writes `Same cause: N/A — <reason>`"
)
FAILED = "Hard Eng: regression proofs: 0 proved, 1 failed, 0 owed."


def _history(root: Path, extra: str = "", *, correct: bool = False) -> tuple[str, str]:
    row = f"- [ ] Regression: `{TAX}` fixes `src/calc.py`"
    check = "total(1) == 2" if correct else "total(0) == 0"
    base, before = _setup_calc_fix(
        root,
        f"from src.calc import total\n\ndef test_tax():\n    assert {check}\n",
        "def total(x): return x * 2\n",
        f"{row}\n{extra}",
    )
    return base, f"`{TAX}` {PASSES.replace('abc123456789', before[:12])}"


def _checked(
    root: Path,
    base: str,
    groups: list[Group],
    capsys: pytest.CaptureFixture[str],
    gates: list[str] | None = None,
) -> tuple[bool, list[str], int]:
    capsys.readouterr()
    with (
        project_files.keeping("references"),
        (root / ".git/lock").open("w+") as lock,
    ):
        stage, late = change_size.deferred_stage(root, base, "Ready", False, True)
        refused = debt.refused_at_end(late)
        with patch.object(subprocess, "Popen", wraps=subprocess.Popen) as starts:
            failed = process_group.finish_check(
                lock,
                root,
                base,
                (None, frozenset(), 0.0, True),
                (refused or bool(gates), stage, gates or [], late, []),
                (False, False, None, None, groups),
            )
    return failed, capsys.readouterr().out.splitlines(), starts.call_count


@pytest.mark.parametrize("fault", ["features/a/PLAN.md", PLAN], ids=["other", "same"])
def test_a_deferred_fault_keeps_another_plans_skip_and_proof(
    repository: Path, capsys: pytest.CaptureFixture[str], fault: str
) -> None:
    base, proof = _history(repository)
    content = (repository / PLAN).read_text() if fault == PLAN else plan()
    write(repository, fault, content.replace("## Risks + recovery", ""))
    commit(repository, "plan lacks a section")
    report = _write_py_report(repository, CALC, ["test_tax"])
    report.write_text(
        report.read_text().replace(
            "</testsuite>",
            '<testcase name="test_works"><skipped/></testcase></testsuite>',
        )
    )
    failed, out, _ = _checked(repository, base, [_python_group()], capsys)
    assert failed
    assert out == [
        "FAIL plan acceptance tests were skipped: test_works",
        f"FAIL {proof}",
        FAILED,
        f"{BLOCK} (3):",
        f"  plan fault: {fault}: plan needs one filled '## Risks + recovery' section",
        f"  regression proof failed: {proof}",
        "  plan test skipped: test_works",
        f"Hard Eng: verification failed; 3 failures that are not gates are listed above; {BLOCKED}",
    ]


@pytest.mark.parametrize(
    "bad", [f"`{TAX}`", "`src/calc.py`"], ids=["no-file", "no-test"]
)
def test_a_malformed_row_keeps_the_good_row(
    repository: Path, capsys: pytest.CaptureFixture[str], bad: str
) -> None:
    base, proof = _history(repository, f"- [ ] Regression: {bad}")
    _write_py_report(repository, CALC, ["test_tax"])
    failed, out, _ = _checked(repository, base, [_python_group()], capsys)
    extra: list[str] = (
        []
        if TAX in bad
        else [
            (
                f"  plan fault: {PLAN}: Acceptance + steps line needs a `path::test name` "
                f"reference, a requirement ID or N/A — reason: Regression: {bad}"
            )
        ]
    )
    count = len(extra) + 2
    assert failed
    assert out == [
        f"FAIL {proof}",
        FAILED,
        f"{BLOCK} ({count}):",
        *extra,
        f"  plan fault: {FORM}",
        f"  regression proof failed: {proof}",
        f"Hard Eng: verification failed; {count} failures that are not gates are listed above; {BLOCKED}",
    ]


@pytest.mark.parametrize(
    ("second", "correct"),
    [(False, False), (True, True), (True, False)],
    ids=["one-pin", "two-pins", "two-pins-and-proof"],
)
def test_a_cached_push_keeps_the_good_row_when_full_history_fails(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    second: bool,
    correct: bool,
) -> None:
    bad = "- [ ] Pin: N/A — no file"
    base, proof = _history(repository, bad, correct=correct)
    names = [PLAN]
    if second:
        names.append("features/z/PLAN.md")
        write(repository, names[-1], plan().replace(ROW, bad))
    _write_py_report(repository, CALC, ["test_tax"])
    commit(repository, "head result")
    with monkeypatch.context() as push:
        push.setenv("HARD_ENG_PUSH_REF", "refs/heads/fix/tax")
        change_size.judged_stage(repository, base, "Ready", quick=False)
    failed, out, _ = _checked(repository, base, [_python_group()], capsys)
    pins = [
        f"{name}: a Pin row needs an acceptance row that starts `- [ ] Pin:` and "
        "names, each in backticks, the test as `<test path>::<test>` and each file "
        "that the refactor changes"
        for name in names
    ]
    count = len(pins) + int(not correct)
    result = (
        ["Hard Eng: regression proofs: 1 proved, 0 failed, 0 owed."]
        if correct
        else [f"FAIL {proof}", FAILED]
    )
    assert failed
    assert out == [
        *(f"FAIL {pin}" for pin in pins),
        *result,
        f"{BLOCK} ({count}):",
        *(
            f"  regression proof failed: {problem}"
            for problem in (pins if correct else [*pins, proof])
        ),
        f"Hard Eng: verification failed; {count} failures that are not gates are listed above; {BLOCKED}",
    ]


@pytest.mark.parametrize("missing", ["status", "risks-and-logic"])
def test_each_invalid_plan_prints_its_fault_once(
    repository: Path, capsys: pytest.CaptureFixture[str], missing: str
) -> None:
    other = "features/a/PLAN.md"
    extra = "" if missing == "status" else "- [ ] Logic: missing test"
    base, _ = _history(repository, extra, correct=True)
    if missing == "status":
        write(repository, other, plan().replace("Status: Ready", ""))
        faults = [f"{other}: plan needs one 'Status:' field, found 0"]
        summary = "1 failure that is not a gate is listed above"
    else:
        write(repository, other, plan().replace("## Risks + recovery", ""))
        faults = [
            f"{other}: plan needs one filled '## Risks + recovery' section",
            (
                f"{PLAN}: Acceptance + steps line needs a `path::test name` "
                "reference, a requirement ID or N/A — reason: Logic: missing test"
            ),
        ]
        summary = TWO
    commit(repository, "another invalid plan")
    _write_py_report(repository, CALC, ["test_tax"])
    failed, out, _ = _checked(repository, base, [_python_group()], capsys)
    assert failed
    assert out == [
        "Hard Eng: regression proofs: 1 proved, 0 failed, 0 owed.",
        f"{BLOCK} ({len(faults)}):",
        *(f"  plan fault: {fault}" for fault in faults),
        f"Hard Eng: verification failed; {summary}; {BLOCKED}",
    ]


def test_an_old_fix_plan_keeps_the_new_proof(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    old = "features/old/PLAN.md"
    content = fix_plan("").replace("## ux_reference", "")
    write(repository, old, content)
    write(
        repository,
        "tests/test_app.py",
        "def test_works(): pass\ndef test_kept(): pass\n",
    )
    with monkeypatch.context() as dated:
        for field in ("GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"):
            dated.setenv(field, "2001-01-01T00:00:00Z")
        commit(repository, "old fix plan")
    write(repository, ".hooks/plan_order.py", 'FORM = "- [ ] Regression:"\n')
    commit(repository, "install regression rule")
    base, _ = _history(repository, correct=True)
    write(repository, old, content.replace("test_works", "test_kept"))
    commit(repository, "repair old test reference")
    _write_py_report(repository, CALC, ["test_tax"])
    failed, out, _ = _checked(repository, base, [_python_group()], capsys)
    assert "Hard Eng: regression proofs: 1 proved, 0 failed, 0 owed." in out
    assert failed
    assert out[-3:-1] == [
        f"{BLOCK} (1):",
        f"  plan fault: {old}: plan needs one filled '## ux_reference' section",
    ]


def test_a_failed_lock_keeps_independent_proofs(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    base, proof = _history(repository)
    other = "lib/child/tests/test_more.py"
    path = repository / PLAN
    row = f"- [ ] Regression: `{other}::test_more` fixes `lib/value.py`"
    path.write_text(path.read_text().replace("## Baseline", f"{row}\n## Baseline"))
    commit(repository, "second row")
    write(repository, other, "def test_more(): assert True\n")
    commit(repository, "second test")
    write(repository, "lib/value.py", "value = 2\n")
    commit(repository, "second fix")
    write(
        repository,
        "lib/pyproject.toml",
        '[tool.uv.workspace]\nmembers = ["*"]\nexclude = ["spare"]\n',
    )
    lock: Gate = {"name": "locked", "role": "lockfiles", "command": ["uv", "sync"]}
    groups: list[Group] = [
        {"path": "lib", "checks": [lock]},
        _python_group("lib/child"),
        _python_group("lib/spare"),
        _python_group(),
    ]
    monkeypatch.setattr(process_group, "INSTALLS", {})
    ran: list[str] = []

    def run(group: Group, gate: Gate) -> bool:
        ran.append(f"{group['path']}/{gate['name']}")
        if gate is lock:
            process_group.note_install(
                process_group.install_key(group), "lockfiles", True
            )
            return True
        if group["path"] == ".":
            _write_py_report(repository, CALC, ["test_tax"])
        return False

    checks = [(g, gate) for g in groups for gate in g["checks"]]
    write(repository, "lib/uv.lock", "")
    with project_files.keeping("references"):
        gate_config.validate_package_services(
            repository,
            groups[1],
            {(repository / "lib", "python"): groups[0]},
            {},
            {"vulnerabilities", "freshness", "security"},
        )
        assert (
            gate_schedule.run_checks(checks, run, groups, report_root=repository)
            is None
        )
        failed, out, _ = _checked(repository, base, groups, capsys, ["lib/locked"])
    assert failed
    assert out == [
        f"FAIL {proof}",
        (
            "Hard Eng: regression proof owed: a lockfile gate failed in this check; "
            f"a check in which it passes proves it: `{other}::test_more`."
        ),
        "Hard Eng: regression proofs: 0 proved, 1 failed, 1 owed.",
        f"{BLOCK} (2):",
        "  gate failed: lib/locked",
        f"  regression proof failed: {proof}",
        (
            "Hard Eng: verification failed in lib/locked; 1 failure that is not a gate "
            f"is listed above; {BLOCKED}"
        ),
    ]
    assert sorted(ran) == ["./tests", "lib/locked", "lib/spare/tests"]


@pytest.mark.parametrize(
    ("folder", "broken"),
    [("api", "javascript"), (".", "javascript"), (".", "python")],
    ids=["nested-service", "bun-fails", "uv-fails"],
)
def test_only_the_failed_install_owes_its_proof(
    runner: ModuleType,
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    folder: str,
    broken: str,
) -> None:
    js, _ = _bun_group(".")
    py = _python_group(folder)
    groups = [js, py]
    for group, command in zip(
        groups, [["bun", "install"], ["uv", "sync"]], strict=True
    ):
        group["depends_on"] = []
        group["checks"].insert(
            0, {"role": "lockfiles", "name": "lockfile", "command": command}
        )
    write(
        repository,
        "hard-eng.gates.json",
        json.dumps({"packages": groups, "shared": []}),
    )
    write(repository, "bun.lock", "")
    write(repository, f"{folder}/uv.lock", "")
    ts = "tests/tax.test.ts"
    python = (Path(folder) / CALC).as_posix()
    write(repository, ts, 'test("test_tax", () => {});\n')
    write(repository, python, "def test_tax(): assert True\n")
    fix = commit(repository, "fix")
    monkeypatch.setattr(runner, "ROOT", repository)
    monkeypatch.setattr(process_group, "INSTALLS", {})
    monkeypatch.setattr(proof_owner, "INSTALLS", process_group.INSTALLS)
    ran: list[str] = []

    def run(group: Group, gate: Gate, *_args: object) -> bool:
        language = group["language"]
        if gate["role"] == "lockfiles":
            return language == broken
        ran.append(language)
        if language == "python":
            _write_py_report(repository, python, ["test_tax"], pkg=folder)
        else:
            write(
                repository,
                "bun.xml",
                f'<testsuite file="{ts}"><testcase name="test_tax" file="{ts}"/></testsuite>',
            )
        return False

    monkeypatch.setattr(runner, "run_limited_gate", run)
    paths = {"javascript": ts, "python": python}
    good = "python" if broken == "javascript" else "javascript"
    with project_files.keeping("references"):
        assert runner.run_gates(groups, 30, None) is None
        assert ran == [good]
        key = ("regression_targets", str(repository), fix)
        project_files.KEPT["references"][key] = [
            RegressionCandidate(path, "test_tax", "test_tax", frozenset({"value"}), fix)
            for path in paths.values()
        ]
        capsys.readouterr()
        with patch.object(regression_red, "_run_group", return_value=[]) as replay:
            proof_owner.check_regressions(
                repository, fix, groups, runner.FAILED_GATES, None
            )
        assert capsys.readouterr().out.splitlines() == [
            (
                "Hard Eng: regression proof owed: a lockfile gate failed in this check; "
                f"a check in which it passes proves it: `{paths[broken]}::test_tax`."
            ),
            "Hard Eng: regression proofs: 1 proved, 0 failed, 1 owed.",
        ]
        assert [item.path for item in replay.call_args.args[2]] == [paths[good]]


def test_adopt_stops_at_the_failed_install(
    runner: ModuleType,
    repository: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    def gate(role: str, code: str) -> Gate:
        return {"name": role, "role": role, "command": [sys.executable, "-c", code]}

    lock = gate("lockfiles", "raise SystemExit(1)")
    generate = gate("generated", "print('generate')")
    suite = gate("tests", "print('suite')")
    suite["report"] = {"type": "python-tests", "tests": "j.xml", "coverage": "c.json"}
    groups: list[Group] = [
        {"path": "a", "checks": [lock], "depends_on": []},
        {**test_shards.pytest_group("b", [generate, suite]), "depends_on": []},
    ]
    (repository / "a").mkdir()
    write(repository, "b/lib.py", "value = 1\n")
    write(
        repository,
        "hard-eng.gates.json",
        json.dumps({"packages": groups, "shared": []}),
    )
    commit(repository, "two packages")
    monkeypatch.setattr(runner, "ROOT", repository)
    monkeypatch.setattr(runner, "provision_tools", _nothing)
    monkeypatch.setattr(gate_config, "load_groups", test_shards.serve(groups))
    monkeypatch.setattr(process_group, "INSTALLS", {})
    with patch.object(subprocess, "Popen", wraps=subprocess.Popen) as starts:
        assert runner.adopt() == 1
    commands = [call.args[0] for call in starts.call_args_list]
    gates = [g["command"] for g in (lock, generate, suite)]
    assert [cmd[-1] for cmd in commands if cmd in gates] == ["raise SystemExit(1)"]
    assert (
        "Dependency setup failed; remaining checks were not run."
        in capsys.readouterr().out.splitlines()
    )


@pytest.mark.parametrize(("ci", "expected_starts"), [(False, 11), (True, 12)])
def test_a_clean_run_keeps_its_output_and_starts(
    repository: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    ci: bool,
    expected_starts: int,
) -> None:
    if ci:
        monkeypatch.setenv("CI", "true")
    else:
        monkeypatch.delenv("CI", raising=False)
    base, _ = _history(repository, correct=True)
    _write_py_report(repository, CALC, ["test_tax"])
    failed, out, starts = _checked(repository, base, [_python_group()], capsys)
    assert not failed
    assert out == [
        "Hard Eng: regression proofs: 1 proved, 0 failed, 0 owed.",
        "Hard Eng: planning checks passed — ready for build within the authorized scope.",
    ]
    assert starts == expected_starts
