"""A merge that lands while its command fails is proved, never sent twice; a rate limit is waited out a bounded number of times."""

from pathlib import Path
from typing import cast
from unittest.mock import Mock

import gitlab_ship
import merge_landing
import pytest
import ship_actions
import shipping
from ship_record import record_ship
from shipping import ShippingError
from test_gitlab_ship import gitlab_merge_world
from test_shipping import _PR_URL, FakeGitHub, _native
from test_shipping_delivered import _PUSH_SUITE, _delivered_fake, _run_of

GITLAB_LIMIT = (
    "glab query failed: glab: rate limited by burst_traffic_per_user_free_plan"
)
GITHUB_LIMIT = "gh query failed: API rate limit exceeded for user"


def merge_calls(calls: list[tuple[str, ...]]) -> list[tuple[str, ...]]:
    return [call for call in calls if call[1:3] == ("mr", "merge")]


@pytest.fixture
def waits(monkeypatch: pytest.MonkeyPatch) -> list[float]:
    waited = list[float]()
    monkeypatch.setattr(merge_landing, "sleep", waited.append)
    return waited


@pytest.mark.parametrize(
    ("error", "pauses"),
    [(GITLAB_LIMIT, [15.0]), ("glab query failed: connection reset by peer", [])],
)
def test_a_merge_that_lands_while_its_command_fails_is_proved_without_a_second_merge(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    waits: list[float],
    error: str,
    pauses: list[float],
) -> None:
    def land_then_fail(state: dict[str, str]) -> None:
        state["state"] = "merged"
        raise ShippingError(error)

    repo, url, state, calls = gitlab_merge_world(tmp_path, monkeypatch, land_then_fail)
    shipment = shipping.verify(repo, None, url, "ready")
    delivered = ship_actions.merge(repo, None, shipment, shipment.method)
    assert delivered.merged_sha == state["head"]
    assert len(merge_calls(calls)) == 1
    assert waits == pauses


@pytest.mark.parametrize(("limited", "tries"), [(1, 2), (9, 4)])
def test_a_rate_limit_waits_and_tries_the_merge_again_a_bounded_number_of_times(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    waits: list[float],
    limited: int,
    tries: int,
) -> None:
    sent = list[str]()

    def limit_then_land(state: dict[str, str]) -> None:
        sent.append(state["head"])
        if len(sent) <= limited:
            raise ShippingError(GITLAB_LIMIT)
        state["state"] = "merged"

    repo, url, state, calls = gitlab_merge_world(tmp_path, monkeypatch, limit_then_land)
    shipment = shipping.verify(repo, None, url, "ready")
    if limited < tries:
        assert ship_actions.merge(repo, None, shipment, "rebase").merged_sha
    else:
        with pytest.raises(ShippingError, match="rate limited"):
            ship_actions.merge(repo, None, shipment, "rebase")
    assert len(merge_calls(calls)) == tries
    assert waits == [15.0, 30.0, 60.0][: tries - 1]
    assert state["state"] == ("merged" if limited < tries else "opened")
    if limited >= tries:
        after = calls[calls.index(merge_calls(calls)[0]) :]
        assert all(
            call[1:3] == ("mr", "merge") or call[-1].endswith("/merge_requests/19")
            for call in after
        )


def test_a_new_merge_run_proves_a_merge_that_landed_at_the_reviewed_head(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    repo, url, state, calls = gitlab_merge_world(tmp_path, monkeypatch)
    monkeypatch.setattr(ship_actions, "shipping_note", Mock(return_value=None))
    assert ship_actions.run(repo, None, url, "ready", None, None) == 0
    state["state"] = "merged"
    calls.clear()
    with pytest.raises(ShippingError, match="MR must be open and ready for review"):
        ship_actions.run(repo, None, url, "ready", None, None)
    ready_reads = len(calls)
    calls.clear()
    assert ship_actions.run(repo, None, url, "delivered", None, None) == 0
    delivered_reads = len(calls)
    calls.clear()
    assert ship_actions.run(repo, None, f"{url}/", "merge", None, "rebase") == 0
    assert merge_calls(calls) == []
    assert len(calls) == ready_reads + delivered_reads
    assert f"PASS ship merge: {url}/ at {state['head']}" in capsys.readouterr().out


@pytest.mark.parametrize(
    ("merged_state", "other_head", "record", "message"),
    [
        ("merged", True, "ready", "MR was merged at e{40}, not at the reviewed head"),
        ("closed", False, "ready", "MR was closed without merge"),
        ("merged", False, "join", "MR must be open and ready for review"),
        ("merged", False, "PR", "The plan authorizes PR delivery, not merging"),
    ],
)
def test_a_merge_run_still_refuses_a_request_that_ship_did_not_review(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    merged_state: str,
    other_head: bool,
    record: str,
    message: str,
) -> None:
    repo, url, state, calls = gitlab_merge_world(tmp_path, monkeypatch)
    monkeypatch.setattr(ship_actions, "shipping_note", Mock(return_value=None))
    ship_actions.run(repo, None, url, "ready", None, None)
    if record != "ready":
        method, target = ("join", "Merge") if record == "join" else ("rebase", "PR")
        record_ship(repo, 19, state["head"], method, target)
    state.update(state=merged_state, head="e" * 40 if other_head else state["head"])
    with pytest.raises(ValueError, match=message):
        ship_actions.run(repo, None, url, "merge", None, "rebase")
    assert merge_calls(calls) == []


def test_a_merge_with_no_ready_record_is_refused_and_its_named_step_proves_delivery(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    repo, url, state, calls = gitlab_merge_world(tmp_path, monkeypatch)
    state["state"] = "merged"
    step = "no passed ship ready is recorded for that head; prove it with ship --stage delivered"
    with pytest.raises(ShippingError, match=step):
        ship_actions.run(repo, None, url, "merge", None, "rebase")
    assert ship_actions.run(repo, None, url, "delivered", None, None) == 0
    assert merge_calls(calls) == []
    assert f"PASS ship delivered: {url} at {state['head']}" in capsys.readouterr().out


def test_an_open_draft_gets_the_ready_refusal_with_no_extra_read(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    repo, url, state, calls = gitlab_merge_world(tmp_path, monkeypatch)
    state["draft"] = "yes"
    started = Mock(side_effect=AssertionError("the recovery started"))
    monkeypatch.setattr(merge_landing, "git", started)
    reads = list[int]()
    for stage in ("ready", "merge"):
        calls.clear()
        with pytest.raises(ShippingError, match="MR must be open and ready for review"):
            ship_actions.run(repo, None, url, stage, None, "rebase")
        reads.append(len(calls))
    assert reads[0] == reads[1]
    assert merge_calls(calls) == []
    started.assert_not_called()


@pytest.mark.parametrize("in_run", [True, False])
def test_a_failed_delivery_after_a_confirmed_merge_says_the_forge_shows_the_merge(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, in_run: bool
) -> None:
    def land_then_fail(state: dict[str, str]) -> None:
        state["state"] = "merged"
        raise ShippingError("glab query failed: connection reset by peer")

    repo, url, state, calls = gitlab_merge_world(tmp_path, monkeypatch, land_then_fail)
    monkeypatch.setattr(ship_actions, "shipping_note", Mock(return_value=None))
    if not in_run:
        ship_actions.run(repo, None, url, "ready", None, None)
        state["state"] = "merged"
    unreachable = ShippingError(
        "merge commit is not reachable from current remote base"
    )
    monkeypatch.setattr(gitlab_ship, "_delivered", Mock(side_effect=unreachable))
    confirmed = "The forge shows the merge at the reviewed head; post-merge delivery"
    with pytest.raises(ShippingError, match=confirmed) as raised:
        ship_actions.run(repo, None, url, "merge", None, "rebase")
    assert "Merge command succeeded" not in str(raised.value)
    assert len(merge_calls(calls)) == (1 if in_run else 0)


@pytest.mark.parametrize("unreadable", [False, True])
def test_a_failed_merge_of_a_request_that_stays_open_or_cannot_be_read_still_fails(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    waits: list[float],
    unreadable: bool,
) -> None:
    def fail(state: dict[str, str]) -> None:
        if unreadable:
            state["head"] = "not a commit"
        raise ShippingError("glab query failed: 405 Method Not Allowed")

    repo, url, _state, calls = gitlab_merge_world(tmp_path, monkeypatch, fail)
    shipment = shipping.verify(repo, None, url, "ready")
    with pytest.raises(ShippingError, match="405 Method Not Allowed"):
        ship_actions.merge(repo, None, shipment, "rebase")
    assert len(merge_calls(calls)) == 1
    assert waits == []


def test_github_waits_out_a_rate_limit_and_a_new_run_proves_a_landed_merge(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    waits: list[float],
    capsys: pytest.CaptureFixture[str],
) -> None:
    fixture = _delivered_fake(
        tmp_path, monkeypatch, [_run_of(_PUSH_SUITE, 1, "success")]
    )
    _native(fixture.root, "branch", "-m", "feature/shipping")
    pull = cast(FakeGitHub, shipping.gh).pulls[0]
    merged = dict(pull)
    pull.update(state="open", merged=False, merged_at=None, merge_commit_sha=None)
    monkeypatch.setattr(ship_actions, "shipping_note", Mock(return_value=None))
    sent = list[tuple[str, ...]]()

    def merge(_root: Path, *args: str) -> str:
        sent.append(args)
        if len(sent) == 1:
            raise ShippingError(GITHUB_LIMIT)
        pull.update(merged)
        return "Merged"

    monkeypatch.setattr(ship_actions, "gh", merge)
    for tries in (2, 0):
        sent.clear()
        assert (
            ship_actions.run(fixture.root, "PLAN.md", _PR_URL, "merge", None, "rebase")
            == 0
        )
        assert len(sent) == tries
        assert (
            f"PASS ship merge: {_PR_URL} at {fixture.head}" in capsys.readouterr().out
        )
    assert waits == [15.0]


def test_a_passed_merge_stage_says_once_to_run_later_steps_from_the_main_checkout(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """A host app can remove the task worktree soon after the merge, so a passed merge stage says where later steps run; the ready stage and a failed merge say nothing of it."""

    def fail(_state: dict[str, str]) -> None:
        raise ShippingError("glab query failed: 405 Method Not Allowed")

    notice = (
        "Run later steps from the main checkout, because a host app can remove the "
        "task worktree after the merge. Copy the ignored files you need out of the "
        "task worktree first."
    )
    repo, url, _state, _calls = gitlab_merge_world(tmp_path, monkeypatch, fail)
    monkeypatch.setattr(ship_actions, "shipping_note", Mock(return_value=None))
    assert ship_actions.run(repo, None, url, "ready", None, None) == 0
    with pytest.raises(ShippingError, match="405 Method Not Allowed"):
        ship_actions.run(repo, None, url, "merge", None, "rebase")
    assert "main checkout" not in capsys.readouterr().out
    (tmp_path / "landed").mkdir()
    repo, url, _state, _calls = gitlab_merge_world(tmp_path / "landed", monkeypatch)
    assert ship_actions.run(repo, None, url, "ready", None, None) == 0
    assert ship_actions.run(repo, None, url, "merge", None, "rebase") == 0
    assert capsys.readouterr().out.splitlines().count(notice) == 1
