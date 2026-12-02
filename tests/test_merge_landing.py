"""A merge that lands while its command fails is proved, never sent twice; a rate limit is waited out a bounded number of times."""

import time
from pathlib import Path
from unittest.mock import Mock

import pytest
import ship_actions
import shipping
from merge_landing import NotOpen
from shipping import Shipment, ShippingError
from test_gitlab_ship import gitlab_merge_world

GITLAB_LIMIT = (
    "glab query failed: glab: rate limited by burst_traffic_per_user_free_plan"
)
GITHUB_LIMIT = "gh query failed: API rate limit exceeded for user"


def merge_calls(calls: list[tuple[str, ...]]) -> list[tuple[str, ...]]:
    return [call for call in calls if call[1:3] == ("mr", "merge")]


@pytest.fixture
def waits(monkeypatch: pytest.MonkeyPatch) -> list[float]:
    waited = list[float]()
    monkeypatch.setattr(time, "sleep", waited.append)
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


def test_a_new_merge_run_proves_a_merge_that_landed_at_the_reviewed_head(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    repo, url, state, calls = gitlab_merge_world(tmp_path, monkeypatch)
    monkeypatch.setattr(ship_actions, "shipping_note", Mock(return_value=None))
    assert ship_actions.run(repo, None, url, "ready", None, None) == 0
    state["state"] = "merged"
    assert ship_actions.run(repo, None, url, "merge", None, "rebase") == 0
    assert merge_calls(calls) == []
    assert f"PASS ship merge: {url} at {state['head']}" in capsys.readouterr().out


@pytest.mark.parametrize(
    ("merged_state", "other_head", "reviewed", "message"),
    [
        ("merged", True, True, "MR was merged at e{40}, not at the reviewed head"),
        ("closed", False, True, "MR was closed without merge"),
        ("merged", False, False, "no passed ship ready is recorded for that head"),
    ],
)
def test_a_merge_run_still_refuses_a_request_that_ship_did_not_review(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    merged_state: str,
    other_head: bool,
    reviewed: bool,
    message: str,
) -> None:
    repo, url, state, calls = gitlab_merge_world(tmp_path, monkeypatch)
    monkeypatch.setattr(ship_actions, "shipping_note", Mock(return_value=None))
    if reviewed:
        ship_actions.run(repo, None, url, "ready", None, None)
    state.update(state=merged_state, head="e" * 40 if other_head else state["head"])
    with pytest.raises(ShippingError, match=message):
        ship_actions.run(repo, None, url, "merge", None, "rebase")
    assert merge_calls(calls) == []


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
    delivered_worktree: tuple[Path, Shipment],
    monkeypatch: pytest.MonkeyPatch,
    waits: list[float],
) -> None:
    root, shipment = delivered_worktree
    head = shipment.head_sha
    pull = Mock(merged=False, state="open", head_sha=head)
    monkeypatch.setattr(shipping, "_pull", Mock(return_value=pull))
    remote = Mock(side_effect=[ShippingError(GITHUB_LIMIT), "Merged"])
    verified = Mock(side_effect=[shipment, shipment])
    monkeypatch.setattr(ship_actions, "gh", remote)
    monkeypatch.setattr(ship_actions, "verify", verified)
    target = str(shipment.root)
    assert (
        ship_actions.run(root, "PLAN.md", shipment.pr_url, "merge", target, "rebase")
        == 0
    )
    assert remote.call_count == 2
    assert waits == [15.0]
    pull.configure_mock(merged=True, state="closed")
    remote.reset_mock()
    refused = NotOpen("PR must be open and ready for review")
    verified.side_effect = [refused, shipment]
    assert (
        ship_actions.run(root, "PLAN.md", shipment.pr_url, "merge", target, "rebase")
        == 0
    )
    remote.assert_not_called()
    assert verified.call_args.args[-1] == "delivered"
