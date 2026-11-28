"""A PR merged outside ship passes delivered with captures and a look record taken at its merge commit."""

import json
from pathlib import Path

import look
import pytest
import shipping
from test_shipping import _PR_URL, _UI_BODY, _UNDO, _check, _native
from test_ui_quality import (
    measured_after,
    serve_attachments,
    ship_setup,
    write_look,
)

SUITE = 11


def merged(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    *,
    findings: list[dict[str, object]] | None = None,
    taken_at: str | None = None,
    attached: bool = True,
) -> Path:
    """A merged PR whose head is an older commit than its merge commit; the captures and the look record are taken in a checkout at the merge commit, or at `taken_at`."""
    fixture, fake = ship_setup(tmp_path, monkeypatch)
    root = fixture.root
    (root / "src").mkdir(exist_ok=True)
    (root / "src/App.tsx").write_text("export const App = () => <p>Merged</p>;\n")
    _native(root, "add", "--all")
    _native(root, "commit", "-qm", "merge commit")
    merge = _native(root, "rev-parse", "HEAD")
    _native(root, "update-ref", "refs/remotes/origin/main", merge)
    after = measured_after(root, findings=findings)
    if taken_at:
        for record in (root / ".hard-eng/browser").glob("*.json"):
            data = json.loads(record.read_text())
            record.write_text(json.dumps({**data, "commit": taken_at}))
    block = look.block_text(write_look(root, merge, after))
    fake.pulls[0].update(
        state="closed",
        merged=True,
        merged_at="2026-09-10T11:00:00Z",
        merge_commit_sha=merge,
        body=f"{_UI_BODY}\n{block}\n{_UNDO}" if attached else _UNDO,
    )
    fake.check_payload = [
        {
            "total_count": 1,
            "check_runs": [{**_check(merge), "check_suite": {"id": SUITE}}],
        }
    ]
    fake.push_runs = [
        {
            "total_count": 1,
            "workflow_runs": [
                {"id": SUITE, "check_suite_id": SUITE, "head_branch": "main"}
            ],
        }
    ]
    serve_attachments(monkeypatch, after)
    real_git = shipping.git

    def controlled_git(path: Path, *args: str) -> str:
        if args[:2] == ("ls-remote", "--heads"):
            return f"{merge}\trefs/heads/main\n"
        if args[:2] == ("fetch", "--no-tags"):
            return ""
        return real_git(path, *args)

    monkeypatch.setattr(shipping, "git", controlled_git)
    return root


def delivered(root: Path) -> shipping.Shipment:
    return shipping.verify(root, root / "PLAN.md", _PR_URL, "delivered")


def test_delivered_passes_with_a_clean_capture_and_look_at_the_merge_commit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = merged(tmp_path, monkeypatch)
    assert delivered(root).merged_sha == _native(root, "rev-parse", "HEAD")


def test_delivered_refuses_when_the_task_capture_is_gone_and_names_the_merge_commit_route(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = merged(tmp_path, monkeypatch, taken_at="b" * 40)
    with pytest.raises(shipping.ShippingError) as refusal:
        delivered(root)
    text = str(refusal.value)
    assert "was not taken at the head" in text
    assert f"merge commit ({_native(root, 'rev-parse', 'HEAD')[:12]})" in text
    assert "`browser capture`" in text and "`look" in text


def test_delivered_still_refuses_a_merge_commit_capture_with_findings(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = merged(
        tmp_path, monkeypatch, findings=[{"rule": "text-size", "text": "Small"}]
    )
    with pytest.raises(shipping.ShippingError, match="has findings") as refusal:
        delivered(root)
    assert "merge commit" in str(refusal.value)


def test_ready_does_not_take_the_merge_commit_route(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ui_proof

    asked: list[str] = []

    def record(*arguments: object, **_options: object) -> str:
        asked.append(str(arguments[1]))
        return "no"

    monkeypatch.setattr(ui_proof, "ship_problem", record)
    root = merged(tmp_path, monkeypatch)
    pull = shipping._pull(root, "acme", "widget", 1)
    files = ui_proof.changed_files(root, "acme", "widget", 1)
    with pytest.raises(ValueError, match="UI evidence: no"):
        ui_proof.ui_evidence(
            root, pull, files, ["src/**"], root / "PLAN.md", ui_proof.check_attachment
        )
    assert asked == [pull.head_sha]


def test_a_merged_pr_with_no_attachments_is_told_the_merge_commit_route(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = merged(tmp_path, monkeypatch, attached=False)
    with pytest.raises(shipping.ShippingError, match="Before and After") as refusal:
        delivered(root)
    assert f"merge commit ({_native(root, 'rev-parse', 'HEAD')[:12]})" in str(
        refusal.value
    )


def test_a_merged_pr_with_a_deleted_screenshot_is_told_the_merge_commit_route(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = merged(tmp_path, monkeypatch)

    def gone(_root: Path, url: str) -> str:
        raise shipping.ShippingError(f"UI evidence attachment is unavailable: {url}")

    import ui_proof

    monkeypatch.setattr(ui_proof, "check_attachment", gone)
    with pytest.raises(shipping.ShippingError, match="is unavailable") as refusal:
        delivered(root)
    assert f"merge commit ({_native(root, 'rev-parse', 'HEAD')[:12]})" in str(
        refusal.value
    )
