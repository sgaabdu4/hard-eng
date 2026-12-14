"""Delivered judges a later base commit when the merge commit's base run was cancelled (#984)."""

import json
import subprocess
import sys
from pathlib import Path
from typing import cast

import delivered_wait
import forge
import gitlab_ship
import pytest
import shipping
from test_delivered_wait import Clock
from test_gitlab_ship import _base_gitlab_responses, _fake_mr, _make_gitlab_repo
from test_shipping import FakeGitHub, Fixture, _check, _native, patch_remote_tip
from test_shipping_delivered import _delivered_fake, _verify

_RUNNING: dict[str, object] = {
    "status": "in_progress",
    "conclusion": None,
    "completed_at": None,
}


@pytest.fixture
def clock(monkeypatch: pytest.MonkeyPatch) -> Clock:
    fake = Clock()
    monkeypatch.setattr(delivered_wait, "time", fake)
    return fake


class ByCommit:
    """Check runs and base push runs for each commit; every other call goes to the base fake."""

    def __init__(self, fallback: FakeGitHub) -> None:
        self.fallback = fallback
        self.checks: dict[str, list[dict[str, object]]] = {}
        self.runs: dict[str, list[dict[str, object]]] = {}

    def __call__(self, root: Path, *args: str) -> str:
        endpoint = args[-1]
        for sha, checks in self.checks.items():
            if f"/commits/{sha}/check-runs?" in endpoint:
                return json.dumps([{"total_count": len(checks), "check_runs": checks}])
        for sha, runs in self.runs.items():
            if "/actions/runs?" in endpoint and f"head_sha={sha}&" in endpoint:
                return json.dumps([{"total_count": len(runs), "workflow_runs": runs}])
        return self.fallback(root, *args)


def _base_run(run_id: int, suite: int, **changes: object) -> dict[str, object]:
    run: dict[str, object] = {
        "id": run_id,
        "name": "CI",
        "check_suite_id": suite,
        "head_branch": "main",
        "status": "completed",
        "conclusion": "success",
    }
    return {**run, **changes}


def _build(sha: str, suite: int, **changes: object) -> dict[str, object]:
    return _check(sha, check_suite={"id": suite}, **changes)


def _child(root: Path, parent: str, message: str) -> str:
    tree = _native(root, "rev-parse", f"{parent}^{{tree}}")
    return _native(root, "commit-tree", tree, "-p", parent, "-m", message)


MERGED: dict[str, str | None] = {"source.txt": "merged\n"}


def _world(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    *later: dict[str, object] | None,
    delivery: list[dict[str, object]] | None = None,
) -> tuple[Fixture, ByCommit, list[str]]:
    root = _delivered_fake(tmp_path, monkeypatch, [], delivery=delivery).root
    merged = _commit(root, _native(root, "rev-parse", "HEAD"), "Merge", MERGED)
    cast(FakeGitHub, shipping.gh).pulls[0]["merge_commit_sha"] = merged
    fixture = Fixture(root, root / "PLAN.md", merged)
    commits = [fixture.head]
    for number in range(len(later)):
        commits.append(_child(fixture.root, commits[-1], f"later {number}"))
    patch_remote_tip(monkeypatch, commits[-1])
    _native(fixture.root, "update-ref", "refs/remotes/origin/main", commits[-1])
    fake = ByCommit(cast(FakeGitHub, shipping.gh))
    monkeypatch.setattr(shipping, "gh", fake)
    fake.runs[fixture.head] = [_base_run(7, 11, conclusion="cancelled")]
    fake.checks[fixture.head] = []
    for sha, state in zip(commits[1:], later, strict=True):
        runs: list[dict[str, object]] = []
        checks: list[dict[str, object]] = []
        if state is not None:
            runs, checks = [_base_run(8, 12, **state)], [_build(sha, 12, **state)]
        fake.runs[sha], fake.checks[sha] = runs, checks
    return fixture, fake, commits[1:]


def _waiting_lines(output: str) -> list[str]:
    return [line for line in output.splitlines() if line.startswith("Hard Eng: wait")]


def test_delivered_judges_the_later_commit_when_the_merge_commit_run_was_cancelled(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
) -> None:
    fixture, _fake, (later,) = _world(tmp_path, monkeypatch, {})
    assert _verify(fixture).merged_sha == fixture.head
    output = capsys.readouterr().out
    assert "'CI' run 7" in output
    assert fixture.head[:12] in output
    assert later[:12] in output
    assert clock.slept == []


def test_delivered_fetches_the_later_commits_only_from_the_origin_it_read_first(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    fixture, _fake, _ = _world(tmp_path, monkeypatch, {})
    first = _native(fixture.root, "remote", "get-url", "origin")
    inner = shipping.git
    fetched: list[str] = []

    def repointed(root: Path, *args: str, **limits: float) -> str:
        if args[:2] == ("ls-remote", "--heads"):
            _native(root, "remote", "set-url", "origin", "https://example.invalid/x")
        if args[:2] == ("fetch", "--no-tags"):
            fetched.append(args[2])
        return inner(root, *args, **limits)

    monkeypatch.setattr(shipping, "git", repointed)
    assert _verify(fixture).merged_sha == fixture.head
    assert len(fetched) > 1
    assert set(fetched) == {first}


def test_delivered_fails_with_the_later_commit_when_its_check_failed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    fixture, _fake, (later,) = _world(tmp_path, monkeypatch, {"conclusion": "failure"})
    with pytest.raises(shipping.ShippingError) as refused:
        _verify(fixture)
    assert str(refused.value).startswith("required check is not successful: build")
    assert later in str(refused.value)
    assert clock.slept == []


def test_delivered_waits_for_a_later_commit_that_is_not_done_within_one_limit(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
) -> None:
    fixture, _fake, (later,) = _world(tmp_path, monkeypatch, _RUNNING)
    with pytest.raises(shipping.PendingCheck) as refused:
        _verify(fixture)
    message = str(refused.value)
    assert message.startswith("required check has not completed: build")
    assert later in message
    assert "time limit of 180 seconds" in message
    assert sum(clock.slept) == 180
    lines = _waiting_lines(capsys.readouterr().out)
    assert len(lines) == 1
    assert later[:12] in lines[0]


def test_delivered_skips_a_later_commit_with_no_run_for_the_tip_of_its_push(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
) -> None:
    fixture, _fake, (middle, tip) = _world(tmp_path, monkeypatch, None, {})
    assert _verify(fixture).merged_sha == fixture.head
    output = capsys.readouterr().out
    assert tip[:12] in output
    assert middle[:12] not in output
    assert clock.slept == []


@pytest.mark.parametrize(
    ("own", "reason"),
    [
        ([_RUNNING], "its base run is still running"),
        ([{"status": "queued", "conclusion": None}], "its base run is still running"),
        ([{"conclusion": "success"}], "its base runs ended without it"),
        ([{"conclusion": "cancelled"}, _RUNNING], "its base run is still running"),
    ],
)
def test_delivered_keeps_waiting_on_the_merge_commit_while_its_run_is_not_done(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
    own: list[dict[str, object]],
    reason: str,
) -> None:
    fixture, fake, (later,) = _world(tmp_path, monkeypatch, {})
    fake.runs[fixture.head] = [
        _base_run(7 + number, 11 + number, **state) for number, state in enumerate(own)
    ]
    with pytest.raises(shipping.PendingCheck) as refused:
        _verify(fixture)
    assert str(refused.value).startswith("required check missing: build")
    assert later not in str(refused.value)
    assert sum(clock.slept) == 180
    output = capsys.readouterr().out
    assert later[:12] not in output
    assert [
        f"{fixture.head[:12]}: {reason};" in line for line in _waiting_lines(output)
    ] == [True]


def test_delivered_follows_a_chain_of_cancelled_base_runs(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
) -> None:
    fixture, fake, (middle, tip) = _world(tmp_path, monkeypatch, None, {})
    fake.runs[middle] = [_base_run(9, 13, conclusion="cancelled")]
    assert _verify(fixture).merged_sha == fixture.head
    output = capsys.readouterr().out
    assert "'CI' run 7" in output
    assert f"'CI' run 9 on main commit {middle[:12]}" in output
    assert f"later main commit {tip[:12]}" in output
    assert clock.slept == []


@pytest.mark.parametrize("check", [None, "cancelled"])
def test_delivered_waits_for_a_later_commit_after_a_cancelled_run_with_none_yet(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
    check: str | None,
) -> None:
    fixture, fake, _ = _world(tmp_path, monkeypatch)
    if check:
        fake.checks[fixture.head] = [_build(fixture.head, 11, conclusion=check)]
    found = "was cancelled" if check else "missing"
    with pytest.raises(shipping.PendingCheck, match=f"required check {found}: build"):
        _verify(fixture)
    assert sum(clock.slept) == 180
    lines = _waiting_lines(capsys.readouterr().out)
    assert len(lines) == 1
    assert "'CI' run 7 was cancelled and no later main commit has a run yet" in lines[0]


def test_delivered_prints_one_progress_line_per_reason(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
) -> None:
    fixture, fake, _ = _world(tmp_path, monkeypatch)
    fake.runs[fixture.head] = [_base_run(7, 11, **_RUNNING)]
    steps = {
        2: [_build(fixture.head, 11, status="queued", conclusion=None)],
        3: [_build(fixture.head, 11, **_RUNNING)],
        4: [_build(fixture.head, 11)],
    }

    def advance(count: int) -> None:
        if count in steps:
            fake.checks[fixture.head] = steps[count]

    clock.after = advance
    assert _verify(fixture).merged_sha == fixture.head
    assert len(clock.slept) == 4
    lines = _waiting_lines(capsys.readouterr().out)
    assert len(lines) == 2
    assert all("build" in line and fixture.head[:12] in line for line in lines)
    assert "180 s left" in lines[0]


@pytest.mark.parametrize("later_state", [{}, {"conclusion": "failure"}])
def test_delivered_judges_the_later_commit_when_the_check_was_cancelled_after_it_started(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
    later_state: dict[str, object],
) -> None:
    fixture, fake, (later,) = _world(tmp_path, monkeypatch, later_state)
    fake.checks[fixture.head] = [_build(fixture.head, 11, conclusion="cancelled")]
    if later_state:
        with pytest.raises(shipping.ShippingError) as refused:
            _verify(fixture)
        assert str(refused.value).startswith("required check is not successful: build")
        assert later in str(refused.value)
    else:
        assert _verify(fixture).merged_sha == fixture.head
        assert later[:12] in capsys.readouterr().out
    assert clock.slept == []


def test_delivered_waits_on_a_cancelled_check_while_another_base_run_is_not_done(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
) -> None:
    fixture, fake, _ = _world(tmp_path, monkeypatch)
    fake.runs[fixture.head].append(_base_run(8, 12, **_RUNNING))
    fake.checks[fixture.head] = [_build(fixture.head, 11, conclusion="cancelled")]
    with pytest.raises(shipping.PendingCheck, match="check was cancelled: build"):
        _verify(fixture)
    assert sum(clock.slept) == 180
    lines = _waiting_lines(capsys.readouterr().out)
    assert len(lines) == 1
    assert "it was cancelled and a base run is not done yet" in lines[0]


@pytest.mark.parametrize(
    ("check", "run"),
    [("failure", "cancelled"), ("timed_out", "cancelled"), ("cancelled", "failure")],
)
def test_delivered_fails_at_once_on_a_check_that_no_later_push_cancelled(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock, check: str, run: str
) -> None:
    fixture, fake, _ = _world(tmp_path, monkeypatch, {})
    fake.runs[fixture.head] = [_base_run(7, 11, conclusion=run)]
    fake.checks[fixture.head] = [_build(fixture.head, 11, conclusion=check)]
    with pytest.raises(shipping.ShippingError) as refused:
        _verify(fixture)
    assert str(refused.value) == "required check is not successful: build"
    assert clock.slept == []


def test_delivered_fails_at_once_on_a_cancelled_check_with_no_base_push_run(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    fixture, fake, _ = _world(tmp_path, monkeypatch, {})
    fake.runs[fixture.head] = []
    fake.checks[fixture.head] = [_build(fixture.head, 11, conclusion="cancelled")]
    with pytest.raises(shipping.ShippingError) as refused:
        _verify(fixture)
    assert str(refused.value) == "required check is not successful: build"
    assert clock.slept == []


def _deploy_reads(tmp_path: Path) -> tuple[Path, list[dict[str, object]]]:
    answer = tmp_path / "deployed.txt"
    code = (
        "import json, pathlib, sys; "
        "print(json.dumps({'status': 'passed', "
        "'revision': pathlib.Path(sys.argv[1]).read_text()}))"
    )
    command: list[object] = [sys.executable, "-c", code, str(answer)]
    return answer, [{"name": "live", "command": command}]


def _deployed_world(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, Fixture, str]:
    answer, delivery = _deploy_reads(tmp_path)
    fixture, fake, (later,) = _world(tmp_path, monkeypatch, {}, delivery=delivery)
    fake.checks[fixture.head] = [_build(fixture.head, 11)]
    fake.runs[fixture.head] = [_base_run(7, 11)]
    return answer, fixture, later


@pytest.mark.parametrize("observed", ["later", "unrelated", "off base"])
def test_a_deploy_check_proves_the_merge_with_a_later_base_commit_that_contains_it(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
    observed: str,
) -> None:
    answer, fixture, later = _deployed_world(tmp_path, monkeypatch)
    tree = _native(fixture.root, "rev-parse", f"{fixture.head}^{{tree}}")
    deployed = {
        "later": later,
        "unrelated": _native(fixture.root, "commit-tree", tree, "-m", "unrelated"),
        "off base": _child(fixture.root, fixture.head, "off base"),
    }
    answer.write_text(deployed[observed])
    if observed != "later":
        with pytest.raises(
            shipping.ShippingError, match="did not prove revision: live"
        ):
            _verify(fixture)
        return
    assert _verify(fixture).merged_sha == fixture.head
    output = capsys.readouterr().out
    assert f"later main commit {later[:12]}" in output
    assert fixture.head[:12] in output


def test_a_deploy_check_fetches_the_base_for_a_commit_pushed_after_the_first_fetch(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
) -> None:
    answer, fixture, later = _deployed_world(tmp_path, monkeypatch)
    answer.write_text(later)
    root = fixture.root
    _native(root, "update-ref", "refs/remotes/origin/main", fixture.head)
    patch_remote_tip(monkeypatch, fixture.head)
    inner = shipping.git
    fetches: list[str] = []

    def pushed_later(at: Path, *args: str, **limits: float) -> str:
        if args[:2] == ("fetch", "--no-tags"):
            fetches.append(args[-1])
            if len(fetches) > 1:
                _native(root, "update-ref", "refs/remotes/origin/main", later)
        return inner(at, *args, **limits)

    monkeypatch.setattr(shipping, "git", pushed_later)
    assert _verify(fixture).merged_sha == fixture.head
    assert f"later main commit {later[:12]}" in capsys.readouterr().out


def _commit(root: Path, parent: str, message: str, files: dict[str, str | None]) -> str:
    def git_in(*args: str, text: str) -> str:
        done = subprocess.run(
            ["git", *args],
            cwd=root,
            input=text,
            capture_output=True,
            text=True,
            check=True,
        )
        return done.stdout.strip()

    listed = _native(root, "ls-tree", parent).splitlines()
    entries = {line.split("\t", 1)[1]: line for line in listed}
    for path, content in files.items():
        entries.pop(path, None)
        if content is not None:
            blob = git_in("hash-object", "-w", "--stdin", text=content)
            entries[path] = f"100644 blob {blob}\t{path}"
    tree = git_in("mktree", text="".join(f"{entry}\n" for entry in entries.values()))
    return _native(root, "commit-tree", tree, "-p", parent, "-m", message)


def _after_merge(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    between: str,
    delivery: list[dict[str, object]] | None = None,
) -> tuple[Fixture, ByCommit, str]:
    fixture, fake, _ = _world(tmp_path, monkeypatch, delivery=delivery)
    root, merged = fixture.root, fixture.head
    middle = {
        "revert": lambda: _commit(root, merged, "Undo", {"source.txt": "fixture\n"}),
        "named": lambda: _child(root, merged, f"This reverts commit {merged}."),
        "edit": lambda: _commit(root, merged, "Edit", {"source.txt": "changed\n"}),
    }[between]()
    later = _child(root, middle, "later")
    patch_remote_tip(monkeypatch, later)
    _native(root, "update-ref", "refs/remotes/origin/main", later)
    none: list[dict[str, object]] = []
    fake.runs[middle], fake.checks[middle] = none, none
    fake.runs[later], fake.checks[later] = [_base_run(8, 12)], [_build(later, 12)]
    return fixture, fake, later


@pytest.mark.parametrize("between", ["revert", "named", "edit"])
def test_delivered_refuses_a_later_commit_after_a_revert_of_the_merge(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    between: str,
) -> None:
    fixture, _fake, _later = _after_merge(tmp_path, monkeypatch, between)
    if between == "edit":
        assert _verify(fixture).merged_sha == fixture.head
        return
    with pytest.raises(shipping.ShippingError, match="reverts the merge commit"):
        _verify(fixture)
    assert clock.slept == []


@pytest.mark.parametrize("between", ["revert", "named", "edit"])
def test_a_deploy_check_refuses_a_later_commit_after_a_revert_of_the_merge(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    between: str,
) -> None:
    answer, delivery = _deploy_reads(tmp_path)
    fixture, fake, later = _after_merge(tmp_path, monkeypatch, between, delivery)
    fake.runs[fixture.head] = [_base_run(7, 11)]
    fake.checks[fixture.head] = [_build(fixture.head, 11)]
    answer.write_text(later)
    if between == "edit":
        assert _verify(fixture).merged_sha == fixture.head
        return
    with pytest.raises(shipping.ShippingError, match="did not prove revision: live"):
        _verify(fixture)


def test_delivered_reads_the_base_again_when_it_moves_during_the_fetch(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
) -> None:
    fixture, _fake, (later,) = _world(tmp_path, monkeypatch, {})
    newer = _child(fixture.root, later, "newer")
    inner = shipping.git
    reads: list[str] = []

    def moving(root: Path, *args: str, **limits: float) -> str:
        if args[:2] == ("ls-remote", "--heads"):
            reads.append(args[-1])
            return f"{newer if len(reads) == 4 else later}\trefs/heads/main\n"
        return inner(root, *args, **limits)

    monkeypatch.setattr(shipping, "git", moving)
    assert _verify(fixture).merged_sha == fixture.head
    assert f"later main commit {later[:12]}" in capsys.readouterr().out


def _gitlab_world(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    pipelines: list[tuple[int, str]],
    jobs: dict[int, list[str]],
    on_head: tuple[str, str] | None = None,
) -> tuple[Path, str, str]:
    repo, _base, merged = _make_gitlab_repo(
        tmp_path, "https://git.corp.example/org/sub/repo.git"
    )
    later = _child(repo, merged, "later")
    patch_remote_tip(monkeypatch, later)
    _native(repo, "update-ref", "refs/remotes/origin/main", later)
    enc = "org%2Fsub%2Frepo"
    job = {"name": "hard-eng", "allow_failure": False, "duration": 39.0}
    answers: dict[str, object] = {
        f"projects/{enc}/pipelines?sha={merged}&ref=main": [
            {"id": pid, "sha": merged, "status": status, "source": "push"}
            for pid, status in pipelines
        ],
        f"projects/{enc}/pipelines?sha={later}&ref=main": [
            {"id": 602, "sha": later, "status": "success", "source": "push"}
        ],
        f"projects/{enc}/pipelines/602/jobs?include_retried=true": [
            {**job, "id": 9002, "status": "success", "commit": {"id": later}}
        ],
    }
    for pid, statuses in jobs.items():
        answers[f"projects/{enc}/pipelines/{pid}/jobs?include_retried=true"] = [
            {**job, "id": 9000 + pid, "status": status, "commit": {"id": merged}}
            for status in statuses
        ]
    head = merged if on_head is None else _head_commit(repo, merged, on_head[1])
    base = _native(repo, "rev-parse", f"{merged}^")
    served = _base_gitlab_responses(enc, "org/sub/repo", base, head)
    if on_head is not None:
        served.update(_head_answers(enc, head, on_head[0]))
    served[f"projects/{enc}/merge_requests/19/diffs"] = [
        {"new_path": "app.py", "old_path": "app.py", "diff": "+VALUE = 2\n"}
    ]
    served[f"projects/{enc}/merge_requests/19"] = _fake_mr(
        base, head, state="merged", merge_commit_sha=merged
    )

    def glab(_root: Path, *args: str, hostname: str | None = None, **_: object) -> str:
        assert hostname == "git.corp.example"
        endpoint = args[-1]
        if endpoint in answers:
            return json.dumps(answers[endpoint])
        return json.dumps(served[endpoint.split("?")[0]])

    def delivered(_root: Path, _pull: shipping._PullRequest, _b: str, _u: str) -> str:
        return merged

    monkeypatch.setattr(forge, "glab", glab)
    monkeypatch.setattr(gitlab_ship, "_delivered", delivered)
    return repo, merged, later


def _head_commit(repo: Path, merged: str, tree: str) -> str:
    return _native(
        repo,
        "commit-tree",
        _native(repo, "rev-parse", tree.format(merged)),
        "-p",
        f"{merged}^",
        "-m",
        "MR head",
    )


def _head_answers(enc: str, head: str, state: str) -> dict[str, object]:
    job = {"name": "hard-eng", "allow_failure": False, "duration": 39.0}
    found = state != "none"
    return {
        f"projects/{enc}/merge_requests/19/pipelines": [
            {"id": 700, "sha": head, "status": state, "source": "merge_request_event"}
        ]
        if found
        else [],
        f"projects/{enc}/pipelines/700/jobs": [
            {**job, "id": 9700, "status": state, "commit": {"id": head}}
        ],
        f"projects/{enc}/pipelines": [],
    }


def _gitlab_delivered(repo: Path, merged: str) -> None:
    del merged
    gitlab_ship.verify_gitlab(
        repo,
        None,
        "https://git.corp.example/org/sub/repo/-/merge_requests/19",
        "delivered",
    )


@pytest.mark.parametrize("started", [[], ["canceled"]])
def test_gitlab_delivered_judges_the_later_commit_when_the_pipeline_was_cancelled(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
    started: list[str],
) -> None:
    repo, merged, later = _gitlab_world(
        tmp_path, monkeypatch, [(601, "canceled")], {601: started}
    )
    _gitlab_delivered(repo, merged)
    output = capsys.readouterr().out
    assert "pipeline 601" in output
    assert later[:12] in output
    assert clock.slept == []


def test_gitlab_delivered_keeps_waiting_while_a_pipeline_beside_a_cancelled_one_runs(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
) -> None:
    pipelines = [(601, "canceled"), (603, "running")]
    repo, merged, later = _gitlab_world(
        tmp_path, monkeypatch, pipelines, {601: [], 603: []}
    )
    with pytest.raises(shipping.PendingCheck, match="required check missing: hard-eng"):
        _gitlab_delivered(repo, merged)
    assert sum(clock.slept) == 180
    assert later[:12] not in capsys.readouterr().out


def test_gitlab_delivered_fails_at_once_on_a_failed_job_of_the_merge_commit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    repo, merged, _later = _gitlab_world(
        tmp_path, monkeypatch, [(601, "failed")], {601: ["failed"]}
    )
    with pytest.raises(shipping.ShippingError) as refused:
        _gitlab_delivered(repo, merged)
    assert str(refused.value) == "required check is not successful: hard-eng"
    assert clock.slept == []


def test_delivered_stops_at_the_limit_while_it_walks_later_commits_with_no_run(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    fixture, fake, (first, *_rest, tip) = _world(
        tmp_path, monkeypatch, None, None, None, {}
    )

    def slow(root: Path, *args: str) -> str:
        if "/check-runs?" in args[-1]:
            clock.now += 100
        return fake(root, *args)

    monkeypatch.setattr(shipping, "gh", slow)
    with pytest.raises(
        shipping.PendingCheck, match="time limit of 180 seconds"
    ) as refused:
        _verify(fixture)
    assert first in str(refused.value)
    assert tip not in str(refused.value)


def test_delivered_checks_for_a_revert_once_for_the_later_commit_that_passed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    fixture, _fake, _ = _world(tmp_path, monkeypatch, None, None, None, {})
    inner = delivered_wait._reverted
    scans: list[str] = []

    def counted(root: Path, merged: str, commit: str) -> bool:
        scans.append(commit)
        return inner(root, merged, commit)

    monkeypatch.setattr(delivered_wait, "_reverted", counted)
    assert _verify(fixture).merged_sha == fixture.head
    assert len(scans) == 1


def test_a_deploy_check_refuses_a_side_branch_commit_that_holds_the_merge(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    answer, fixture, later = _deployed_world(tmp_path, monkeypatch)
    root = fixture.root
    side = _child(root, fixture.head, "side")
    tree = _native(root, "rev-parse", f"{later}^{{tree}}")
    tip = _native(root, "commit-tree", tree, "-p", later, "-p", side, "-m", "join")
    patch_remote_tip(monkeypatch, tip)
    _native(root, "update-ref", "refs/remotes/origin/main", tip)
    answer.write_text(side)
    with pytest.raises(shipping.ShippingError, match="did not prove revision: live"):
        _verify(fixture)


def _lint_first(monkeypatch: pytest.MonkeyPatch, check: str, *first: str) -> None:
    inner = shipping.load_policy

    def two_checks(root: Path, required: bool = True) -> shipping.ShippingPolicy:
        policy = cast(shipping.ShippingPolicy, inner(root, required))
        return {**policy, "checks": [*first, "lint", check]}

    monkeypatch.setattr(shipping, "load_policy", two_checks)
    monkeypatch.setattr(gitlab_ship, "load_policy", two_checks)


def test_delivered_fails_at_once_on_a_cancelled_check_after_a_missing_one(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    fixture, fake, _ = _world(tmp_path, monkeypatch, {})
    fake.runs[fixture.head] = [_base_run(7, 11, conclusion="failure")]
    fake.checks[fixture.head] = [_build(fixture.head, 11, conclusion="cancelled")]
    _lint_first(monkeypatch, "build")
    with pytest.raises(shipping.ShippingError) as refused:
        _verify(fixture)
    assert str(refused.value) == "required check is not successful: build"
    assert clock.slept == []


def test_gitlab_delivered_fails_at_once_on_a_cancelled_job_after_a_missing_one(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    repo, merged, _later = _gitlab_world(
        tmp_path, monkeypatch, [(601, "failed")], {601: ["canceled"]}
    )
    _lint_first(monkeypatch, "hard-eng")
    with pytest.raises(shipping.ShippingError) as refused:
        _gitlab_delivered(repo, merged)
    assert str(refused.value) == "required check is not successful: hard-eng"
    assert clock.slept == []


def _pr_head(
    fixture: Fixture, fake: ByCommit, check: str | None, tree: str = "{}^{{tree}}"
) -> str:
    root, merged = fixture.root, fixture.head
    head = _native(
        root,
        "commit-tree",
        _native(root, "rev-parse", tree.format(merged)),
        "-p",
        f"{merged}^",
        "-m",
        "PR head",
    )
    pull = fake.fallback.pulls[0]
    cast(dict[str, object], pull["head"])["sha"] = head
    fake.checks[head] = [] if check is None else [_build(head, 5, conclusion=check)]
    return head


def _merge_failed(fixture: Fixture, fake: ByCommit, ended: str = "failure") -> None:
    fake.runs[fixture.head] = [_base_run(7, 11, conclusion="failure")]
    fake.checks[fixture.head] = [_build(fixture.head, 11, conclusion=ended)]


def test_delivered_judges_the_later_commit_when_the_merge_commit_check_failed_on_the_head_tree(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
) -> None:
    fixture, fake, (later,) = _world(tmp_path, monkeypatch, {})
    _merge_failed(fixture, fake)
    _pr_head(fixture, fake, "success")
    assert _verify(fixture).merged_sha == fixture.head
    assert f"later main commit {later[:12]}" in capsys.readouterr().out
    assert clock.slept == []


@pytest.mark.parametrize(
    ("check", "tree", "ended"),
    [
        ("failure", "{}^{{tree}}", "failure"),
        ("success", "{}^^{{tree}}", "failure"),
        (None, "{}^{{tree}}", "failure"),
        ("success", "{}^{{tree}}", "neutral"),
    ],
    ids=["head failed", "trees differ", "head never ran", "neutral on the merge"],
)
def test_delivered_fails_at_once_when_the_head_failed_or_the_trees_differ(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    check: str | None,
    tree: str,
    ended: str,
) -> None:
    fixture, fake, _ = _world(tmp_path, monkeypatch, {})
    _merge_failed(fixture, fake, ended)
    _pr_head(fixture, fake, check, tree)
    with pytest.raises(shipping.ShippingError) as refused:
        _verify(fixture)
    assert str(refused.value) == "required check is not successful: build"
    assert clock.slept == []


def test_delivered_refuses_a_later_commit_after_a_revert_when_the_merge_commit_check_failed(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    fixture, fake, _later = _after_merge(tmp_path, monkeypatch, "revert")
    _merge_failed(fixture, fake)
    _pr_head(fixture, fake, "success")
    with pytest.raises(shipping.ShippingError, match="reverts the merge commit"):
        _verify(fixture)
    assert clock.slept == []


def test_gitlab_delivered_judges_the_later_commit_when_the_merge_commit_job_failed_on_the_head_tree(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
) -> None:
    repo, merged, later = _gitlab_world(
        tmp_path,
        monkeypatch,
        [(601, "failed")],
        {601: ["failed"]},
        ("success", "{}^{{tree}}"),
    )
    _gitlab_delivered(repo, merged)
    assert f"later main commit {later[:12]}" in capsys.readouterr().out
    assert clock.slept == []


@pytest.mark.parametrize(
    ("status", "tree"),
    [
        ("failed", "{}^{{tree}}"),
        ("success", "{}^^{{tree}}"),
        ("none", "{}^{{tree}}"),
    ],
    ids=["head failed", "trees differ", "head never ran"],
)
def test_gitlab_delivered_fails_at_once_when_the_head_failed_or_the_trees_differ(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    status: str,
    tree: str,
) -> None:
    repo, merged, _later = _gitlab_world(
        tmp_path, monkeypatch, [(601, "failed")], {601: ["failed"]}, (status, tree)
    )
    with pytest.raises(shipping.ShippingError) as refused:
        _gitlab_delivered(repo, merged)
    assert str(refused.value) == "required check is not successful: hard-eng"
    assert clock.slept == []


BEHIND_A_FAILURE = [
    ({"conclusion": "skipped"}, "skipped", shipping.ShippingError, "was skipped", 0),
    (_RUNNING, "running", shipping.PendingCheck, "has not completed", 180),
]


@pytest.mark.parametrize("first", [(), ("docs",)], ids=["alone", "behind a missing"])
@pytest.mark.parametrize(
    ("state", "_job", "refusal", "words", "slept"),
    BEHIND_A_FAILURE,
    ids=["skipped", "running"],
)
def test_delivered_refuses_a_skipped_check_after_a_failed_one_on_the_merge_commit(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    state: dict[str, object],
    _job: str,
    refusal: type[shipping.ShippingError],
    words: str,
    slept: int,
    first: tuple[str, ...],
) -> None:
    fixture, fake, (later,) = _world(tmp_path, monkeypatch, {})
    _lint_first(monkeypatch, "build", *first)
    fake.runs[fixture.head] = [_base_run(7, 11, conclusion="failure")]
    fake.checks[fixture.head] = [
        _build(fixture.head, 11, name="lint", conclusion="failure"),
        _build(fixture.head, 11, **state),
    ]
    head = _pr_head(fixture, fake, "success")
    for sha, suite in ((head, 5), (later, 12)):
        fake.checks[sha] = [
            *(_build(sha, suite, name=name) for name in (*first, "lint")),
            _build(sha, suite),
        ]
    with pytest.raises(refusal, match=f"required check {words}"):
        _verify(fixture)
    assert sum(clock.slept) == slept


@pytest.mark.parametrize("first", [(), ("docs",)], ids=["alone", "behind a missing"])
@pytest.mark.parametrize(
    ("_state", "job", "refusal", "words", "slept"),
    BEHIND_A_FAILURE,
    ids=["skipped", "running"],
)
def test_gitlab_delivered_refuses_a_skipped_job_after_a_failed_one_on_the_merge_commit(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    _state: dict[str, object],
    job: str,
    refusal: type[shipping.ShippingError],
    words: str,
    slept: int,
    first: tuple[str, ...],
) -> None:
    repo, merged, _later = _gitlab_world(
        tmp_path,
        monkeypatch,
        [(601, "failed")],
        {601: [job]},
        ("success", "{}^{{tree}}"),
    )
    _lint_first(monkeypatch, "hard-eng", *first)
    inner = forge.glab

    def with_lint(root: Path, *args: str, hostname: str | None = None) -> str:
        answer = json.loads(inner(root, *args, hostname=hostname))
        if not args[-1].split("?")[0].endswith("/jobs"):
            return json.dumps(answer)
        lint = "failed" if "/pipelines/601/" in args[-1] else "success"
        extra = [{**job, "name": "lint", "status": lint} for job in answer]
        if "/pipelines/601/" not in args[-1]:
            extra += [
                {**job, "name": name, "status": "success"}
                for name in first
                for job in answer
            ]
        return json.dumps(answer + extra)

    monkeypatch.setattr(forge, "glab", with_lint)
    with pytest.raises(refusal, match=f"required check {words}"):
        _gitlab_delivered(repo, merged)
    assert sum(clock.slept) == slept
