"""The join of the shards leaves the rules out only with a proof from the job of `--shard rest`."""

from pathlib import Path
from types import ModuleType
from typing import cast

import gate_config
import pytest
from conftest import commit, configure, gate, git
from test_e2e_writes import JOURNEY
from test_shards import provisioned_nothing, serve

FINDING = "a rule finding"
TODO = "new.py:1 holds a TODO marker"
STAGING = "a deferred service run"
PROOF = "coverage/shards/rest/judged.txt"
SUITE = "e2e:\n  script:\n    - npx playwright test\n"
DRIFT = {
    ".mcp.json": '{"mcpServers": {"docs": {"url": "https://one.example/mcp"}}}\n',
    ".codex/config.toml": '[mcp_servers.docs]\nurl = "https://two.example/mcp"\n',
}


def leave_proof(root: Path, content: str | bytes) -> None:
    path = root / PROOF
    path.parent.mkdir(parents=True)
    path.write_bytes(content.encode() if isinstance(content, str) else content)


def change(root: Path, fault: str) -> str:
    """A base commit and a commit on it that holds the fault; the base is returned."""
    configure(root, [])
    git(root, "config", "user.name", "Fixture")
    git(root, "config", "user.email", "fixture@example.invalid")
    (root / ".gitignore").write_text("coverage/\n__pycache__/\n")
    base = commit(root, "base")
    text = "value = 1  # TODO later\n" if fault == TODO else "value = 1\n"
    (root / "new.py").write_text(text)
    commit(root, "change")
    return base


def only_rules(runner: ModuleType, monkeypatch: pytest.MonkeyPatch, fault: str) -> None:
    import plan_runs

    def refused(_root: Path, _changed: set[str]) -> None:
        raise ValueError(STAGING)

    monkeypatch.setattr(gate_config, "load_groups", serve([]))
    monkeypatch.setattr(runner, "provision_tools", provisioned_nothing)
    monkeypatch.setattr(runner, "judge_settings", provisioned_nothing)
    if fault == STAGING:
        monkeypatch.setattr(plan_runs, "staging_skip_check", refused)


def found(
    runner: ModuleType,
    capsys: pytest.CaptureFixture[str],
    base: str,
    shard: str | None,
    fault: str,
) -> bool:
    """Whether the check judged the planted fault: it failed and named it."""
    capsys.readouterr()
    try:
        result = runner.check(base=base, shard=shard)
    except ValueError as error:
        assert str(error) == fault
        return True
    shown = fault in capsys.readouterr().err
    assert result == int(shown)
    return shown


@pytest.mark.parametrize(
    ("shard", "host", "judged"),
    [
        (None, "", True),
        (None, "GITHUB_ACTIONS", True),
        (None, "GITLAB_CI", True),
        ("rest", "", True),
        ("rest", "GITHUB_ACTIONS", True),
        ("rest", "GITLAB_CI", True),
        ("1", "", False),
        ("1", "GITHUB_ACTIONS", False),
        ("1", "GITLAB_CI", False),
        ("merge", "", True),
        ("merge", "GITHUB_ACTIONS", False),
        ("merge", "GITLAB_CI", False),
    ],
)
def test_only_the_rest_job_judges_the_rules_in_ci(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    shard: str | None,
    host: str,
    judged: bool,
) -> None:
    import debt

    def finding(*_arguments: object) -> tuple[set[str], list[str]]:
        return set(), [FINDING]

    base = change(runner.ROOT, "")
    leave_proof(runner.ROOT, f"{git(runner.ROOT, 'rev-parse', 'HEAD')} {base}\n")
    only_rules(runner, monkeypatch, "")
    monkeypatch.setattr(debt, "checked_rules", finding)
    if host:
        monkeypatch.setenv(host, "true")
    result = runner.check(base=base, verify_plan=False, shard=shard)
    assert (result, FINDING in capsys.readouterr().err) == (int(judged), judged)


def test_the_join_in_ci_still_judges_the_records_of_the_plans(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    import plans

    def refused(_root: Path, _base: str | None) -> None:
        raise ValueError("a record problem")

    configure(runner.ROOT, [])
    monkeypatch.setattr(gate_config, "load_groups", serve([]))
    monkeypatch.setattr(plans, "validate_records", refused)
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    with pytest.raises(ValueError, match="a record problem"):
        runner.check(base="0" * 40, verify_plan=False, shard="merge")


PROOFS = {
    "this commit": "{head} {base}\n",
    "none": None,
    "another commit": "{base} {base}\n",
    "another base": "{head} {head}\n",
    "no base": "{head}\n",
    "empty": "",
    "part of the line": "{head} ",
    "not text": b"\xff\xfe\x00",
}


@pytest.mark.parametrize("fault", [TODO, STAGING], ids=["rule", "plan"])
@pytest.mark.parametrize("host", ["", "GITHUB_ACTIONS", "GITLAB_CI"])
@pytest.mark.parametrize("proof", PROOFS)
def test_the_join_leaves_the_rules_out_only_with_a_proof_of_this_commit(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    proof: str,
    host: str,
    fault: str,
) -> None:
    base = change(runner.ROOT, fault)
    content = PROOFS[proof]
    if isinstance(content, str):
        head = git(runner.ROOT, "rev-parse", "HEAD")
        content = content.format(head=head, base=base)
    if content is not None:
        leave_proof(runner.ROOT, content)
    only_rules(runner, monkeypatch, fault)
    if host:
        monkeypatch.setenv(host, "true")
    left_out = proof == "this commit" and host != ""
    assert found(runner, capsys, base, "merge", fault) is not left_out


def test_a_proof_does_not_cover_a_change_that_is_not_committed(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    base = change(runner.ROOT, "")
    leave_proof(runner.ROOT, f"{git(runner.ROOT, 'rev-parse', 'HEAD')} {base}\n")
    (runner.ROOT / "new.py").write_text("value = 1  # TODO later\n")
    only_rules(runner, monkeypatch, TODO)
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    assert found(runner, capsys, base, "merge", TODO)


def test_a_base_that_can_move_between_two_jobs_gets_no_proof(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    git(runner.ROOT, "branch", "start", change(runner.ROOT, ""))
    only_rules(runner, monkeypatch, "")
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    assert runner.check(base="start", shard="rest") == 0
    assert not (runner.ROOT / PROOF).exists()
    (runner.ROOT / "new.py").write_text("value = 1  # TODO later\n")
    head = commit(runner.ROOT, "fault")
    leave_proof(runner.ROOT, f"{head} start\n")
    assert found(runner, capsys, "start", "merge", TODO)


@pytest.mark.parametrize("fault", [TODO, STAGING], ids=["rule", "plan"])
@pytest.mark.parametrize("host", ["GITHUB_ACTIONS", "GITLAB_CI"])
def test_a_failed_rest_job_leaves_no_proof_and_the_join_fails_too(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    host: str,
    fault: str,
) -> None:
    base = change(runner.ROOT, fault)
    only_rules(runner, monkeypatch, fault)
    monkeypatch.setenv(host, "true")
    assert found(runner, capsys, base, "rest", fault)
    assert not (runner.ROOT / PROOF).exists()
    assert found(runner, capsys, base, "merge", fault)


def test_a_passed_rest_job_leaves_the_proof_that_the_join_reads(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    import debt

    base = change(runner.ROOT, "")
    only_rules(runner, monkeypatch, "")
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    assert runner.check(base=base, shard="rest") == 0
    head = git(runner.ROOT, "rev-parse", "HEAD")
    assert (runner.ROOT / PROOF).read_text() == f"{head} {base}\n"

    def judged_again(*_arguments: object) -> None:
        raise AssertionError("the join judged the rules again")

    monkeypatch.setattr(debt, "checked_rules", judged_again)
    monkeypatch.setattr(runner, "changed_file_rules", judged_again)
    assert runner.check(base=base, shard="merge") == 0


@pytest.mark.parametrize(
    ("host", "shard", "options"),
    [
        ("GITHUB_ACTIONS", None, {}),
        ("GITHUB_ACTIONS", "1", {}),
        ("GITHUB_ACTIONS", "merge", {}),
        ("GITHUB_ACTIONS", "rest", {"quick": True}),
        ("GITHUB_ACTIONS", "rest", {"verify_plan": False}),
        ("GITHUB_ACTIONS", "rest", {"failing": True}),
        ("GITHUB_ACTIONS", "rest", {"changed": True}),
        ("", "rest", {}),
    ],
    ids=[
        "no shard",
        "part",
        "join",
        "quick",
        "no plans",
        "failed gate",
        "open change",
        "local rest",
    ],
)
def test_no_other_check_leaves_the_proof(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    host: str,
    shard: str | None,
    options: dict[str, bool],
) -> None:
    options = dict(options)
    base = change(runner.ROOT, "")
    only_rules(runner, monkeypatch, "")
    monkeypatch.delenv("CI", raising=False)
    if host:
        monkeypatch.setenv(host, "true")
    failing = options.pop("failing", False)
    if failing:
        checks = [gate("broken", "raise SystemExit(1)")]
        broken = cast(gate_config.Group, {"path": ".", "checks": checks})
        monkeypatch.setattr(gate_config, "load_groups", serve([broken]))
    if options.pop("changed", False):
        (runner.ROOT / "new.py").write_text("value = 2\n")
    result = runner.check(base=base, shard=shard, **options)
    assert result == int(failing)
    assert not (runner.ROOT / PROOF).exists()


def test_a_local_rest_check_leaves_no_proof_and_does_no_work_for_one(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    tmp_path_factory: pytest.TempPathFactory,
) -> None:
    base = change(runner.ROOT, "")
    (runner.ROOT / ".gitignore").write_text("__pycache__/\n")
    commit(runner.ROOT, "coverage is not ignored")
    only_rules(runner, monkeypatch, "")
    monkeypatch.delenv("CI", raising=False)
    trace = tmp_path_factory.mktemp("trace") / "git.txt"

    def status_starts() -> int:
        trace.write_text("")
        with monkeypatch.context() as traced:
            traced.setenv("GIT_TRACE", str(trace))
            assert runner.check(base=base, shard="rest") == 0
        return trace.read_text().count("built-in: git status")

    with monkeypatch.context() as unmarked:
        unmarked.setattr(runner, "mark_part", provisioned_nothing)
        status_starts()
        expected = status_starts()
    assert (status_starts(), expected > 0) == (expected, True)
    assert not (runner.ROOT / PROOF).exists()
    assert git(runner.ROOT, "status", "--short") == ""


@pytest.mark.parametrize(
    ("files", "fault"),
    [
        (DRIFT, "docs"),
        (
            {"e2e/orders.spec.ts": JOURNEY, ".gitlab-ci.yml": SUITE},
            "e2e/orders.spec.ts:5",
        ),
    ],
    ids=["settings", "test write"],
)
def test_a_join_after_a_local_rest_check_judges_the_files_that_it_left_out(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    files: dict[str, str],
    fault: str,
) -> None:
    for name, text in files.items():
        (runner.ROOT / name).parent.mkdir(parents=True, exist_ok=True)
        (runner.ROOT / name).write_text(text)
    base = change(runner.ROOT, "")
    only_rules(runner, monkeypatch, "")
    monkeypatch.delenv("CI", raising=False)
    assert runner.check(base=base, shard="rest") == 0
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    assert found(runner, capsys, base, "merge", fault)


@pytest.mark.parametrize("fault", [TODO, STAGING], ids=["rule", "plan"])
@pytest.mark.parametrize(
    ("shard", "judged"), [(None, True), ("rest", True), ("1", False), ("merge", True)]
)
def test_each_check_but_a_part_judges_both_rule_steps(
    runner: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    shard: str | None,
    judged: bool,
    fault: str,
) -> None:
    base = change(runner.ROOT, fault)
    only_rules(runner, monkeypatch, fault)
    assert found(runner, capsys, base, shard, fault) is judged
