"""Ship ready needs one look run on the branch that read every After image with no reuse; a later head with the same images keeps it."""

import hashlib
import json
from pathlib import Path

import pytest
import shipping
from conftest import commit, git
from test_look import (
    PNG,
    good_answer,
    install_agent,
    listed,
    look_project,
    make_images,
    run_look,
)
from test_shipping import _PR_URL, _UI_BODY, _UNDO, _check
from test_ui_quality import (
    measured_after,
    serve_attachments,
    sha_of,
    ship_setup,
    write_look,
)

project = pytest.fixture(look_project)


def reuse_after_one_change(tmp_path: Path, project: Path) -> tuple[list[Path], str]:
    """Two images read in one run, then one image changed: the next run reads one image and reuses the other."""
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    images = make_images(project, 2)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "claude", images)
    images[1].write_bytes(PNG + b"changed" * 4)
    (project / "notes.txt").write_text("the second screen changes\n")
    commit(project, "the second screen changes")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "claude", images)
    reused = [item.get("carried_from") is not None for item in listed(record, "images")]
    assert reused == [True, False]
    return images, git(project, "rev-parse", "HEAD").strip()


def look_problem_at(project: Path, images: list[Path], head: str) -> str | None:
    import look
    import look_records
    import ui_proof

    after = [image.read_bytes() for image in images]
    wanted = {hashlib.sha256(data).hexdigest() for data in after}
    records = [
        record
        for record in look_records.records_for(project, head)
        if wanted <= {item["sha256"] for item in listed(record, "images")}
    ]
    block = look.block_text(records[0])
    return ui_proof.look_problem(project, head, block, after, "", "", "")


def test_ready_refuses_a_branch_whose_look_runs_all_reused_an_image(
    tmp_path: Path, project: Path
) -> None:
    images, head = reuse_after_one_change(tmp_path, project)
    problem = look_problem_at(project, images, head)
    assert problem is not None
    assert "look --all" in problem and "1 reuse" in problem


def test_look_all_reads_every_image_again_and_ready_then_passes(
    tmp_path: Path, project: Path
) -> None:
    images, head = reuse_after_one_change(tmp_path, project)
    log = install_agent(tmp_path, "claude", 2, good_answer(2))
    record = run_look(project, "claude", images, extra=["--all"])
    assert all("carried_from" not in item for item in listed(record, "images"))
    assert json.loads(log.read_text())["files"] == ["image-1.png", "image-2.png"]
    assert look_problem_at(project, images, head) is None


def test_look_all_does_not_reread_a_full_read(tmp_path: Path, project: Path) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    images = make_images(project, 2)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "claude", images)
    log = install_agent(tmp_path, "claude", 2, good_answer(2))
    log.unlink()
    run_look(project, "claude", images, extra=["--all"])
    assert not log.exists()


def test_a_later_head_that_changes_only_a_test_keeps_the_full_read(
    tmp_path: Path, project: Path
) -> None:
    images, head = reuse_after_one_change(tmp_path, project)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "claude", images, extra=["--all"])
    (project / "tests").mkdir()
    (project / "tests/test_page.py").write_text("def test_page():\n    pass\n")
    later = commit(project, "a test changes")
    assert later != head
    assert look_problem_at(project, images, later) is None


def test_a_single_run_that_read_every_image_needs_no_second_read(
    tmp_path: Path, project: Path
) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    images = make_images(project, 2)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "claude", images)
    head = git(project, "rev-parse", "HEAD").strip()
    assert look_problem_at(project, images, head) is None


def reused_pr(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, str, str, bytes]:
    """A ready PR with two commits on its branch whose only look record reuses its After image; returns the root, the base commit, the first branch commit and the After bytes."""
    import look

    fixture, fake = ship_setup(tmp_path, monkeypatch)
    root = fixture.root
    base = git(root, "rev-parse", "HEAD~1").strip()
    first = fixture.head
    git(root, "commit", "--allow-empty", "-qm", "second branch commit")
    head = git(root, "rev-parse", "HEAD").strip()
    fake.pulls[0]["head"] = {
        "ref": "feature/shipping",
        "sha": head,
        "repo": {"full_name": "acme/widget"},
    }
    fake.check_payload = [{"total_count": 1, "check_runs": [_check(head)]}]
    after = measured_after(root)
    reuse = {
        "images": [
            {
                "name": "image-1.png",
                "sha256": sha_of(after),
                "read": True,
                "read_at": "2026-11-17T10:00:01Z",
                "carried_from": first,
            }
        ]
    }
    record = write_look(root, head, after, **reuse)
    fake.pulls[0]["body"] = f"{_UI_BODY}\n{look.block_text(record)}\n{_UNDO}"
    serve_attachments(monkeypatch, after)
    return root, base, first, after


def test_ship_ready_refuses_a_reused_look_record_without_a_full_read(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _, _, _ = reused_pr(tmp_path, monkeypatch)
    with pytest.raises(shipping.ShippingError, match="look --all"):
        shipping.verify(root, root / "PLAN.md", _PR_URL, "ready")


def test_ship_ready_passes_when_an_earlier_head_of_the_branch_read_every_image(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _, first, after = reused_pr(tmp_path, monkeypatch)
    write_look(root, first, after)
    shipping.verify(root, root / "PLAN.md", _PR_URL, "ready")


def test_a_full_read_from_the_base_branch_is_not_a_read_on_this_branch(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, base, _, after = reused_pr(tmp_path, monkeypatch)
    write_look(root, base, after)
    with pytest.raises(shipping.ShippingError, match="look --all"):
        shipping.verify(root, root / "PLAN.md", _PR_URL, "ready")


def test_the_refusal_keeps_the_plan_of_the_rejected_review(
    tmp_path: Path, project: Path
) -> None:
    import look_records

    items = [{"sha256": "1" * 64, "carried_from": "2" * 40, "inputs": "k"}]
    backing: dict[str, object] = {"images": items, "plan": "features/x/PLAN.md"}
    problem = look_records.full_read_problem(project, "HEAD", backing, ["1" * 64], "")
    assert problem is not None
    assert "look --plan features/x/PLAN.md --all" in problem
