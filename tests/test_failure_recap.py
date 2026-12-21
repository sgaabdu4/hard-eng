"""A failed check ends with one block that lists every failure of the run (#1634)."""

import inspect
import json
import sys
from collections.abc import Sequence
from pathlib import Path
from types import ModuleType

import change_size
import debt
import gate_config
import plans
import process_group
import pytest
import test_shards
from conftest import commit, git
from gate_config import DEBT_FILE
from test_debt_layouts import APPLE, update_project
from test_plan_e2e import E2E_ROW, MISSING, _plans_in_one_change
from test_regression_red import _python_group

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
