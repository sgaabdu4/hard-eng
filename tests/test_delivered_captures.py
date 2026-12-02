"""A PR that passed ready in a task worktree passes delivered from the main checkout after the worktree is gone, on the proof that ready accepted."""

from pathlib import Path
from typing import cast

import look
import pytest
import shipping
from test_merged_ui_route import mark_merged
from test_shipping import _PR_URL, _UI_BODY, _UNDO, FakeGitHub, _check, _native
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
) -> Path:
    """Ready runs in a task worktree with its proof there; the main checkout merges the head; the worktree is removed. `proof` is `head` (captures and look at the head), `carried` (both of an earlier commit, and the head only adds a test) or `unchanged` (the plan's unchanged pair). Returns the main checkout."""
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
    _native(main, "merge", "-q", "--no-ff", "-m", "merge", "feature/shipping")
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
        pull["body"] = body = f"{UNCHANGED_NOTE}\n{_UNDO}"
        return body
    after = measured_after(task)
    record = (carried_look if proof == "carried" else write_look)(task, head, after)
    if proof == "carried":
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


def carried_look(task: Path, head: str, after: bytes) -> dict[str, object]:
    """A clean look record at `head` that holds the reviewer's inputs of its image, so it carries to a later head that changes none of them."""
    import look_records

    digest = sha_of(after)
    key = look_records.image_keys(
        task,
        "",
        look.design_text(task, head),
        look.design_hash(task, head),
        [digest],
        look_records.lacks_record(task, [digest]),
    )[0]
    image = cast(list[dict[str, object]], look_record(head, after)["images"])[0]
    return write_look(task, head, after, images=[{**image, "inputs": key}])


def delivered(main: Path) -> shipping.Shipment:
    return shipping.verify(main, main / "PLAN.md", _PR_URL, "delivered")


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
