"""Delivered passes over a failed later base commit for a newer one that holds the merge and passes (#1864)."""

from pathlib import Path

import pytest
import shipping
from test_delivered_superseded import (
    _RUNNING,
    ByCommit,
    _base_run,
    _build,
    _child,
    _commit,
    _lint_first,
    _pr_head,
    _world,
    clock,
)
from test_delivered_wait import Clock
from test_shipping import Fixture, _native, patch_remote_tip
from test_shipping_delivered import _verify

__all__ = ["clock"]

PASSED: dict[str, object] = {}
FAILED: dict[str, object] = {"conclusion": "failure"}
NOT_GREEN = "required check is not successful: build"


def _merge_run(
    fixture: Fixture, fake: ByCommit, state: str, head_passed: bool = True
) -> None:
    changes = {"passed": PASSED, "failed": FAILED, "running": _RUNNING}
    if state == "cancelled":
        return
    fake.runs[fixture.head] = [_base_run(7, 11, **changes[state])]
    fake.checks[fixture.head] = [_build(fixture.head, 11, **changes[state])]
    _pr_head(fixture, fake, "success" if head_passed else "failure")


def test_delivered_passes_over_a_failed_later_commit_for_the_newest_pass(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    capsys: pytest.CaptureFixture[str],
) -> None:
    fixture, _fake, (failed, _older, newest, _running) = _world(
        tmp_path, monkeypatch, FAILED, PASSED, PASSED, _RUNNING
    )
    assert _verify(fixture).merged_sha == fixture.head
    output = capsys.readouterr().out
    assert (
        f"Hard Eng: required check build is not successful on later main commit "
        f"{failed[:12]}; judging the newer main commits that contain merge commit "
        f"{fixture.head[:12]}."
    ) in output
    assert f"required checks passed on later main commit {newest[:12]}" in output
    assert clock.slept == []


def test_delivered_waits_for_a_newer_commit_that_is_running(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    fixture, fake, (_failed, newer) = _world(tmp_path, monkeypatch, FAILED, _RUNNING)

    def finish(_count: int) -> None:
        fake.runs[newer] = [_base_run(8, 12)]
        fake.checks[newer] = [_build(newer, 12)]

    clock.after = finish
    assert _verify(fixture).merged_sha == fixture.head
    assert len(clock.slept) == 1


LATER: dict[str, tuple[dict[str, object], ...]] = {
    "none": (),
    "failed": (FAILED,),
    "passed after failed": (FAILED, PASSED),
    "running": (FAILED, _RUNNING),
}
ENDED = "time limit"


def _expected(merge: str, later: str) -> str:
    """One cell of the table: "" is delivered, else words of the refusal."""
    if merge == "passed":
        return ""
    if merge == "unproven":
        return NOT_GREEN
    if merge == "running":
        return ENDED
    if later == "none":
        return NOT_GREEN if merge == "failed" else ENDED
    return {"failed": "on later main commit", "running": ENDED}.get(later, "")


@pytest.mark.parametrize("later", LATER)
@pytest.mark.parametrize(
    "merge", ["passed", "failed", "unproven", "cancelled", "running"]
)
def test_each_cell_of_the_delivered_table(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    merge: str,
    later: str,
) -> None:
    fixture, fake, _ = _world(tmp_path, monkeypatch, *LATER[later])
    state = "failed" if merge == "unproven" else merge
    _merge_run(fixture, fake, state, merge != "unproven")
    if wanted := _expected(merge, later):
        with pytest.raises(shipping.ShippingError, match=wanted):
            _verify(fixture)
    else:
        assert _verify(fixture).merged_sha == fixture.head


def test_a_pass_of_only_some_required_checks_is_no_delivery(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    fixture, _fake, (_failed, newer) = _world(tmp_path, monkeypatch, FAILED, PASSED)
    _lint_first(monkeypatch, "build")
    with pytest.raises(shipping.PendingCheck, match=f"lint.*commit {newer}"):
        _verify(fixture)


def test_a_skipped_check_on_a_later_commit_still_refuses(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock
) -> None:
    skipped: dict[str, object] = {"conclusion": "skipped"}
    fixture, _fake, _ = _world(tmp_path, monkeypatch, FAILED, skipped)
    with pytest.raises(shipping.ShippingError, match="required check was skipped"):
        _verify(fixture)


@pytest.mark.parametrize("newest", ["reverts the merge", "does not hold the merge"])
def test_a_newer_pass_that_cannot_prove_the_merge_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, clock: Clock, newest: str
) -> None:
    fixture, fake, (failed,) = _world(tmp_path, monkeypatch, FAILED)
    root = fixture.root
    if newest == "reverts the merge":
        older = _child(root, failed, "green")
        tip = _commit(root, older, "Undo", {"source.txt": "fixture\n"})
        fake.runs[older], fake.checks[older] = [_base_run(8, 12)], [_build(older, 12)]
        wanted = "reverts the merge commit"
    else:
        tip = _child(root, f"{fixture.head}^", "side")
        wanted = "not reachable from current remote base"
    fake.runs[tip], fake.checks[tip] = [_base_run(9, 13)], [_build(tip, 13)]
    patch_remote_tip(monkeypatch, tip)
    _native(root, "update-ref", "refs/remotes/origin/main", tip)
    _merge_run(fixture, fake, "failed")
    with pytest.raises(shipping.ShippingError, match=wanted):
        _verify(fixture)


@pytest.mark.parametrize("revert", [FAILED, _RUNNING], ids=["failed", "running"])
def test_a_later_revert_refuses_the_newer_pass_before_it(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    clock: Clock,
    revert: dict[str, object],
) -> None:
    fixture, fake, (_failed, newer) = _world(tmp_path, monkeypatch, FAILED, PASSED)
    root = fixture.root
    tip = _commit(root, newer, "Undo", {"source.txt": "fixture\n"})
    fake.runs[tip], fake.checks[tip] = (
        [_base_run(9, 13, **revert)],
        [_build(tip, 13, **revert)],
    )
    patch_remote_tip(monkeypatch, tip)
    _native(root, "update-ref", "refs/remotes/origin/main", tip)
    with pytest.raises(
        shipping.ShippingError,
        match=(
            f"later main commit {tip} reverts the merge commit "
            rf"\({fixture.head[:12]}\), so no newer commit can prove it"
        ),
    ):
        _verify(fixture)
    assert clock.slept == []
