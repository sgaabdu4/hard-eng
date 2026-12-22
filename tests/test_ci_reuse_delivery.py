"""A commit that only moves the delivery lines of one plan reuses the passed checks of the head before it."""

import json
import os
import subprocess
import sys
from collections.abc import Callable
from dataclasses import dataclass
from functools import partial
from pathlib import Path
from types import ModuleType
from typing import cast
from unittest.mock import Mock

import gate_config
import plans
import pytest
import shipping
from ci_usage import reused_pull_request
from conftest import SOURCE, commit, copy_product_docs, gate
from test_ci_usage import _checked_base, _release_pr, pull_request_ci
from test_push_check import FILES_SCAN, HISTORY_SCAN, a_secret
from test_shipping import MergedPush, _check, _fixture, _merged_push, _native

RETRY = "Running the checks again; "
TEMPLATE = ".agents/templates/PLAN.md"


@dataclass
class PromotedPR:
    root: Path
    base: str
    before: str
    after: str
    event: dict[str, object]
    event_path: Path
    runs: list[dict[str, object]]
    calls: list[str]

    def reused(self) -> str | None:
        self.event_path.write_text(json.dumps(self.event))
        return reused_pull_request(self.root, self.base)


def _promote(root: Path) -> None:
    plan = root / "PLAN.md"
    plan.write_text(
        plan.read_text()
        .replace("Delivery target: PR", "Delivery target: Merge")
        .replace("Authority: PR only.", "Authority: merge it.")
    )


def _promote_and_change_source(root: Path) -> None:
    _promote(root)
    (root / "source.txt").write_text("changed in the promotion\n")


def _promote_and_reword(root: Path) -> None:
    _promote(root)
    plan = root / "PLAN.md"
    plan.write_text(plan.read_text().replace("Verify fixture", "Check fixture"))


def _promote_two_plans(root: Path) -> None:
    _promote(root)
    (root / "features/other").mkdir(parents=True)
    (root / "features/other/PLAN.md").write_text("Delivery target: Merge\n")


def _promote_under_agents(root: Path) -> None:
    template = root / TEMPLATE
    template.write_text(template.read_text().replace("PR", "Merge"))


def _promote_and_add_a_hidden_pin(root: Path) -> None:
    _promote(root)
    pinned = root / "vendor/lib"
    pinned.mkdir(parents=True)
    _native(pinned, "init", "-q")
    _native(
        pinned,
        "-c",
        "user.name=Pin",
        "-c",
        "user.email=pin@example.invalid",
        "commit",
        "-q",
        "--allow-empty",
        "-m",
        "Pin",
    )
    _native(root, "config", "diff.ignoreSubmodules", "all")


def _second_target(root: Path) -> None:
    plan = root / "PLAN.md"
    plan.write_text(plan.read_text() + "Delivery target: Merge\n")


def _deploy_without_delivery_checks(root: Path) -> None:
    plan = root / "PLAN.md"
    plan.write_text(
        plan.read_text().replace("Delivery target: PR", "Delivery target: Deploy")
    )


def _promoted_pr(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    *,
    edit: Callable[[Path], None] = _promote,
    side_parent: bool = False,
    base_moves: bool = False,
    merged: bool = True,
    read_by_a_package: bool = False,
) -> PromotedPR:
    tmp_path.mkdir(exist_ok=True)
    root = _fixture(tmp_path).root
    plan = root / "PLAN.md"
    plan.write_text(
        plan.read_text().replace(
            "Handoff: Approval\n", "Handoff: Approval\nAuthority: PR only.\n"
        )
    )
    (root / TEMPLATE).parent.mkdir(parents=True)
    (root / TEMPLATE).write_text("Delivery target: PR\n")
    if read_by_a_package:
        gates = root / "hard-eng.gates.json"
        config = json.loads(gates.read_text())
        config["packages"] = [{"path": "app", "impact_inputs": ["PLAN.md"]}]
        gates.write_text(json.dumps(config))
    _native(root, "add", "--all")
    _native(root, "commit", "-qm", "Record the authority")
    _native(root, "branch", "-f", "main", "HEAD")
    (root / "source.txt").write_text("changed\n")
    _native(root, "commit", "-qam", "Change the source")
    before = _native(root, "rev-parse", "HEAD")
    if side_parent:
        _native(root, "switch", "-qc", "side", "main")
        _native(root, "commit", "-q", "--allow-empty", "-m", "Side")
        _native(root, "switch", "-q", "feature/shipping")
    edit(root)
    _native(root, "add", "--all")
    _native(root, "commit", "-qm", "Promote the delivery target")
    if side_parent:
        _native(root, "merge", "-q", "--no-ff", "-m", "Join the side", "side")
    after = _native(root, "rev-parse", "HEAD")
    if base_moves:
        _native(root, "switch", "-q", "main")
        (root / "later.txt").write_text("later\n")
        _native(root, "add", "--all")
        _native(root, "commit", "-qm", "Land another change")
    base = _native(root, "rev-parse", "main")
    _native(root, "switch", "-q", "--detach", "main" if merged else after)
    if merged:
        _native(root, "merge", "-q", "--no-ff", "-m", "Merge the PR", after)
    repository = {"full_name": "acme/widget"}
    event: dict[str, object] = {
        "action": "synchronize",
        "before": before,
        "after": after,
        "pull_request": {
            "head": {"ref": "feature/shipping", "sha": after, "repo": repository},
            "base": {"ref": "main", "sha": base, "repo": repository},
        },
    }
    runs = [_check(before)]
    calls: list[str] = []
    event_path = pull_request_ci(monkeypatch, tmp_path, before, runs, calls)
    monkeypatch.setenv("GITHUB_REF", "refs/pull/7/merge")
    return PromotedPR(root, base, before, after, event, event_path, runs, calls)


def test_a_delivery_line_commit_reuses_the_passed_parent(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    pr = _promoted_pr(tmp_path, monkeypatch)
    assert pr.reused() == pr.before
    assert pr.calls == [
        f"repos/acme/widget/commits/{pr.before}/check-runs?per_page=100&filter=all"
    ]
    assert capsys.readouterr().out.startswith("Only the Delivery target and Authority")
    runner.__dict__["ROOT"] = pr.root
    assert runner.proven_elsewhere(pr.base)
    printed = capsys.readouterr().out
    assert f"Commit {pr.before} passed the required checks" in printed
    assert "exact tree" not in printed


def _event_action(pr: PromotedPR) -> None:
    pr.event["action"] = "opened"


def _event_before(pr: PromotedPR) -> None:
    pr.event["before"] = pr.base


def _event_head(pr: PromotedPR) -> None:
    pr.event["pull_request"] = {
        "head": {"sha": pr.before, "repo": {"full_name": "acme/widget"}},
        "base": {"ref": "main", "repo": {"full_name": "acme/widget"}},
    }


def _event_fork(pr: PromotedPR) -> None:
    pr.event["pull_request"] = {
        "head": {"sha": pr.after, "repo": {"full_name": "someone/widget"}},
        "base": {"ref": "main", "repo": {"full_name": "acme/widget"}},
    }


def _parent_failed(pr: PromotedPR) -> None:
    pr.runs[:] = [_check(pr.before, conclusion="failure")]


def _parent_missing(pr: PromotedPR) -> None:
    pr.runs[:] = []


def _parent_running(pr: PromotedPR) -> None:
    pr.runs[:] = [_check(pr.before, status="in_progress", conclusion=None)]


def _nothing(_pr: PromotedPR) -> None:
    return None


BEFORE_THE_DIFF = (0, True)
AFTER_THE_DIFF = (0, False)
AT_THE_CHECKS = (1, False)


@pytest.mark.parametrize(
    ("build", "break_event", "expected"),
    [
        pytest.param(
            _promoted_pr, _event_action, BEFORE_THE_DIFF, id="not-a-synchronize"
        ),
        pytest.param(
            _promoted_pr, _event_before, BEFORE_THE_DIFF, id="before-is-not-the-parent"
        ),
        pytest.param(
            _promoted_pr, _event_head, BEFORE_THE_DIFF, id="head-is-not-after"
        ),
        pytest.param(_promoted_pr, _event_fork, BEFORE_THE_DIFF, id="head-from-a-fork"),
        pytest.param(
            partial(_promoted_pr, side_parent=True),
            _nothing,
            BEFORE_THE_DIFF,
            id="a-second-parent",
        ),
        pytest.param(
            partial(_promoted_pr, edit=_promote_and_change_source),
            _nothing,
            BEFORE_THE_DIFF,
            id="a-code-file-changes-too",
        ),
        pytest.param(
            partial(_promoted_pr, edit=_promote_and_reword),
            _nothing,
            BEFORE_THE_DIFF,
            id="another-plan-line-changes",
        ),
        pytest.param(
            partial(_promoted_pr, edit=_promote_two_plans),
            _nothing,
            BEFORE_THE_DIFF,
            id="two-plans",
        ),
        pytest.param(
            partial(_promoted_pr, edit=_promote_under_agents),
            _nothing,
            BEFORE_THE_DIFF,
            id="a-file-under-agents",
        ),
        pytest.param(
            partial(_promoted_pr, edit=_promote_and_add_a_hidden_pin),
            _nothing,
            BEFORE_THE_DIFF,
            id="a-submodule-pin-the-diff-config-hides",
        ),
        pytest.param(
            partial(_promoted_pr, read_by_a_package=True),
            _nothing,
            BEFORE_THE_DIFF,
            id="a-package-reads-the-plan",
        ),
        pytest.param(
            partial(_promoted_pr, base_moves=True),
            _nothing,
            AFTER_THE_DIFF,
            id="base-not-in-before",
        ),
        pytest.param(
            partial(_promoted_pr, merged=False),
            _nothing,
            AFTER_THE_DIFF,
            id="head-is-not-a-merge",
        ),
        pytest.param(
            _promoted_pr, _parent_failed, AT_THE_CHECKS, id="parent-run-failed"
        ),
        pytest.param(
            _promoted_pr, _parent_missing, AT_THE_CHECKS, id="parent-run-missing"
        ),
        pytest.param(
            _promoted_pr, _parent_running, AT_THE_CHECKS, id="parent-run-pending"
        ),
    ],
)
def test_any_other_change_runs_the_checks_again(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    build: Callable[[Path, pytest.MonkeyPatch], PromotedPR],
    break_event: Callable[[PromotedPR], None],
    expected: tuple[int, bool],
) -> None:
    pr = build(tmp_path, monkeypatch)
    break_event(pr)
    assert pr.reused() is None
    calls, silent = expected
    assert len(pr.calls) == calls
    printed = capsys.readouterr().out
    assert (printed == "") is silent
    assert printed.startswith(RETRY) is not silent


@pytest.mark.parametrize(
    ("edit", "problem"),
    [
        pytest.param(_second_target, "one Delivery target", id="second-target-line"),
        pytest.param(
            _deploy_without_delivery_checks,
            "Deploy target requires configured delivery checks",
            id="deploy-without-delivery-checks",
        ),
    ],
)
def test_a_reused_promotion_still_runs_the_plan_check(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    edit: Callable[[Path], None],
    problem: str,
) -> None:
    pr = _promoted_pr(tmp_path, monkeypatch, edit=edit)
    assert pr.reused() is None
    assert pr.calls == []
    printed = capsys.readouterr().out
    assert printed.startswith(RETRY)
    assert problem in printed
    with pytest.raises(ValueError, match=problem):
        plans.plan_stage(pr.root, pr.root / "PLAN.md", {"PLAN.md"}, pr.base)


def test_the_reuse_runs_before_the_tools_are_installed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    pr = _promoted_pr(tmp_path, monkeypatch)
    pr.event_path.write_text(json.dumps(pr.event))
    answer = json.dumps([{"total_count": 1, "check_runs": pr.runs}])
    tools = tmp_path / "bin"
    tools.mkdir()
    gh = tools / "gh"
    gh.write_text(f"#!/bin/sh\ncat <<'EOF'\n{answer}\nEOF\n")
    gh.chmod(0o755)
    script = (
        "import sys; sys.modules['yaml'] = None; "
        f"sys.path.insert(0, {str(SOURCE / '.hooks')!r}); "
        "from pathlib import Path; from ci_usage import reused_pull_request; "
        f"print(reused_pull_request(Path.cwd(), {pr.base!r}))"
    )
    done = subprocess.run(
        [sys.executable, "-c", script],
        cwd=pr.root,
        capture_output=True,
        text=True,
        check=False,
        env=os.environ | {"PATH": f"{tools}{os.pathsep}{os.environ['PATH']}"},
    )
    assert done.stdout.splitlines()[-1] == pr.before, done.stderr


def _release_commits(root: Path, case: str) -> tuple[str, str, str]:
    config = root / "hard-eng.gates.json"
    data = json.loads(config.read_text())
    data["shared"] = [FILES_SCAN, HISTORY_SCAN]
    if case == "docs":
        copy_product_docs(root)
        (root / "README.md").write_text("earlier")
        data["shared"] = [gate("normal", "print('ran the normal gate')")]
    config.write_text(json.dumps(data))
    (root / ".claude").mkdir()
    (root / ".claude/settings.json").write_text('{"attribution":{"commit":""}}')
    base = commit(root, "Set checks")
    _native(root, "update-ref", "refs/remotes/origin/main", base)
    if case in {"behind", "red"}:
        _native(root, "switch", "-qc", "topic")
    marker = root / ("source.txt" if case == "docs" else "change.txt")
    marker.write_text(a_secret() if case == "secret" else "change")
    message = "Claude-Session: 123" if case == "message" else "First change"
    first = commit(root, message)
    if case in {"behind", "red"}:
        _native(root, "switch", "-q", "-")
        if case == "behind":
            (root / "earlier.txt").write_text("earlier")
            commit(root, "Advance the base")
        _native(root, "merge", "-q", "--no-ff", "-m", "Merge topic", first)
        first = _native(root, "rev-parse", "HEAD")
    if case in {"clean", "secret", "message"}:
        marker.unlink()
    elif case in {"docs", "unrelated", "failure", "cancelled", "behind", "red"}:
        name = "README.md" if case == "docs" else "other.txt"
        (root / name).write_text("next")
        _native(root, "add", name)
    _native(root, "add", "-u")
    _native(root, "commit", "--allow-empty", "-qm", "Next change")
    return base, first, _native(root, "rev-parse", "HEAD")


def _push_host(
    monkeypatch: pytest.MonkeyPatch,
    head: str,
    runs: list[dict[str, object]],
    suites: dict[int, tuple[str, str]],
) -> None:
    def github(_root: Path, *args: str) -> str:
        endpoint = args[-1]
        if endpoint.endswith(f"/commits/{head}/check-runs?per_page=100&filter=all"):
            return json.dumps([{"total_count": 1, "check_runs": [_check(head)]}])
        if "/check-suites/" in endpoint:
            after, prior = suites[int(endpoint.rsplit("/", 1)[1])]
            return json.dumps({"after": after, "before": prior, "head_branch": "main"})
        if endpoint.endswith("&event=push&per_page=100"):
            found = [run for run in runs if f"head_sha={run['head_sha']}&" in endpoint]
            return json.dumps([{"total_count": len(found), "workflow_runs": found}])
        raise AssertionError(endpoint)

    monkeypatch.setattr(shipping, "gh", github)


def _push_run(number: int, sha: str, **changes: object) -> dict[str, object]:
    return {
        "id": number,
        "check_suite_id": number + 1,
        "path": ".github/workflows/ci.yml",
        "event": "push",
        "head_branch": "main",
        "head_sha": sha,
        "conclusion": "success",
        "status": "completed",
        "run_attempt": 1,
    } | changes


def _release_range(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, case: str
) -> tuple[Path, str, list[dict[str, object]]]:
    pr = _release_pr(tmp_path, monkeypatch)
    root = pr.root
    base, first, head = _release_commits(root, case)
    pr.pull["head"]["sha"] = head
    pr.pull["base"]["sha"] = base
    pr.event_path.write_text(json.dumps({"pull_request": pr.pull}))
    monkeypatch.setenv("GITHUB_WORKFLOW_REF", "org/repo/.github/workflows/ci.yml@ref")
    result = "cancelled" if case == "cancelled" else "failure"
    if case in {"clean", "secret", "message"}:
        result = "success"
    runs = [
        _push_run(10, first, conclusion=result),
        _push_run(20, head),
    ]
    if case == "other-branch":
        runs.append({**runs[0], "head_branch": "other"})
        runs[0]["conclusion"] = "success"
    before = base if case == "outside" else first
    if case == "gap":
        before = "f" * 40
    suites = {21: (head, before), 11: (first, base)}

    _push_host(monkeypatch, head, runs, suites)
    return root, base, runs


@pytest.mark.parametrize(
    "case",
    [
        "failure",
        "cancelled",
        "behind",
        "red",
        "docs",
        "unrelated",
        "unreadable",
        "missing",
        "gap",
        "pending",
        "full",
        "other-branch",
        "outside",
        "other-workflow",
    ],
)
def test_release_requires_covered_pushes(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    root, base, runs = _release_range(tmp_path, monkeypatch, case)
    if case == "unreadable":
        monkeypatch.setattr(
            shipping,
            "_push_runs",
            Mock(side_effect=shipping.ShippingError("push history unavailable")),
        )
    elif case == "missing":
        runs[0]["head_branch"] = "other"
    elif case == "pending":
        runs[0]["status"] = "in_progress"
    elif case == "outside":
        runs[0]["head_sha"] = base
    elif case == "other-workflow":
        runs[1]["path"] = ".github/workflows/other.yml"
    answer = reused_pull_request(root, base)
    if case in {"other-branch", "outside"}:
        assert answer == _native(root, "rev-parse", "HEAD")
    else:
        assert answer is None
        reason = {
            "unreadable": "push history unavailable",
            "missing": "base push history is incomplete",
            "gap": "base push history is incomplete",
            "pending": "base push history is incomplete",
            "other-workflow": "base push history is incomplete",
        }.get(case, f"push run 10 ended {runs[0]['conclusion']}")
        assert (
            capsys.readouterr().out
            == f"{RETRY}the earlier checks do not cover this PR: {reason}\n"
        )


Pushes = tuple[list[dict[str, object]], dict[int, tuple[str, str]], list[str]]


def _no_run(pushes: Pushes) -> None:
    del pushes[0][1]


def _only_another_file(pushes: Pushes) -> None:
    pushes[0][1]["path"] = ".github/workflows/other.yml"


def _another_file_failed(pushes: Pushes) -> None:
    runs, suites, shas = pushes
    other = {"path": ".github/workflows/other.yml"}
    runs.append(_push_run(40, shas[2], conclusion="failure", **other))
    runs.append(_push_run(50, shas[2], conclusion=None, status="queued", **other))
    suites |= {41: (shas[2], "f" * 40), 51: (shas[2], "f" * 40)}


def _passed_rerun(pushes: Pushes) -> None:
    pushes[0][1]["run_attempt"] = 2


def _another_file_jumps_over_a_failure(pushes: Pushes) -> None:
    runs, suites, shas = pushes
    runs[1]["conclusion"] = "failure"
    runs.append(_push_run(40, shas[3], path=".github/workflows/other.yml"))
    suites[41] = (shas[3], shas[0])


def _failed_head_below_an_older_pass(pushes: Pushes) -> None:
    pushes[0][2]["conclusion"] = "failure"
    pushes[0][0]["id"] = 60


def _failed_beside_a_newer_pass(pushes: Pushes) -> None:
    runs, suites, shas = pushes
    runs[1]["conclusion"] = "failure"
    runs.append(_push_run(40, shas[2]))
    suites[41] = (shas[2], shas[1])


def _pass_before_a_failure_with_one_id(pushes: Pushes) -> None:
    runs, _, shas = pushes
    runs.append(_push_run(30, shas[3], conclusion="failure"))


def _another_push_in_the_suite(pushes: Pushes) -> None:
    _, suites, shas = pushes
    suites[31] = (shas[2], shas[1])


INCOMPLETE = "base push history is incomplete"
PLACES = {"middle": 1, "head": 2}
ENDS = ["success", "failure", "cancelled", "skipped", "timed_out", None]


def _ended(place: int, conclusion: str | None, pushes: Pushes) -> None:
    status = "completed" if conclusion else "in_progress"
    pushes[0][place] |= {"conclusion": conclusion, "status": status}


def _end_reason(place: int, conclusion: str | None) -> str | None:
    if conclusion is None:
        return INCOMPLETE
    number = 10 * (place + 1)
    return None if conclusion == "success" else f"push run {number} ended {conclusion}"


@pytest.mark.parametrize(
    ("change", "reason"),
    [
        pytest.param(
            partial(_ended, place, conclusion),
            _end_reason(place, conclusion),
            id=f"{name}-{conclusion or 'running'}",
        )
        for name, place in PLACES.items()
        for conclusion in ENDS
    ]
    + [
        (_no_run, INCOMPLETE),
        (_only_another_file, INCOMPLETE),
        (_another_file_failed, None),
        (_passed_rerun, None),
        (_another_file_jumps_over_a_failure, "push run 20 ended failure"),
        (_failed_head_below_an_older_pass, "push run 30 ended failure"),
        (_failed_beside_a_newer_pass, "push run 20 ended failure"),
        (_pass_before_a_failure_with_one_id, "push run 30 ended failure"),
        (_another_push_in_the_suite, INCOMPLETE),
    ],
)
def test_each_release_push_needs_its_own_pass(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    change: Callable[[Pushes], None],
    reason: str | None,
) -> None:
    """Three pushes with one tree, so a later push always holds the files of an earlier one."""
    pr = _release_pr(tmp_path, monkeypatch)
    shas = [_native(pr.root, "rev-parse", "HEAD")]
    for number in range(3):
        _native(pr.root, "commit", "-q", "--allow-empty", "-m", f"Push {number}")
        shas.append(_native(pr.root, "rev-parse", "HEAD"))
    runs = [_push_run(10 * place, shas[place]) for place in (1, 2, 3)]
    suites = {10 * place + 1: (shas[place], shas[place - 1]) for place in (1, 2, 3)}
    pr.pull["head"]["sha"] = shas[3]
    pr.event_path.write_text(json.dumps({"pull_request": pr.pull}))
    monkeypatch.setenv("GITHUB_WORKFLOW_REF", "org/repo/.github/workflows/ci.yml@ref")
    _push_host(monkeypatch, shas[3], runs, suites)
    change((runs, suites, shas))
    answer = reused_pull_request(pr.root, shas[0])
    printed = (
        f"{RETRY}the earlier checks do not cover this PR: {reason}\n" if reason else ""
    )
    assert (answer, capsys.readouterr().out) == (None if reason else shas[3], printed)


def test_uncovered_release_runs_checks(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    runner: ModuleType,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, base, _ = _release_range(tmp_path, monkeypatch, "docs")
    runner.__dict__["ROOT"] = root
    assert runner.check(base=base) == 0
    assert "ran the normal gate" in capsys.readouterr().out


@pytest.mark.parametrize("case", ["clean", "secret", "message"])
@pytest.mark.parametrize("shard", [None, "rest"])
def test_proven_release_checks_history(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    runner: ModuleType,
    capsys: pytest.CaptureFixture[str],
    case: str,
    shard: str | None,
) -> None:
    root, base, _ = _release_range(tmp_path, monkeypatch, case)
    runner.__dict__["ROOT"] = root
    assert runner.impact(base, shard=shard) == 0
    captured = capsys.readouterr()
    impact = captured.out.splitlines()
    assert "proven=false" in impact
    assert (
        f"Commit {_native(root, 'rev-parse', 'HEAD')} passed the tree checks. Checking release history."
        in captured.err
    )
    assert "docs_only=true" in impact
    monkeypatch.setattr("tool_setup.provision_tools", Mock())
    seen = []

    def scan(groups: list[gate_config.Group], *_args: object) -> bool:
        gates = [gate for group in groups for gate in group["checks"]]
        assert [gate["role"] for gate in gates] == ["secrets-history"]
        assert f"--log-opts={base}..HEAD" in gates[0]["command"]
        seen.append(base)
        return a_secret() in _native(root, "log", "-p", f"{base}..HEAD")

    monkeypatch.setattr("gate_runner.run_gates", scan)
    if case == "message":
        with pytest.raises(ValueError, match="has Claude attribution"):
            runner.check(base=base, shard=shard)
    else:
        assert runner.check(base=base, shard=shard) == int(case == "secret")
        assert seen == [base]


def test_proven_release_keeps_the_test_shard_proof(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    runner: ModuleType,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, base, _ = _release_range(tmp_path, monkeypatch, "clean")
    runner.__dict__["ROOT"] = root
    assert runner.impact(base, shard="2") == 0
    assert "proven=true" in capsys.readouterr().out.splitlines()
    assert (root / "coverage/shards/2/proven.txt").is_file()


ACTIVITY = "activity?ref=refs%2Fheads%2Fmain&per_page=100"
EVENTS = "issues/7/events?per_page=100"
REQUESTS = "pulls?state=all&head=org%3Atopic&per_page=100"
NO_REUSE = "Running the checks again; the merged PR's checks do not cover this push: "


def _rows(push: MergedPush, part: str) -> list[dict[str, object]]:
    """The host's rows of one part, which a test changes in place."""
    if part == "request":
        return push.pulls
    if part != "run":
        return cast(
            "list[dict[str, object]]",
            push.responses[{"activity": ACTIVITY, "event": EVENTS}[part]],
        )
    pages = push.responses[f"actions/runs?head_sha={push.head}&per_page=100"]
    page = cast("list[dict[str, list[dict[str, object]]]]", pages)[0]
    return page["workflow_runs"]


def _changed(part: str, index: int, key: str, value: object, push: MergedPush) -> None:
    row = _rows(push, part)[index]
    if value is None:
        del row[key]
    else:
        row[key] = value


AT_OPEN = "2026-09-10T09:56:00Z"
BEFORE_OPEN = "2026-09-10T09:55:59Z"
AT_MERGE = "2026-10-07T10:00:00Z"
FIELDS: list[tuple[str, int, str, list[object]]] = [
    ("activity", 0, "ref", ["refs/heads/other"]),
    ("activity", 1, "ref", ["refs/heads/other"]),
    ("activity", 0, "before", ["f" * 40]),
    ("activity", 0, "after", ["f" * 40]),
    ("activity", 0, "timestamp", [BEFORE_OPEN, "yesterday"]),
    ("activity", 1, "after", ["f" * 40]),
    ("activity", 1, "timestamp", [AT_OPEN, "2026-09-10T09:57:00Z"]),
    ("request", 0, "number", [8]),
    ("request", 0, "created_at", ["2026-09-10T09:55:00Z", "2026-09-10T09:59:01Z"]),
    ("request", 0, "merged_at", ["2026-09-10T09:59:00Z"]),
    ("event", 0, "event", ["closed"]),
    ("event", 0, "commit_id", ["f" * 40]),
    ("run", 0, "event", ["push", "pull_request_target"]),
    ("run", 0, "head_sha", ["f" * 40]),
    ("run", 0, "head_branch", ["other"]),
    ("run", 0, "head_repository", [{"full_name": "org/other"}]),
    ("run", 0, "created_at", [BEFORE_OPEN, AT_MERGE]),
    ("run", 0, "run_started_at", [AT_MERGE, "2026-10-07T11:00:00Z"]),
    ("run", 0, "check_suite_id", [12]),
]


def _no_list(push: MergedPush) -> None:
    push.responses[ACTIVITY] = {"message": "Moved"}


def _unreadable(push: MergedPush) -> None:
    del push.responses[ACTIVITY]


def _only_the_merge(push: MergedPush) -> None:
    del _rows(push, "activity")[1]


def _no_merge_yet(push: MergedPush) -> None:
    del _rows(push, "activity")[0]


def _other_base_in_the_list(push: MergedPush) -> None:
    changes = _rows(push, "activity")
    changes.append(changes[1] | {"ref": "refs/heads/other"})


def _two_requests_with_one_head(place: int, push: MergedPush) -> None:
    other = {"sha": push.head, "ref": "other", "label": "org:other"}
    earlier = {"number": 8, "closed_at": BEFORE_OPEN, "head": other}
    push.responses[REQUESTS] = push.pulls.copy()
    push.pulls.insert(place, push.pulls[0] | earlier)


def _open_request_from_the_branch(push: MergedPush) -> None:
    push.pulls.append({"number": 8, "closed_at": None})


def _retargeted(push: MergedPush) -> None:
    _rows(push, "event").insert(0, {"event": "base_ref_changed"})


def _fork(push: MergedPush) -> None:
    source = cast("dict[str, object]", push.pulls[0]["head"])
    source["repo"] = {"full_name": "org/other"}


def _base_changed_and_back(push: MergedPush) -> None:
    """A change reached the base after the request opened and was gone again before the merge."""
    older, other = "d" * 40, "e" * 40
    changes = _rows(push, "activity")
    ref: dict[str, object] = {"ref": "refs/heads/main"}
    changes[1:] = [
        ref | {"timestamp": f"2026-09-10T{time}:00Z", "before": before, "after": after}
        for time, before, after in [
            ("10:05", other, push.base),
            ("09:58", older, other),
            ("09:55", "a" * 40, older),
        ]
    ]
    push.responses[f"git/commits/{older}"] = {"tree": {"sha": "b" * 40}}
    _rows(push, "run")[0]["created_at"] = "2026-09-10T09:57:00Z"


def _rerun_on_the_changed_base(push: MergedPush) -> None:
    _base_changed_and_back(push)
    rerun = {"run_attempt": 2, "run_started_at": "2026-09-10T10:00:00Z"}
    _rows(push, "run")[0] |= rerun


def _two_files_in_one_suite(push: MergedPush) -> None:
    _base_changed_and_back(push)
    runs = _rows(push, "run")
    times = dict.fromkeys(("created_at", "run_started_at"), "2026-09-10T10:00:00Z")
    runs.append(runs[0] | times)


def _cancelled_on_the_older_base(push: MergedPush) -> None:
    _base_changed_and_back(push)
    _rows(push, "run")[0]["conclusion"] = "cancelled"


def _all_points_hold(_push: MergedPush) -> None:
    pass


def _merge_push_at_the_opening(push: MergedPush) -> None:
    _rows(push, "activity")[0]["timestamp"] = AT_OPEN


def _rerun_before_the_merge(push: MergedPush) -> None:
    rerun = {"run_attempt": 2, "run_started_at": "2026-10-07T09:59:59Z"}
    _rows(push, "run")[0] |= rerun


def _rerun_after_the_merge(push: MergedPush) -> None:
    rerun = {"run_attempt": 2, "run_started_at": "2026-10-07T10:00:01Z"}
    _rows(push, "run")[0] |= rerun


def _uppercase_names(push: MergedPush) -> None:
    source = cast("dict[str, object]", push.pulls[0]["head"])
    source["repo"] = {"full_name": "Org/Repo"}
    _rows(push, "run")[0]["head_repository"] = {"full_name": "Org/Repo"}


def _run_of_a_deleted_fork(push: MergedPush) -> None:
    runs = _rows(push, "run")
    runs.insert(0, runs[0] | {"head_repository": None, "check_suite_id": 12})


BROKEN = [
    pytest.param(
        partial(_changed, part, index, key, value),
        False,
        id=f"{part}-{index}-{key}-{'absent' if value is None else number}",
    )
    for part, index, key, values in FIELDS
    for number, value in enumerate([*values, None])
]


@pytest.mark.parametrize(
    ("change", "proven"),
    [
        (_all_points_hold, True),
        (_merge_push_at_the_opening, True),
        (_rerun_before_the_merge, True),
        (_uppercase_names, True),
        (_run_of_a_deleted_fork, True),
        (_no_list, False),
        (_unreadable, False),
        (_only_the_merge, False),
        (_no_merge_yet, False),
        (_other_base_in_the_list, False),
        (partial(_two_requests_with_one_head, 0), False),
        (partial(_two_requests_with_one_head, 1), False),
        (_open_request_from_the_branch, False),
        (_retargeted, False),
        (_fork, False),
        (_base_changed_and_back, False),
        (_rerun_on_the_changed_base, False),
        (_two_files_in_one_suite, False),
        (_cancelled_on_the_older_base, False),
        (_rerun_after_the_merge, False),
        *BROKEN,
    ],
)
def test_the_equal_tree_arm_needs_a_base_that_did_not_move(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    change: Callable[[MergedPush], None],
    proven: bool,
) -> None:
    push = _merged_push(tmp_path, monkeypatch)
    _checked_base(push, push.base)
    change(push)
    answer = reused_pull_request(push.root, push.base)
    assert answer == (push.head if proven else None)
    assert capsys.readouterr().out.startswith(NO_REUSE) is not proven
