"""The plan's delivery target must match the project's delivery checks; a small change ships without a plan."""

import json
import sys
from pathlib import Path
from types import ModuleType

import pytest
import shipping
from plans import validate_plans
from shipping import ShippingPolicy
from test_shipping import (
    _PR_URL,
    FakeGitHub,
    Fixture,
    _check,
    _fixture,
    _native,
    _patch_gh,
    _pull,
)


@pytest.mark.parametrize(("delivery", "target"), [(False, "Merge"), (True, "Deploy")])
def test_ready_without_a_plan_only_for_a_small_change(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, delivery: bool, target: str
) -> None:
    check: dict[str, object] = {
        "name": "live",
        "command": [sys.executable, "-c", "pass"],
    }
    fixture = _fixture(tmp_path, delivery=[check] if delivery else [])
    (fixture.root / "source.txt").write_text("fixture\nsmall fix\n")
    _native(fixture.root, "commit", "-qam", "small fix")
    fixture = Fixture(
        fixture.root, fixture.plan, _native(fixture.root, "rev-parse", "HEAD")
    )
    _patch_gh(monkeypatch, FakeGitHub(_pull(fixture), [_check(fixture.head)]))
    shipment = shipping.verify(fixture.root, None, _PR_URL, "ready")
    assert shipment.plan is None
    assert shipment.delivery_target == target
    (fixture.root / "added.txt").write_text("new file\n")
    _native(fixture.root, "add", "added.txt")
    _native(fixture.root, "commit", "-qm", "big change")
    fixture = Fixture(
        fixture.root, fixture.plan, _native(fixture.root, "rev-parse", "HEAD")
    )
    _patch_gh(monkeypatch, FakeGitHub(_pull(fixture), [_check(fixture.head)]))
    with pytest.raises(shipping.ShippingError, match="big change needs a plan"):
        shipping.verify(fixture.root, None, _PR_URL, "ready")


@pytest.mark.parametrize("stage", ["Ready", "Complete"])
def test_deploy_plan_requires_verifier_before_handoff(
    runner: ModuleType, shipping_policy: ShippingPolicy, stage: str
) -> None:
    root = runner.ROOT
    plan = root / "PLAN.md"
    plan.write_text(
        plan.read_text().replace("Status: Complete", f"Status: {stage}")
        + "\nDelivery target: Deploy\nDelivery: Pending\n"
    )
    config = root / "hard-eng.gates.json"
    config.write_text(json.dumps({"shipping": shipping_policy}))
    with pytest.raises(ValueError, match="Deploy target requires configured delivery"):
        validate_plans(root, base="0" * 40, stage=stage)
    shipping_policy["delivery"] = [
        {"name": "production", "command": [sys.executable, "-c", "raise SystemExit(1)"]}
    ]
    config.write_text(json.dumps({"shipping": shipping_policy}))
    assert validate_plans(root, base="0" * 40, stage=stage) == stage


@pytest.mark.parametrize("stage", ["Ready", "Complete"])
@pytest.mark.parametrize("target", ["PR", "Merge", "Deploy"])
def test_configured_delivery_checks_need_deploy_target(
    runner: ModuleType, shipping_policy: ShippingPolicy, stage: str, target: str
) -> None:
    root = runner.ROOT
    plan = root / "PLAN.md"
    plan.write_text(
        plan.read_text().replace("Status: Complete", f"Status: {stage}")
        + f"\nDelivery target: {target}\nDelivery: Pending\n"
    )
    shipping_policy["delivery"] = [
        {"name": "production", "command": [sys.executable, "-c", "pass"]}
    ]
    (root / "hard-eng.gates.json").write_text(json.dumps({"shipping": shipping_policy}))
    if target == "Merge":
        with pytest.raises(ValueError, match="need Delivery target: Deploy"):
            validate_plans(root, base="0" * 40, stage=stage)
    else:
        assert validate_plans(root, base="0" * 40, stage=stage) == stage


@pytest.mark.parametrize("stage", ["Ready", "Complete"])
@pytest.mark.parametrize(
    "line",
    [
        "Delivery target: Merge into develop",
        "Delivery target: Merge; Delivery: Pending",
        "Delivery target and state: Merge, Pending",
        "Delivery target: Merge — Complete",
    ],
)
def test_a_delivery_target_with_more_words_fails_the_plan_check(
    runner: ModuleType, stage: str, line: str
) -> None:
    """Ship reads only `Delivery target: Merge`, so the plan check refuses the line ship would refuse."""
    root = runner.ROOT
    plan = root / "PLAN.md"
    plan.write_text(
        plan.read_text().replace("Status: Complete", f"Status: {stage}")
        + f"\n{line}\nDelivery: Pending\n"
    )
    with pytest.raises(ValueError, match="one Delivery target: PR, Merge or Deploy"):
        validate_plans(root, base="0" * 40, stage=stage)


def test_an_edited_complete_plan_with_no_delivery_target_fails_the_plan_check(
    runner: ModuleType, shipping_policy: ShippingPolicy
) -> None:
    """Ship refuses a plan with no Delivery target, so Complete refuses it first; non-shipping repos, unedited plans, and pre-update plans keep their old result."""
    from conftest import commit, init
    from plans import plan_stage

    root = runner.ROOT
    plan = root / "PLAN.md"
    assert "Delivery target" not in plan.read_text()
    assert validate_plans(root, base="0" * 40, stage="Complete") == "Complete"
    (root / "hard-eng.gates.json").write_text(json.dumps({"packages": []}))
    assert validate_plans(root, base="0" * 40, stage="Complete") == "Complete"
    (root / "hard-eng.gates.json").write_text(json.dumps({"shipping": shipping_policy}))
    with pytest.raises(ValueError, match="one Delivery target: PR, Merge or Deploy"):
        validate_plans(root, base="0" * 40, stage="Complete")
    assert plan_stage(root, plan, set(), "0" * 40) == "Complete"
    old = root / "pre-update"
    init(old)
    (old / "PLAN.md").write_text(plan.read_text())
    (old / "hard-eng.gates.json").write_text(json.dumps({"shipping": shipping_policy}))
    commit(old, "finish complete plan before update")
    (old / ".hooks").mkdir()
    (old / ".hooks/hard-eng-source.json").write_text('{"revision": "1"}\n')
    commit(old, "Update Hard Eng")
    assert plan_stage(old, old / "PLAN.md", {"PLAN.md"}, "0" * 40) == "Complete"


def test_non_shipping_complete_plan_reuses_kept_gates_config_without_reopening(
    runner: ModuleType, monkeypatch: pytest.MonkeyPatch
) -> None:
    """In a non-shipping repo, check parses hard-eng.gates.json once and plan_stage does not reopen it."""
    import gate_config
    import project_files
    from plans import plan_stage

    root = runner.ROOT
    gates = root / "hard-eng.gates.json"
    gates.write_text(
        json.dumps(
            {
                "packages": [],
                "shared": [{"name": "ok", "command": [sys.executable, "-c", "pass"]}],
            }
        )
    )
    reads = 0
    real_read_text = Path.read_text

    def count_gates_read(
        self: Path,
        encoding: str | None = None,
        errors: str | None = None,
        newline: str | None = None,
    ) -> str:
        nonlocal reads
        if self == gates:
            reads += 1
        return real_read_text(self, encoding=encoding, errors=errors, newline=newline)

    monkeypatch.setattr(Path, "read_text", count_gates_read)
    with project_files.keeping("references", "listings", "records"):
        gate_config.load_groups(root)
        reads = 0
        assert plan_stage(root, root / "PLAN.md", {"PLAN.md"}, "0" * 40) == "Complete"
    assert reads == 0
