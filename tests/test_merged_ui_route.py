"""A PR merged outside ship passes delivered with captures and a look record taken at its merge commit."""

import json
from pathlib import Path

import look
import pytest
import ship_scope
import shipping
from test_shipping import (
    _PR_URL,
    _UI_BODY,
    _UNDO,
    _check,
    _native,
    patch_remote_tip,
)
from test_ui_quality import (
    VISIBLE_FILE,
    WIDTHS,
    FakeGitHub,
    measured_after,
    serve_attachments,
    ship_setup,
    write_look,
)

SUITE = 11
HELD: dict[Path, FakeGitHub] = {}


def take_the_later_step(root: Path) -> None:
    """The printed step: capture the screen at the checked-out later commit, run look, and put the new block in the PR body."""
    after = measured_after(root)
    record = write_look(root, _native(root, "rev-parse", "HEAD"), after)
    HELD[root].pulls[0]["body"] = f"{_UI_BODY}\n{look.block_text(record)}\n{_UNDO}"


def _commit_after(root: Path, merge: str, kind: str, removes: bool) -> str:
    """Commit after the merge commit as `kind` says (see `merged`) and return the commit that the remote base branch points to."""
    if kind == "side":
        _native(root, "switch", "-q", "-c", "side", f"{merge}~1")
    name, text = (
        ("tests/screen.test.ts", "export {};\n")
        if kind == "neutral"
        else ("src/App.tsx", "export const App = () => <p>Fixed</p>;\n")
    )
    if kind == "revert":
        _native(root, "revert", "--no-commit", merge)
    elif removes:
        _native(root, "rm", "-q", name)
        (root / "docs").mkdir(exist_ok=True)
        (root / "docs/later.md").write_text("The screen moved.\n")
        _native(root, "add", "--all")
    else:
        (root / name).parent.mkdir(exist_ok=True)
        (root / name).write_text(text)
        _native(root, "add", "--all")
    _native(root, "commit", "-qm", "later commit")
    if kind in {"base", "neutral", "revert"}:
        _native(root, "update-ref", "refs/remotes/origin/main", "HEAD")
        return _native(root, "rev-parse", "HEAD")
    return merge


def merged(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    *,
    findings: list[dict[str, object]] | None = None,
    taken_at: str | None = None,
    attached: bool = True,
    later: str | None = None,
    later_findings: list[dict[str, object]] | None = None,
    later_removes: bool = False,
    hold: bool = False,
    files: list[dict[str, object]] | None = None,
) -> Path:
    """A merged PR whose head is an older commit than its merge commit; the captures and the look record are taken in a checkout at the merge commit, or at `taken_at`. With `later`, a second commit follows the merge commit: `base` (on the remote base), `unpushed` (holds the merge commit, not on the remote base), `side` (a branch from before the merge), `neutral` (changes only a test) or `revert` (undoes the merge commit's diff, on the remote base). The new capture is taken there, and the look record too except for `neutral`, whose look record stays at the merge commit so only the carry of the capture can pass. With `hold`, the merge commit has a true finding and nothing is taken at the later commit until `take_the_later_step`."""
    fixture, fake = ship_setup(tmp_path, monkeypatch, files=files)
    root = fixture.root
    (root / "src").mkdir(exist_ok=True)
    (root / "src/App.tsx").write_text("export const App = () => <p>Merged</p>;\n")
    _native(root, "add", "--all")
    _native(root, "commit", "-qm", "merge commit")
    merge = _native(root, "rev-parse", "HEAD")
    _native(root, "update-ref", "refs/remotes/origin/main", merge)
    small: list[dict[str, object]] = [{"rule": "text-size", "text": "Small"}]
    after = measured_after(root, findings=findings or (small if hold else None))
    served, remote_base = merge, merge
    if hold:
        HELD[root] = fake
    if later:
        remote_base = _commit_after(root, merge, later, later_removes)
        if not hold:
            after = measured_after(root, findings=later_findings)
            served = merge if later == "neutral" else _native(root, "rev-parse", "HEAD")
    if taken_at:
        for record in (root / ".hard-eng/browser").glob("*.json"):
            data = json.loads(record.read_text())
            record.write_text(json.dumps({**data, "commit": taken_at}))
    block = look.block_text(write_look(root, served, after))
    body = f"{_UI_BODY}\n{block}\n{_UNDO}" if attached else _UNDO
    mark_merged(monkeypatch, fake, merge, remote_base, body)
    serve_attachments(monkeypatch, after)
    return root


def mark_merged(
    monkeypatch: pytest.MonkeyPatch,
    fake: FakeGitHub,
    merge: str,
    remote_base: str,
    body: str,
) -> None:
    """The PR is merged as `merge` with this body, its checks passed there, and the remote base branch points to `remote_base`."""
    fake.pulls[0].update(
        state="closed",
        merged=True,
        merged_at="2026-09-10T11:00:00Z",
        merge_commit_sha=merge,
        body=body,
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
    patch_remote_tip(monkeypatch, remote_base)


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
    import ui_proof

    root = merged(
        tmp_path,
        monkeypatch,
        taken_at="b" * 40,
        files=[VISIBLE_FILE, {"filename": "PLAN.md"}],
    )
    with pytest.raises(shipping.ShippingError) as refusal:
        delivered(root)
    text = str(refusal.value)
    assert "was not taken at the head" in text
    merge = _native(root, "rev-parse", "HEAD")
    assert f"merge commit ({merge[:12]})" in text
    assert "`browser capture`" in text
    assert "`look <After images>`" not in text
    assert text.count("`look --plan <plan file> <After images>`") == 2
    assert "judges the whole screen" not in text
    assert "changed by the PR or the follow-up still refuses" in text

    pull = shipping._pull(root, "acme", "widget", 1)
    files = ui_proof.changed_files(root, "acme", "widget", 1)
    unplanned = [item for item in files if item["filename"] != "PLAN.md"]
    for pr_plan, pr_files in ((None, files), (root / "PLAN.md", unplanned)):
        with pytest.raises(ValueError) as small_refusal:
            ui_proof.ui_evidence(
                root,
                pull,
                pr_files,
                ["src/**"],
                pr_plan,
                ship_scope.check_attachment,
                merged=merge,
            )
        small_text = str(small_refusal.value)
        assert small_text.count("`look <After images>`") == 2
        assert "--plan" not in small_text
        assert "judges the whole screen" in small_text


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
            root, pull, files, ["src/**"], root / "PLAN.md", ship_scope.check_attachment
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

    monkeypatch.setattr(ship_scope, "check_attachment", gone)
    with pytest.raises(shipping.ShippingError, match="is unavailable") as refusal:
        delivered(root)
    assert f"merge commit ({_native(root, 'rev-parse', 'HEAD')[:12]})" in str(
        refusal.value
    )


def test_delivered_passes_at_a_later_base_commit_when_the_merge_commit_has_a_true_finding(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = merged(tmp_path, monkeypatch, later="base", hold=True)
    with pytest.raises(shipping.ShippingError, match="has findings") as refusal:
        delivered(root)
    assert "fix the screen on the base branch through a normal PR" in str(refusal.value)
    take_the_later_step(root)
    assert delivered(root).merged_sha != _native(root, "rev-parse", "HEAD")


def test_a_failed_download_of_an_after_image_still_prints_the_route(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ui_proof

    root = merged(tmp_path, monkeypatch, later="base", hold=True)

    def failing(_root: Path, url: str) -> bytes:
        raise shipping.ShippingError(
            f"UI evidence attachment cannot be downloaded: {url}"
        )

    monkeypatch.setattr(ui_proof, "download", failing)
    with pytest.raises(shipping.ShippingError, match="cannot be downloaded") as refusal:
        delivered(root)
    assert "UI evidence: " in str(refusal.value)
    assert "through a normal PR" in str(refusal.value)


def test_a_local_branch_named_like_the_remote_base_does_not_make_a_commit_count(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = merged(tmp_path, monkeypatch, later="unpushed")
    _native(root, "branch", "origin/main", "HEAD")
    with pytest.raises(shipping.ShippingError, match="not on the remote base branch"):
        delivered(root)


def test_a_record_of_another_image_adds_no_judgement_and_no_line_to_the_refusal(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = merged(
        tmp_path,
        monkeypatch,
        later="base",
        later_findings=[{"rule": "text-size", "text": "Small"}],
    )
    other = root / ".hard-eng/browser/other-390.json"
    other.write_text(
        json.dumps({"image": "other-390.png", "sha256": "0" * 64, "commit": "c" * 40})
    )
    write_look(root, "d" * 40, b"other")
    with pytest.raises(shipping.ShippingError) as refusal:
        delivered(root)
    assert "c" * 12 not in str(refusal.value)
    assert "d" * 12 not in str(refusal.value)


def test_delivered_passes_at_a_later_base_commit_when_the_screen_file_is_gone(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = merged(tmp_path, monkeypatch, later="base", later_removes=True)
    assert not (root / "src/App.tsx").exists()
    assert delivered(root).merged_sha != _native(root, "rev-parse", "HEAD")


def test_delivered_refuses_a_gone_screen_file_with_no_attached_after_image(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = merged(
        tmp_path, monkeypatch, later="base", later_removes=True, attached=False
    )
    with pytest.raises(shipping.ShippingError, match="Before and After"):
        delivered(root)


def test_delivered_still_refuses_findings_at_the_later_base_commit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = merged(
        tmp_path,
        monkeypatch,
        later="base",
        later_findings=[{"rule": "text-size", "text": "Small"}],
    )
    with pytest.raises(shipping.ShippingError, match="has findings") as refusal:
        delivered(root)
    assert f"later base commit ({_native(root, 'rev-parse', 'HEAD')[:12]})" in str(
        refusal.value
    )


def test_delivered_refuses_a_clean_capture_at_a_commit_that_lacks_the_merge_commit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = merged(tmp_path, monkeypatch, later="side")
    side = _native(root, "rev-parse", "HEAD")
    with pytest.raises(shipping.ShippingError) as refusal:
        delivered(root)
    assert (
        f"The capture at {side[:12]} is not judged: it is not a commit that holds the merge commit"
        in str(refusal.value)
    )


def test_delivered_refuses_a_clean_capture_at_a_commit_that_is_not_on_the_remote_base(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = merged(tmp_path, monkeypatch, later="unpushed")
    unpushed = _native(root, "rev-parse", "HEAD")
    with pytest.raises(shipping.ShippingError) as refusal:
        delivered(root)
    assert (
        f"The capture at {unpushed[:12]} is not judged: it is not on the remote base branch"
        in str(refusal.value)
    )


def test_delivered_refuses_a_clean_capture_at_a_later_commit_that_reverts_the_merge(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = merged(tmp_path, monkeypatch, later="revert")
    reverted = _native(root, "rev-parse", "HEAD")
    with pytest.raises(shipping.ShippingError) as refusal:
        delivered(root)
    assert (
        f"The capture at {reverted[:12]} is not judged: a later commit reverts the merge commit"
        in str(refusal.value)
    )


def test_delivered_still_passes_a_merge_commit_capture_carried_over_a_test_only_commit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = merged(tmp_path, monkeypatch, later="neutral")
    assert delivered(root).merged_sha != _native(root, "rev-parse", "HEAD")


def test_delivered_caches_after_downloads_and_checks_attachments_in_parallel(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import threading

    import ui_proof

    root = merged(tmp_path, monkeypatch, later="base")
    orig_download = ui_proof.download
    downloads: list[str] = []

    def spy_download(r: Path, url: str) -> bytes:
        downloads.append(url)
        return orig_download(r, url)

    monkeypatch.setattr(ui_proof, "download", spy_download)
    assert delivered(root).merged_sha != _native(root, "rev-parse", "HEAD")
    assert len(downloads) == len(set(downloads)) == 1

    barrier = threading.Barrier(2, timeout=2)

    def parallel_check(_root: Path, _url: str) -> str:
        barrier.wait()
        return "image/png"

    class Pull:
        body = (
            "Before: ![b](https://github.com/user-attachments/assets/before-img)\n"
            "After: ![a](https://github.com/user-attachments/assets/after-img)\n"
        )
        head_sha = "a" * 40
        base_ref = "main"

    def _no_problem(*_a: object, **_k: object) -> None:
        return None

    monkeypatch.setattr(ui_proof, "ship_problem", _no_problem)
    ui_proof.ui_evidence(
        root, Pull(), [{"filename": "src/App.tsx"}], ["src/**"], None, parallel_check
    )


def test_delivered_fallback_uses_merge_first_parent_when_pull_base_sha_is_older(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ui_measure
    import ui_proof

    fixture, fake = ship_setup(
        tmp_path, monkeypatch, files=[VISIBLE_FILE, {"filename": "PLAN.md"}]
    )
    root = fixture.root
    old_base = _native(root, "rev-parse", "main")
    pr_head = fixture.head
    _native(root, "switch", "-q", "main")
    (root / "docs").mkdir(exist_ok=True)
    (root / "docs/base.md").write_text("target advanced\n")
    _native(root, "add", "docs/base.md")
    _native(root, "commit", "-qm", "advance main")
    pre_merge = _native(root, "rev-parse", "HEAD")
    finding: list[dict[str, object]] = [
        {"rule": "tap-size", "at": "#nav", "frames": []}
    ]
    folder = root / ".hard-eng/browser"
    folder.mkdir(parents=True, exist_ok=True)
    for width in WIDTHS:
        image = folder / f"after-base-{width}.png"
        image.write_bytes(b"base-%d" % width)
        ui_measure.write_record(root, image, width, finding, "/account")
    _native(root, "merge", "--no-ff", "-m", "merge mr", pr_head)
    merge_sha = _native(root, "rev-parse", "HEAD")
    _native(root, "update-ref", "refs/remotes/origin/main", merge_sha)
    after = measured_after(root, findings=finding)
    record = write_look(root, merge_sha, after)
    body = f"{_UI_BODY}\n{look.block_text(record)}\n{_UNDO}"
    base = fake.pulls[0]["base"]
    assert isinstance(base, dict)
    fake.pulls[0]["base"] = {**base, "sha": old_base}
    mark_merged(monkeypatch, fake, merge_sha, merge_sha, body)
    serve_attachments(monkeypatch, after)
    pull = shipping._pull(root, "acme", "widget", 1)
    assert pull.base_sha == old_base
    assert pre_merge != old_base
    files = ui_proof.changed_files(root, "acme", "widget", 1)
    ui_proof.ui_evidence(
        root,
        pull,
        files,
        ["src/**"],
        root / "PLAN.md",
        ship_scope.check_attachment,
        merged=merge_sha,
    )
