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

import plans
import pytest
from ci_usage import reused_pull_request
from conftest import SOURCE
from test_ci_usage import pull_request_ci
from test_shipping import _check, _fixture, _native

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
