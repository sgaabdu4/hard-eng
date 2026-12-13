"""The delivered stage judges the run that the push to the base branch started."""

import json
import subprocess
from pathlib import Path

import pytest
import ship_actions
import shipping
from test_shipping import (
    _PR_URL,
    FakeGitHub,
    Fixture,
    _check,
    _fixture,
    _native,
    _patch_gh,
    _pull,
    patch_remote_tip,
)

_PUSH_SUITE = 11
_OTHER_SUITE = 22


def _delivered_fake(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    checks: list[dict[str, object]],
    *,
    push_suites: tuple[int, ...] = (_PUSH_SUITE,),
    elsewhere: tuple[int, ...] = (),
    release: bool = False,
    ui_paths: list[str] | None = None,
    files: list[dict[str, object]] | None = None,
    delivery: list[dict[str, object]] | None = None,
) -> Fixture:
    target = "Deploy" if delivery else "Merge"
    fixture = _fixture(tmp_path, target=target, ui_paths=ui_paths, delivery=delivery)
    pull = _pull(
        fixture,
        state="closed",
        merged=True,
        merged_at="2026-09-10T11:00:00Z",
        merge_commit_sha=fixture.head,
    )
    if release:
        gates = json.loads((fixture.root / "hard-eng.gates.json").read_text())
        gates["shipping"]["base"] = "develop"
        (fixture.root / "hard-eng.gates.json").write_text(json.dumps(gates))
        _native(fixture.root, "commit", "-qam", "base is develop")
        fixture = Fixture(
            fixture.root, fixture.plan, _native(fixture.root, "rev-parse", "HEAD")
        )
        pull = _pull(
            fixture,
            state="closed",
            merged=True,
            merged_at="2026-09-10T11:00:00Z",
            merge_commit_sha=fixture.head,
            head={
                "ref": "develop",
                "sha": fixture.head,
                "repo": {"full_name": "acme/widget"},
            },
        )
    fake = FakeGitHub(
        pull, [{**check, "head_sha": fixture.head} for check in checks], files
    )
    runs = [
        {"id": suite, "check_suite_id": suite, "head_branch": branch}
        for branch, suites in (("main", push_suites), ("release", elsewhere))
        for suite in suites
    ]
    fake.push_runs = [{"total_count": len(runs), "workflow_runs": runs}]
    _patch_gh(monkeypatch, fake)
    patch_remote_tip(monkeypatch, fixture.head)
    _native(fixture.root, "branch", "-m", "feature/unrelated")
    return fixture


def _verify(fixture: Fixture) -> shipping.Shipment:
    return shipping.verify(fixture.root, fixture.plan, _PR_URL, "delivered")


def _run_of(suite: int, run_id: int, conclusion: str) -> dict[str, object]:
    return _check("", id=run_id, conclusion=conclusion, check_suite={"id": suite})


def test_delivered_judges_the_push_run_when_a_run_of_another_pull_request_failed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _delivered_fake(
        tmp_path,
        monkeypatch,
        [_run_of(_PUSH_SUITE, 1, "success"), _run_of(_OTHER_SUITE, 2, "failure")],
    )
    assert _verify(fixture).merged_sha == fixture.head


def test_delivered_refuses_when_the_push_run_failed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _delivered_fake(
        tmp_path,
        monkeypatch,
        [_run_of(_PUSH_SUITE, 1, "failure"), _run_of(_OTHER_SUITE, 2, "success")],
    )
    with pytest.raises(shipping.ShippingError, match="not successful"):
        _verify(fixture)


def test_delivered_refuses_when_the_base_push_run_failed_and_a_push_to_another_branch_passed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _delivered_fake(
        tmp_path,
        monkeypatch,
        [_run_of(_PUSH_SUITE, 1, "failure"), _run_of(_OTHER_SUITE, 2, "success")],
        elsewhere=(_OTHER_SUITE,),
    )
    with pytest.raises(shipping.ShippingError, match="not successful"):
        _verify(fixture)


def test_delivered_judges_a_check_with_no_push_run_as_before(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _delivered_fake(
        tmp_path,
        monkeypatch,
        [_run_of(_PUSH_SUITE, 1, "success"), _run_of(_OTHER_SUITE, 2, "failure")],
        push_suites=(),
    )
    with pytest.raises(shipping.ShippingError, match="not successful"):
        _verify(fixture)


def test_delivered_judges_a_release_on_the_branch_it_merged_into(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _delivered_fake(
        tmp_path, monkeypatch, [_run_of(_PUSH_SUITE, 1, "success")], release=True
    )
    assert _verify(fixture).merged_sha


_SCREEN: dict[str, object] = {"filename": "src/App.ts", "patch": "@@ -1 +1 @@\n-a\n+b"}
_PLAN_FILE: dict[str, object] = {
    "filename": "features/shipping/PLAN.md",
    "patch": "@@ -0,0 +1 @@\n+x",
}


def test_delivered_without_a_plan_says_the_plan_is_missing_when_the_pr_changed_a_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _delivered_fake(
        tmp_path,
        monkeypatch,
        [_run_of(_PUSH_SUITE, 1, "success")],
        ui_paths=["src/**"],
        files=[_SCREEN, _PLAN_FILE],
    )
    with pytest.raises(shipping.ShippingError) as refused:
        shipping.verify(fixture.root, None, _PR_URL, "delivered")
    assert "--plan is missing" in str(refused.value)
    assert "features/shipping/PLAN.md" in str(refused.value)
    assert "UI appearance" not in str(refused.value)


def test_delivered_without_a_plan_names_the_rewritten_plan_when_the_pr_head_is_absent_locally(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _fixture(tmp_path, target="Merge")
    fork_sha = fixture.head
    old_plan = fixture.plan.read_text()
    archive = "features/archive/PLAN.md"
    rewritten = old_plan.replace("Verify fixture", "Verify the next task")
    _native(fixture.root, "switch", "-q", "main")
    fixture.plan.write_text(
        old_plan.replace("no product release.", "no product release yet.")
    )
    _native(fixture.root, "commit", "-qam", "later base edit to PLAN.md")
    target_tip = _native(fixture.root, "rev-parse", "HEAD")
    (fixture.root / archive).parent.mkdir(parents=True)
    (fixture.root / archive).write_text(old_plan)
    fixture.plan.write_text(rewritten)
    _native(fixture.root, "add", "--all")
    _native(fixture.root, "commit", "-qm", "squash merge commit")
    merged_sha = _native(fixture.root, "rev-parse", "HEAD")
    _native(fixture.root, "update-ref", "refs/remotes/origin/main", merged_sha)
    missing_head = "c" * 40
    pull = _pull(
        fixture,
        state="closed",
        merged=True,
        merged_at="2026-09-10T11:00:00Z",
        merge_commit_sha=merged_sha,
        head={
            "ref": "feature/task",
            "sha": missing_head,
            "repo": {"full_name": "acme/widget"},
        },
        base={
            "ref": "main",
            "sha": target_tip,
            "repo": {"full_name": "acme/widget", "default_branch": "main"},
        },
    )
    files: list[dict[str, object]] = [
        {"filename": archive, "status": "added"},
        {"filename": "PLAN.md", "status": "modified"},
    ]
    fake = FakeGitHub(
        pull,
        [{**_run_of(_PUSH_SUITE, 1, "success"), "head_sha": merged_sha}],
        files,
    )
    fake.comparison = {"behind_by": 1, "merge_base_commit": {"sha": fork_sha}}
    fake.ref_files[(archive, missing_head)] = old_plan
    fake.ref_files[("PLAN.md", missing_head)] = rewritten
    fake.push_runs = [
        {
            "total_count": 1,
            "workflow_runs": [
                {
                    "id": _PUSH_SUITE,
                    "check_suite_id": _PUSH_SUITE,
                    "head_branch": "main",
                }
            ],
        }
    ]
    _patch_gh(monkeypatch, fake)
    patch_remote_tip(monkeypatch, merged_sha)
    with pytest.raises(shipping.ShippingError) as refused:
        shipping.verify(fixture.root, None, _PR_URL, "delivered")
    assert "--plan is missing" in str(refused.value)
    assert "pass --plan PLAN.md" in str(refused.value)
    assert archive not in str(refused.value)
    remote_reads = [call[-1] for call in fake.calls if "/contents/" in call[-1]]
    assert remote_reads == [
        f"repos/acme/widget/contents/{archive}?ref={missing_head}",
        f"repos/acme/widget/contents/PLAN.md?ref={missing_head}",
    ]


def test_delivered_without_a_plan_still_passes_for_a_pr_that_changed_no_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _delivered_fake(
        tmp_path,
        monkeypatch,
        [_run_of(_PUSH_SUITE, 1, "success")],
        files=[{"filename": "src/util.ts", "patch": "@@ -1 +1 @@\n-a\n+b"}],
    )
    assert shipping.verify(fixture.root, None, _PR_URL, "delivered").merged_sha


def test_delivered_without_a_plan_passes_for_a_release_that_carries_plans(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _delivered_fake(
        tmp_path,
        monkeypatch,
        [_run_of(_PUSH_SUITE, 1, "success")],
        release=True,
        files=[_PLAN_FILE],
    )
    assert shipping.verify(fixture.root, None, _PR_URL, "delivered").merged_sha


def test_delivered_fetch_gets_its_own_longer_limit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _fixture(tmp_path)
    limits: dict[str, float] = {}
    tip = "a" * 40

    def fake_run(
        command: list[str], *, timeout: float = 0.0, **_: object
    ) -> subprocess.CompletedProcess[str]:
        verb = command[1]
        limits.setdefault(verb, timeout)
        if verb == "fetch":
            limits[f"fetch:{command[-1]}"] = timeout
        out = f"{tip}\trefs/heads/main\n" if verb == "ls-remote" else ""
        if verb == "remote":
            out = "https://github.com/acme/widget.git\n"
        code = 1 if verb == "cat-file" else 0
        return subprocess.CompletedProcess(command, code, out, "")

    monkeypatch.setattr(shipping.subprocess, "run", fake_run)
    shipping._remote_base(fixture.root, "main", "https://example.invalid/r.git")
    assert limits["fetch"] == 120.0
    assert limits["ls-remote"] == 30.0
    limits.clear()
    ship_actions.remote_base(fixture.root, "main")
    assert limits["fetch"] == 120.0
    assert limits["ls-remote"] == 30.0
    assert limits["remote"] == 30.0


_DEFERRED = (
    "Real service: N/A — user, this session: the records calls are "
    'verified after the deploy, "check the records after the deploy".\n'
)
_PASSED = (
    "Real service: Passed — records service: one test row was written "
    "after the deploy and read back.\n"
)
_NO_LATER_RUN = 'Real service: N/A — user, this session: the bank has no sandbox, "skip the bank run".\n'


def _real_service_line(fixture: Fixture, line: str) -> None:
    text = fixture.plan.read_text()
    old = next(row for row in text.splitlines() if row.startswith("Real service:"))
    fixture.plan.write_text(text.replace(old + "\n", line))
    _native(fixture.root, "commit", "-qam", "real service line")


@pytest.mark.parametrize(
    ("on_base", "local", "refused"),
    [
        (_DEFERRED, _DEFERRED, True),
        (_DEFERRED, _PASSED, True),
        (_PASSED, _DEFERRED, False),
        (_NO_LATER_RUN, _NO_LATER_RUN, False),
    ],
    ids=[
        "deferred-run",
        "passed-only-in-the-local-checkout",
        "passed-on-the-base-branch",
        "skip-with-no-later-run",
    ],
)
def test_delivered_refuses_until_the_base_branch_plan_records_the_deferred_run(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    on_base: str,
    local: str,
    refused: bool,
) -> None:
    """HE-REAL-SERVICE-RUN: a skip that waits for the deploy is owed until the plan on the base branch says Passed."""
    fixture = _delivered_fake(
        tmp_path, monkeypatch, [_run_of(_PUSH_SUITE, 1, "success")]
    )
    _real_service_line(fixture, on_base)
    _native(fixture.root, "update-ref", "refs/remotes/origin/main", "HEAD")
    if local != on_base:
        _real_service_line(fixture, local)
    if refused:
        with pytest.raises(shipping.ShippingError, match="puts the real run off"):
            _verify(fixture)
    else:
        assert _verify(fixture).merged_sha == fixture.head
