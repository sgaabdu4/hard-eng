"""A PR that passed ready in a task worktree passes delivered from the main checkout after the worktree is gone, on the proof that ready accepted."""

from pathlib import Path
from typing import cast

import look
import pytest
import shipping
from test_merged_ui_route import delivered, mark_merged
from test_shipping import (
    _PR_URL,
    _SUMMARY,
    _UI_BODY,
    _UNDO,
    FakeGitHub,
    _check,
    _native,
)
from test_ui_quality import (
    REAL_UX,
    UNCHANGED_NOTE,
    UNCHANGED_UX,
    look_record,
    measured_after,
    serve_attachments,
    sha_of,
    ship_setup,
    write_look,
    write_pair,
)


def merged_after_ready(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    *,
    ready: bool = True,
    proof: str = "head",
    merge: str = "--no-ff",
) -> Path:
    """Ready runs in a task worktree with its proof there; the main checkout merges the head; the worktree is removed. `proof` is `head` (captures and look at the head), `carried` (both of an earlier commit, and the head only adds a test) or `unchanged` (the plan's unchanged pair); `wider` is `carried` with a look that also reads an image the PR does not attach. `merge` is the git merge flag. Returns the main checkout."""
    unchanged = proof == "unchanged"
    fixture, fake = ship_setup(
        tmp_path,
        monkeypatch,
        ux=UNCHANGED_UX if unchanged else REAL_UX,
        committed={"src/App.tsx": "export const App = 1;\n"} if unchanged else None,
    )
    main = fixture.root
    _native(main, "switch", "-q", "main")
    task = tmp_path / "task"
    _native(main, "worktree", "add", "-q", str(task), "feature/shipping")
    body = prove(monkeypatch, task, fake, proof)
    if ready:
        shipping.verify(task, task / "PLAN.md", _PR_URL, "ready")
    _native(main, "merge", "-q", merge, "-m", "merge", "feature/shipping")
    merge = _native(main, "rev-parse", "HEAD")
    _native(main, "update-ref", "refs/remotes/origin/main", merge)
    mark_merged(monkeypatch, fake, merge, merge, body)
    _native(main, "worktree", "remove", "--force", str(task))
    return main


def prove(
    monkeypatch: pytest.MonkeyPatch, task: Path, fake: FakeGitHub, proof: str
) -> str:
    """Take the proof in the task worktree and return the PR body that names it."""
    pull = fake.pulls[0]
    head = _native(task, "rev-parse", "HEAD")
    if proof == "unchanged":
        base = _native(task, "rev-parse", "origin/main")
        cast(dict[str, object], pull["base"])["sha"] = base
        write_pair(task, base, head)
        pull["body"] = body = f"{_SUMMARY}{UNCHANGED_NOTE}\n{_UNDO}"
        return body
    after = measured_after(task)
    if proof in ("carried", "wider"):
        record = carried_look(task, head, after, *other_capture(task, proof))
    else:
        record = write_look(task, head, after)
    if proof in ("carried", "wider"):
        (task / "tests").mkdir()
        (task / "tests/screen.test.ts").write_text("export {};\n")
        _native(task, "add", "--all")
        _native(task, "commit", "-qm", "a test")
        head = _native(task, "rev-parse", "HEAD")
        cast(dict[str, object], pull["head"])["sha"] = head
        fake.check_payload = [{"total_count": 1, "check_runs": [_check(head)]}]
    serve_attachments(monkeypatch, after)
    pull["body"] = body = f"{_UI_BODY}\n{look.block_text(record)}\n{_UNDO}"
    return body


def other_capture(task: Path, proof: str) -> list[bytes]:
    """With `wider`, a measured capture of another screen state that the look reads and the PR does not attach."""
    import ui_measure

    if proof != "wider":
        return []
    image = task / ".hard-eng/browser/other-390.png"
    image.write_bytes(b"other-390")
    ui_measure.write_record(task, image, 390, [], "/account")
    return [image.read_bytes()]


def carried_look(
    task: Path, head: str, after: bytes, *more: bytes
) -> dict[str, object]:
    """A clean look record at `head` of these images that holds the reviewer's inputs of each, so it carries to a later head that changes none of them."""
    import look_records

    digests = [sha_of(data) for data in (after, *more)]
    keys = look_records.image_keys(
        task,
        "",
        look.design_hash(task, head),
        digests,
        look_records.lacks_record(task, digests),
    )
    image = cast(list[dict[str, object]], look_record(head, after)["images"])[0]
    images = [
        {**image, "name": f"image-{n}.png", "sha256": digest, "inputs": key}
        for n, (digest, key) in enumerate(zip(digests, keys, strict=True), 1)
    ]
    return write_look(task, head, after, images=images)


def test_delivered_passes_from_the_main_checkout_after_the_task_worktree_is_gone(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main = merged_after_ready(tmp_path, monkeypatch)
    assert not (tmp_path / "task").exists()
    assert not (main / ".hard-eng/browser").exists()
    assert delivered(main).merged_sha == _native(main, "rev-parse", "HEAD")


def test_delivered_refuses_when_ready_never_passed_and_the_worktree_is_gone(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main = merged_after_ready(tmp_path, monkeypatch, ready=False)
    with pytest.raises(shipping.ShippingError, match="matches no measured capture"):
        delivered(main)


def test_delivered_refuses_an_after_image_that_ready_did_not_prove(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main = merged_after_ready(tmp_path, monkeypatch)
    serve_attachments(monkeypatch, b"another after image")
    with pytest.raises(shipping.ShippingError, match="matches no measured capture"):
        delivered(main)


def test_delivered_passes_from_the_main_checkout_on_a_look_carried_to_the_head(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main = merged_after_ready(tmp_path, monkeypatch, proof="carried")
    assert delivered(main).merged_sha == _native(main, "rev-parse", "HEAD")


def test_delivered_passes_from_the_main_checkout_on_the_unchanged_pair_of_ready(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main = merged_after_ready(tmp_path, monkeypatch, proof="unchanged")
    assert delivered(main).merged_sha == _native(main, "rev-parse", "HEAD")


def test_delivered_passes_on_a_carried_look_that_reads_an_image_the_pr_does_not_attach(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    main = merged_after_ready(tmp_path, monkeypatch, proof="wider")
    assert delivered(main).merged_sha == _native(main, "rev-parse", "HEAD")


def test_a_fast_forward_merge_keeps_the_route_of_a_new_capture_at_the_merge_commit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ui_proof
    from challenge import store

    main = merged_after_ready(tmp_path, monkeypatch, merge="--ff-only")
    head = _native(main, "rev-parse", "HEAD")
    for kept in store(main, head, "browser").glob("*.json"):
        kept.write_text(
            kept.read_text().replace(
                '"findings": []', '"findings": [{"rule": "text-size"}]'
            )
        )
    with pytest.raises(shipping.ShippingError, match="has findings"):
        delivered(main)
    measured_after(main)
    assert ui_proof.browser_record_files(main)
    assert delivered(main).merged_sha == head


def test_ready_keeps_no_capture_copy_when_no_visible_change_judged_the_pair(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from challenge import store

    fixture, _ = ship_setup(
        tmp_path,
        monkeypatch,
        ux=UNCHANGED_UX,
        files=[{"filename": "README.md", "patch": "+words"}],
    )
    root = fixture.root
    write_pair(root, _native(root, "rev-parse", "origin/main"), fixture.head)
    shipping.verify(root, root / "PLAN.md", _PR_URL, "ready")
    assert not store(root, fixture.head, "browser").exists()
