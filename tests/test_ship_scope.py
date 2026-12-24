"""Ship's PR argument and its plan and merge state messages name the next step."""

from __future__ import annotations

import json
from dataclasses import replace
from pathlib import Path
from unittest.mock import Mock

import pytest
import ship_actions
import shipping
from conftest import commit, git, plan_document
from ship_scope import delivery_scope, plan_target
from test_shipping import FakeGitHub, _check, _fixture, _patch_gh, _pull


def _origin(tmp_path: Path, url: str) -> Path:
    tmp_path.mkdir()
    git(tmp_path, "init", "-q")
    git(tmp_path, "remote", "add", "origin", url)
    return tmp_path


def test_ship_takes_a_pr_number(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from forge import pr_address

    github = _origin(tmp_path / "hub", "https://github.com/acme/widget.git")
    gitlab = _origin(tmp_path / "lab", "https://gitlab.com/group/App.git")
    assert pr_address(github, "12") == "https://github.com/acme/widget/pull/12"
    assert pr_address(gitlab, "7") == "https://gitlab.com/group/app/-/merge_requests/7"
    url = "https://github.com/acme/widget/pull/3"
    assert pr_address(github, url) == url
    alias = _origin(tmp_path / "alias", "hub:acme/widget.git")
    git(alias, "config", "url.https://github.com/.insteadOf", "hub:")
    assert pr_address(alias, "12") == "https://github.com/acme/widget/pull/12"
    lab = _origin(tmp_path / "labalias", "lab:group/app.git")
    git(lab, "config", "url.https://gitlab.com/.insteadOf", "lab:")
    assert pr_address(lab, "7") == "https://gitlab.com/group/app/-/merge_requests/7"
    seen: list[str] = []

    def stage_proof(*args: object) -> None:
        seen.append(str(args[2]))
        raise shipping.ShippingError("stopped")

    monkeypatch.setattr(ship_actions, "stage_proof", stage_proof)
    with pytest.raises(shipping.ShippingError, match="stopped"):
        ship_actions.run(github, None, "12", "ready", None, "rebase")
    assert seen == ["https://github.com/acme/widget/pull/12"]


def big_change(_: Path) -> tuple[bool, str]:
    return False, "it is big"


def test_ship_uses_the_one_plan_in_the_branch_diff(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import change_size

    root = tmp_path / "repo"
    root.mkdir()
    git(root, "init", "-q", "-b", "main")
    git(root, "config", "user.email", "test@example.invalid")
    git(root, "config", "user.name", "Ship Test")
    policy: dict[str, object] = {"base": "main", "checks": ["build"], "delivery": []}
    (root / "hard-eng.gates.json").write_text(json.dumps({"shipping": policy}))
    (root / "features/old").mkdir(parents=True)
    (root / "features/old/PLAN.md").write_text(plan_document())
    commit(root, "base")
    git(root, "switch", "-qc", "task")
    git(root, "mv", "features/old", "features/task")
    plan = root / "features/task/PLAN.md"
    plan.write_text(plan_document() + "Delivery target: Merge\n")
    commit(root, "the task plan, moved from an old feature folder")
    monkeypatch.setattr(change_size, "size_verdict", big_change)
    assert delivery_scope(root, None, [], True) == (plan.resolve(), "Merge")
    with pytest.raises(shipping.ShippingError, match="pass --plan"):
        delivery_scope(root, None, [], False)
    (root / "PLAN.md").write_text(plan_document() + "Delivery target: Merge\n")
    commit(root, "a second plan")
    with pytest.raises(shipping.ShippingError, match="pass --plan"):
        delivery_scope(root, None, [], True)


def test_delivered_names_the_base_branch_when_the_plan_is_missing(
    tmp_path: Path,
) -> None:
    with pytest.raises(shipping.ShippingError) as refused:
        plan_target(tmp_path, tmp_path / "PLAN.md")
    assert "head branch" in str(refused.value)
    assert "pull the base branch" in str(refused.value)


def test_ship_names_the_merge_state(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _fixture(tmp_path)
    pull = _pull(fixture, mergeable=False, mergeable_state="dirty")
    _patch_gh(monkeypatch, FakeGitHub(pull, [_check(fixture.head)]))
    with pytest.raises(shipping.ShippingError, match=r"not clean: dirty"):
        shipping.verify(
            fixture.root, fixture.plan, "https://github.com/acme/widget/pull/1", "ready"
        )
    review = "a review from another collaborator is required"
    monkeypatch.setattr("review_bypass.bypass_problem", Mock(return_value=review))
    pull = _pull(fixture, mergeable=True, mergeable_state="blocked")
    _patch_gh(monkeypatch, FakeGitHub(pull, [_check(fixture.head)]))
    with pytest.raises(shipping.ShippingError, match=f"not clean: blocked: {review}"):
        shipping.verify(
            fixture.root, fixture.plan, "https://github.com/acme/widget/pull/1", "ready"
        )


def test_merge_checks_delivery_with_the_plan_ready_found(
    delivered_worktree: tuple[Path, shipping.Shipment],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root, shipment = delivered_worktree
    found = replace(shipment, plan=shipment.root / "features/task/PLAN.md")
    verified = Mock(return_value=found)
    monkeypatch.setattr(ship_actions, "verify", verified)
    monkeypatch.setattr(ship_actions, "gh", Mock(return_value="Merged"))
    ship_actions.run(root, None, shipment.pr_url, "merge", str(shipment.root), "rebase")
    assert verified.call_args_list[0].args[1] is None
    assert verified.call_args_list[-1].args[1:] == (
        found.plan,
        shipment.pr_url,
        "delivered",
    )


@pytest.mark.parametrize(
    ("delivery", "target", "fits"),
    [
        (False, "PR", "Merge"),
        (True, "PR", "Deploy"),
        (False, "Merge", ""),
        (True, "Deploy", ""),
        (None, "PR", ""),
    ],
    ids=["pr-merge", "pr-deploy", "merge", "deploy", "no-shipping-settings"],
)
def test_the_ready_check_prints_a_target_that_stops_before_the_merge(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    delivery: bool | None,
    target: str,
    fits: str,
) -> None:
    from change_size import deferred_stage

    check: dict[str, object] = {"name": "live", "command": ["true"]}
    root = _fixture(tmp_path, target=target, delivery=[check] if delivery else []).root
    if delivery is None:
        (root / "hard-eng.gates.json").write_text(
            json.dumps({"version": 1, "packages": [], "shared": []})
        )
    plan = root / "PLAN.md"
    plan.write_text(plan.read_text().replace("Verify fixture", "Check fixture"))
    commit(root, "the task plan")
    monkeypatch.setattr("change_size.judged_stage", Mock(return_value="Ready"))
    assert deferred_stage(root, "main", "Ready", False, True) == ("Ready", [])
    line = (
        "PLAN.md: the delivery target is PR, and the shipping settings of this "
        f"repository deliver with {fits}. ship --stage merge refuses PR. If the person "
        f"asked for the merge, write `Delivery target: {fits}` before the review.\n"
    )
    assert capsys.readouterr().out == (line if fits else "")
    for stage, quick in (("Ready", True), ("Draft", False)):
        deferred_stage(root, "main", stage, quick, True)
        assert capsys.readouterr().out == ""
    git(root, "branch", "-f", "main", "HEAD")
    deferred_stage(root, "main", "Ready", False, True)
    assert capsys.readouterr().out == ""


@pytest.mark.parametrize(
    ("stage", "named"), [("ready", False), ("merge", True), ("delivered", True)]
)
def test_ship_names_the_place_of_later_delivery_facts(
    delivered_worktree: tuple[Path, shipping.Shipment],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    stage: str,
    named: bool,
) -> None:
    root, shipment = delivered_worktree
    monkeypatch.setattr(ship_actions, "verify", Mock(return_value=shipment))
    monkeypatch.setattr(ship_actions, "gh", Mock(return_value="Merged"))
    method = "rebase" if stage == "merge" else None
    ship_actions.run(
        root, "PLAN.md", shipment.pr_url, stage, str(shipment.root), method
    )
    line = (
        "Put later delivery facts, such as a deploy ID, a phone check or a store "
        "review, in a comment on the merged PR. Do not change the merged plan for them."
    )
    assert (line in capsys.readouterr().out.splitlines()) is named
