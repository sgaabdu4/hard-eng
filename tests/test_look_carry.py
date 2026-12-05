"""A clean look record carries to a new head one image at a time, and the reviewer gets the earlier fixed findings."""

import hashlib
import json
from pathlib import Path

import pytest
from conftest import commit, git
from plans import usability_rules
from test_look import (
    PNG,
    full_plan,
    good_answer,
    install_agent,
    listed,
    look_project,
    make_images,
    prompt_text,
    run_look,
)

project = pytest.fixture(look_project)


def clean_look_then_new_head(
    tmp_path: Path, project: Path, *, plan: bool = False, measured: bool = False
) -> tuple[list[Path], str, str]:
    """A clean look record at one head, then a commit that changes no input of the reviewer; returns the images, the old head and the new head."""
    (project / ".gitignore").write_text(".hard-eng/\n")
    if plan:
        plan_file = project / "features/kpi-board/PLAN.md"
        plan_file.parent.mkdir(parents=True)
        plan_file.write_text(full_plan("A KPI board with one card."))
    commit(project, "inputs")
    images = make_images(project, 1)
    if measured:
        import ui_measure

        values: dict[str, object] = {"radii": [{"at": "Go", "px": 6}]}
        ui_measure.write_record(project, images[0], 1280, [], "/kpi", measured=values)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    extra = ["--plan", "features/kpi-board/PLAN.md"] if plan else None
    run_look(project, "claude", images, extra=extra)
    run_look(project, "claude", images, extra=extra)
    old = git(project, "rev-parse", "HEAD").strip()
    (project / "notes.txt").write_text("a change that the reviewer never reads\n")
    commit(project, "unrelated change")
    return images, old, git(project, "rev-parse", "HEAD").strip()


def test_a_clean_look_record_carries_to_a_new_head_with_the_same_reviewer_inputs(
    tmp_path: Path, project: Path
) -> None:
    import look_records

    _, old, new = clean_look_then_new_head(tmp_path, project, plan=True)
    plan_file = project / "features/kpi-board/PLAN.md"
    plan_file.write_text(full_plan("A KPI board with one card.", ux="Surface: New — x"))
    commit(project, "the plan changes outside its scope")
    new = git(project, "rev-parse", "HEAD").strip()
    found = look_records.records_for(project, new)
    assert [record["outcome"] for record in found] == ["clean"]
    assert found[0]["carried_from"] == old
    digest = hashlib.sha256(plan_file.read_bytes()).hexdigest()
    assert found[0]["plan_sha256"] == digest


@pytest.mark.parametrize("change", ["design", "plan scope", "ring boxes", "findings"])
def test_a_look_record_does_not_carry_when_one_reviewer_input_changed(
    tmp_path: Path, project: Path, change: str
) -> None:
    import look
    import look_records
    import ui_measure

    images, old, _ = clean_look_then_new_head(tmp_path, project, plan=True)
    if change == "design":
        (project / "DESIGN.md").write_text("# Design\n\n## Overview\nBrand navy.\n")
    elif change == "plan scope":
        plan_file = project / "features/kpi-board/PLAN.md"
        plan_file.write_text(full_plan("A KPI board with two cards."))
    elif change == "ring boxes":
        box = {"x": 1, "y": 2, "w": 30, "h": 40}
        ui_measure.write_record(project, images[0], 1280, [], "/kpi", ring_boxes=[box])
    else:
        hashes = [hashlib.sha256(image.read_bytes()).hexdigest() for image in images]
        path = look.record_path(project, old, hashes)
        record = json.loads(path.read_text())
        record["outcome"] = "findings"
        path.write_text(json.dumps(record))
    (project / "notes.txt").write_text(f"{change}\n")
    commit(project, f"change: {change}")
    new = git(project, "rev-parse", "HEAD").strip()
    assert look_records.records_for(project, new) == []


def test_an_old_format_record_never_covers_and_a_new_format_record_still_does(
    tmp_path: Path, project: Path
) -> None:
    import look

    images, old, _ = clean_look_then_new_head(tmp_path, project)
    new_format = json.loads(
        look.record_path(
            project, old, [hashlib.sha256(images[0].read_bytes()).hexdigest()]
        ).read_text()
    )
    foreign = [hashlib.sha256(bytes([n])).hexdigest() for n in range(3)]
    old_format = {
        **new_format,
        "head": "1" * 40,
        "images": [
            {"name": f"image-{n}.png", "sha256": digest, "read": True, "read_at": "t"}
            for n, digest in enumerate(foreign)
        ],
    }
    path = look.record_path(project, "1" * 40, foreign)
    path.write_text(json.dumps(old_format))
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    log.unlink()
    record = run_look(project, "claude", images)
    assert not log.exists()
    assert [item.get("carried_from") for item in listed(record, "images")] == [old]


def test_a_carried_record_backs_the_new_head_in_ship_and_in_the_local_proof(
    tmp_path: Path, project: Path
) -> None:
    import local_ui_proof
    import look
    import look_records
    import ui_proof

    images, _, new = clean_look_then_new_head(
        tmp_path, project, plan=True, measured=True
    )
    after = [image.read_bytes() for image in images]
    plan_rel = "features/kpi-board/PLAN.md"
    digest = look.plan_scope(project, Path(plan_rel), new)[2]
    block = look.block_text(look_records.records_for(project, new)[0])
    assert ui_proof.look_problem(project, new, block, after, plan_rel, digest) is None
    opened = [{hashlib.sha256(data).hexdigest() for data in after}]
    assert (
        local_ui_proof._local_look_problem(
            project, project, new, opened, False, 0, lambda _: None
        )
        is None
    )

    problem = ui_proof.look_problem(
        project, new, block, [PNG + b"another image"], plan_rel, digest
    )
    assert problem is not None and "does not cover the After image" in problem


def test_a_carried_record_reads_the_browser_records_of_the_evidence_checkout(
    tmp_path: Path, project: Path
) -> None:
    import look_records

    _, _, new = clean_look_then_new_head(tmp_path, project, plan=True, measured=True)
    snapshot = tmp_path / "snapshot"
    git(project, "worktree", "add", "-q", str(snapshot), new)
    assert [
        r["head"] for _, r in look_records.record_files(snapshot, new, project)
    ] == [new]
    assert look_records.record_files(snapshot, new, snapshot) == []


def findings_answer(images: int, rule: str, text: str) -> str:
    rules = [
        f"- {name}: {f'Fail — image-1.png: {text} Fix: change it.' if name == rule else 'Pass — looked at it'}"
        for name, _ in usability_rules()
    ]
    details = [f"Image image-{n}.png: a card" for n in range(1, images + 1)]
    return "\n".join([*rules, *details, "VERDICT: findings"])


def two_images_with_a_clean_look_of_the_first(
    tmp_path: Path, project: Path
) -> tuple[list[Path], str]:
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    images = make_images(project, 2)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", images[:1])
    run_look(project, "claude", images[:1])
    old = git(project, "rev-parse", "HEAD").strip()
    (project / "notes.txt").write_text("a change that the reviewer never reads\n")
    commit(project, "unrelated change")
    return images, old


def test_an_unchanged_image_is_not_sent_to_the_reviewer_again(
    tmp_path: Path, project: Path
) -> None:
    images, old = two_images_with_a_clean_look_of_the_first(tmp_path, project)
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    record = run_look(project, "claude", images)
    sent = [name for name in json.loads(log.read_text())["files"] if "image-" in name]
    assert sent == ["image-1.png"]
    assert record["outcome"] == "clean"
    listed_images = listed(record, "images")
    assert [item["sha256"] for item in listed_images] == [
        hashlib.sha256(image.read_bytes()).hexdigest() for image in images
    ]
    assert [item.get("carried_from") for item in listed_images] == [old, None]
    assert all(item["read"] is True for item in listed_images)


def test_a_run_whose_images_are_all_unchanged_does_not_start_the_reviewer(
    tmp_path: Path, project: Path
) -> None:
    images, old = two_images_with_a_clean_look_of_the_first(tmp_path, project)
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", images)
    middle = git(project, "rev-parse", "HEAD").strip()
    log.unlink()
    (project / "notes.txt").write_text("another change\n")
    commit(project, "another unrelated change")
    record = run_look(project, "claude", images[:1])
    assert not log.exists()
    assert record["outcome"] == "clean"
    assert middle != old
    assert [item.get("carried_from") for item in listed(record, "images")] == [middle]


def a_look_that_found_the_badge_fault(tmp_path: Path, project: Path) -> list[Path]:
    """One image that a first look run failed on Alignment."""
    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    images = make_images(project, 1)
    install_agent(
        tmp_path,
        "claude",
        1,
        findings_answer(1, "Alignment", "merge badge and meta into one line"),
    )
    run_look(project, "claude", images)
    return images


def test_the_prompt_lists_an_earlier_fail_without_calling_it_fixed(
    tmp_path: Path, project: Path
) -> None:
    images = a_look_that_found_the_badge_fault(tmp_path, project)
    images[0].write_bytes(PNG + b"badge and meta on one line")
    (project / "notes.txt").write_text("the image changed\n")
    commit(project, "change the image")
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", images)
    prompt = prompt_text(log)
    assert "Alignment: Fail — image-1.png: merge badge and meta into one line" in prompt
    assert "earlier look findings" in prompt.lower()
    assert "fixed" not in prompt.lower()
    assert "never ask to undo an earlier fix" in prompt.lower()


def answer_with_rechecks(fails: dict[str, str], rechecks: list[str]) -> str:
    rules = [
        f"- {name}: {f'Fail — {fails[name]} Fix: change it.' if name in fails else 'Pass — looked at it'}"
        for name, _ in usability_rules()
    ]
    verdict = "findings" if fails else "clean"
    detail = "Image image-1.png: a card"
    return "\n".join([*rules, detail, *rechecks, f"VERDICT: {verdict}"])


@pytest.mark.parametrize("edit", ["image bytes", "design", "nothing"])
def test_each_earlier_fail_is_listed_for_a_recheck_and_never_called_fixed(
    tmp_path: Path, project: Path, edit: str
) -> None:
    images = a_look_that_found_the_badge_fault(tmp_path, project)
    if edit == "image bytes":
        images[0].write_bytes(PNG + b"badge and meta on one line")
    if edit == "design":
        (project / "DESIGN.md").write_text("# Design\n\n## Overview\nBrand navy.\n")
    (project / "notes.txt").write_text(f"change: {edit}\n")
    commit(project, f"change: {edit}")
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", images)
    prompt = prompt_text(log)
    assert "R1: Alignment: Fail — image-1.png: merge badge and meta" in prompt
    assert "(frames: image-1.png)" in prompt
    assert "fixed" not in prompt.lower()


@pytest.mark.parametrize(
    ("lines", "alignment", "outcome", "reason"),
    [
        ([], "Pass", "not done", "skipped Recheck R1"),
        (
            ["Recheck R1: gone. image-1.png: the badge sits in the title"],
            "Pass",
            "clean",
            "",
        ),
        (["Recheck R1: gone."], "Pass", "not done", "names no frame"),
        (["Recheck R1: gone. image-7.png: x"], "Pass", "not done", "names no frame"),
        (
            ["Recheck R1: still shown. image-1.png: badge"],
            "Pass",
            "not done",
            "not a Fail",
        ),
        (["Recheck R1: still shown. image-1.png: badge"], "Fail", "findings", ""),
        (
            ["Recheck R1: maybe. image-1.png: badge"],
            "Pass",
            "not done",
            "skipped Recheck R1",
        ),
    ],
)
def test_each_earlier_fail_is_rechecked_one_by_one(
    tmp_path: Path,
    project: Path,
    lines: list[str],
    alignment: str,
    outcome: str,
    reason: str,
) -> None:
    images = a_look_that_found_the_badge_fault(tmp_path, project)
    (project / "notes.txt").write_text("a change\n")
    commit(project, "a change")
    fails = (
        {"Alignment": "image-1.png: merge badge and meta into one line"}
        if alignment == "Fail"
        else {}
    )
    install_agent(tmp_path, "claude", 1, answer_with_rechecks(fails, lines))
    record = run_look(project, "claude", images)
    assert str(record["outcome"]).startswith(outcome)
    assert reason in str(record["outcome"])
    if outcome != "not done":
        assert record["rechecks"] == [line.replace("Recheck ", "") for line in lines]


def test_a_later_clean_verdict_ends_the_recheck_list(
    tmp_path: Path, project: Path
) -> None:
    images = a_look_that_found_the_badge_fault(tmp_path, project)
    (project / "DESIGN.md").write_text("# Design\n\n## Overview\nBrand navy.\n")
    commit(project, "design")
    gone = ["Recheck R1: gone. image-1.png: merged"]
    install_agent(tmp_path, "claude", 1, answer_with_rechecks({}, gone))
    assert run_look(project, "claude", images)["outcome"] == "clean"
    (project / "DESIGN.md").write_text("# Design\n\n## Overview\nBrand green.\n")
    commit(project, "design again")
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", images)
    assert "earlier look findings" not in prompt_text(log).lower()


def test_a_run_that_holds_back_images_tells_the_reviewer_and_all_forces_a_full_review(
    tmp_path: Path, project: Path
) -> None:
    images, _ = two_images_with_a_clean_look_of_the_first(tmp_path, project)
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", images)
    prompt = prompt_text(log)
    assert "holds back 1 unchanged image" in prompt
    assert "not shown" in prompt

    (project / "notes.txt").write_text("another change\n")
    commit(project, "another unrelated change")
    log = install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "claude", images, extra=["--all"])
    sent = [name for name in json.loads(log.read_text())["files"] if "image-" in name]
    assert sent == ["image-1.png", "image-2.png"]


def rebased_clean_look(tmp_path: Path, project: Path) -> tuple[list[Path], str, str]:
    """A clean look at a head of branch `work`, then a rebase of `work` onto a moved base; returns the images, the old head and the rebased head."""
    base = git(project, "branch", "--show-current").strip()
    git(project, "checkout", "-q", "-b", "work")
    images, old, new = clean_look_then_new_head(
        tmp_path, project, plan=True, measured=True
    )
    git(project, "checkout", "-q", base)
    (project / "base.txt").write_text("the base moves on\n")
    commit(project, "base change")
    git(project, "checkout", "-q", "work")
    git(project, "rebase", "-q", base)
    rebased = git(project, "rev-parse", "HEAD").strip()
    assert rebased != new
    return images, old, rebased


def push_copy(tmp_path: Path, project: Path, head: str) -> Path:
    copy = tmp_path / "push-copy"
    git(project, "worktree", "add", "-q", "--detach", str(copy), head)
    return copy


def test_a_clean_look_record_carries_to_the_rebased_head_of_its_branch(
    tmp_path: Path, project: Path
) -> None:
    import look
    import look_records
    import ui_proof

    images, old, rebased = rebased_clean_look(tmp_path, project)
    found = look_records.records_for(project, rebased)
    assert [record["carried_from"] for record in found] == [old]
    after = [image.read_bytes() for image in images]
    plan_rel = "features/kpi-board/PLAN.md"
    digest = look.plan_scope(project, Path(plan_rel), rebased)[2]
    block = look.block_text(found[0])
    assert (
        ui_proof.look_problem(project, rebased, block, after, plan_rel, digest) is None
    )


def test_a_clean_look_record_carries_to_the_detached_push_copy_after_a_rebase(
    tmp_path: Path, project: Path
) -> None:
    import look_records

    _, old, rebased = rebased_clean_look(tmp_path, project)
    copy = push_copy(tmp_path, project, rebased)
    found = look_records.record_files(copy, rebased, project)
    assert [record["carried_from"] for _, record in found] == [old]


def test_a_look_record_carries_when_a_rebased_branch_is_pushed_by_name_from_another_checkout(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look_records
    from push_text import PUSH_REF

    base = git(project, "branch", "--show-current").strip()
    _, old, rebased = rebased_clean_look(tmp_path, project)
    git(project, "checkout", "-q", base)
    copy = push_copy(tmp_path, project, rebased)
    assert look_records.record_files(copy, rebased, project) == []
    monkeypatch.setenv(PUSH_REF, "refs/heads/work")
    found = look_records.record_files(copy, rebased, project)
    assert [record["carried_from"] for _, record in found] == [old]


def test_a_look_record_of_an_ancestor_commit_carries_without_any_reflog_of_the_branch(
    tmp_path: Path, project: Path
) -> None:
    import look_records

    base = git(project, "branch", "--show-current").strip()
    git(project, "checkout", "-q", "-b", "work")
    _, old, new = clean_look_then_new_head(tmp_path, project, plan=True, measured=True)
    git(project, "checkout", "-q", base)
    copy = push_copy(tmp_path, project, new)
    found = look_records.record_files(copy, new, project)
    assert [record["carried_from"] for _, record in found] == [old]


def test_a_look_record_of_a_pruned_commit_does_not_stop_the_batched_check(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look_records

    _, old, rebased = rebased_clean_look(tmp_path, project)
    valid = next(
        path
        for path in look_records._record_paths(project)
        if path.stem.startswith(old)
    )
    pruned = valid.with_name("1" * 40 + "-" + valid.stem.rpartition("-")[2] + ".json")
    pruned.write_text(valid.read_text())
    calls: list[tuple[str, ...]] = []
    real = look_records.git_text

    def counting(root: Path, *arguments: str) -> str:
        calls.append(arguments)
        return real(root, *arguments)

    monkeypatch.setattr(look_records, "git_text", counting)

    def one_merge_base_per_owner(*_: object) -> bool:
        pytest.fail("one merge-base per owner")

    monkeypatch.setattr(look_records, "on_branch", one_merge_base_per_owner)
    copy = push_copy(tmp_path, project, rebased)
    found = look_records.record_files(copy, rebased, project)
    assert [record["carried_from"] for _, record in found] == [old]
    assert len([call for call in calls if call[0] == "rev-list"]) == 1


def test_the_push_copy_environment_names_the_pushed_local_ref(
    tmp_path: Path, project: Path
) -> None:
    from push_text import PUSH_REF
    from ship_actions import snapshot

    head = git(project, "rev-parse", "HEAD").strip()
    environment: dict[str, str] = {}
    with snapshot(project, head, environment, False, "refs/heads/work"):
        assert environment[PUSH_REF] == "refs/heads/work"


def test_a_look_record_of_another_branch_does_not_carry(
    tmp_path: Path, project: Path
) -> None:
    import look_records

    base = git(project, "branch", "--show-current").strip()
    git(project, "checkout", "-q", "-b", "other")
    clean_look_then_new_head(tmp_path, project, plan=True)
    git(project, "checkout", "-q", base)
    git(project, "checkout", "-q", "-b", "work")
    (project / "work.txt").write_text("a change of another branch\n")
    commit(project, "work change")
    head = git(project, "rev-parse", "HEAD").strip()
    assert look_records.records_for(project, head) == []


PAIRS = [("image-1.png", "desktop.png", "aa"), ("image-2.png", "tablet.png", "bb")]
TABLET = {"name": "image-1.png", "file": "tablet.png"}
DESKTOP = {"name": "image-2.png", "file": "desktop.png"}
CARRIED = {"name": "image-3.png", "file": "phone.png", "carried_from": "0" * 40}


def earlier_texts(
    project: Path,
    images: list[dict[str, str]],
    fail: str,
    pairs: list[tuple[str, str, str]] = PAIRS,
) -> list[str]:
    """The listed texts of a findings record's Fail line `fail`, read at the next head; `pairs` gives this run's pictures, by default image-1.png (desktop) and image-2.png (tablet)."""
    import look
    import look_records
    import ui_proof
    from test_look import judged_rule_names, next_head

    rule = judged_rule_names()[0]
    head = git(project, "rev-parse", "HEAD").strip()
    path = look.record_path(project, head, ["aa"])
    path.parent.mkdir(parents=True, exist_ok=True)
    line = f"{rule}: Fail — {fail}"
    path.write_text(
        json.dumps(
            {"head": head, "outcome": "findings", "images": images, "rules": [line]}
        )
    )
    next_head(project)
    new_head = git(project, "rev-parse", "HEAD").strip()
    found, _ = look_records.earlier_findings(
        project,
        new_head,
        pairs,
        [rule],
        {},
        [record for _, record in ui_proof.browser_record_files(project)],
    )
    return [text for _, text in found]


def frame_fields(text: str) -> list[str]:
    from look_answer import fail_parts, part_item

    return [item.frame for part in fail_parts(text)[0] if (item := part_item(part)[1])]


def test_an_earlier_fail_item_follows_its_picture_when_the_frames_reorder(
    project: Path,
) -> None:
    (text,) = earlier_texts(
        project, [TABLET, DESKTOP], "image-1.png : a tablet flaw Fix: change it."
    )
    assert "image-2.png : a tablet flaw Fix: change it." in text
    assert "image-1.png :" not in text


def test_an_earlier_fail_line_keeps_the_fix_part_and_the_element_words(
    project: Path,
) -> None:
    fail = (
        'image-1.png: image-3.png [size] Fix: show "image-3.png: '
        'upload failed" instead.'
    )
    (text,) = earlier_texts(project, [TABLET, DESKTOP], fail)
    assert "image-2.png: image-3.png [size] Fix:" in text
    assert 'Fix: show "image-3.png: upload failed" instead.' in text


def test_an_earlier_fail_item_with_a_frame_the_record_does_not_know_names_no_picture(
    project: Path,
) -> None:
    fail = "image-1.png: a tablet flaw; image-3.png: a lost flaw Fix: change it."
    (text,) = earlier_texts(project, [TABLET, DESKTOP, CARRIED], fail)
    import look_records

    assert frame_fields(text) == ["image-2.png", look_records.UNKNOWN_FRAME]
    shown = look_records.shown_line(text)
    assert "image-2.png: a tablet flaw; an earlier picture: a lost flaw" in shown
    assert "image-3.png" not in shown


def test_an_earlier_finding_of_one_route_is_not_carried_to_another_route_of_the_same_name(
    tmp_path: Path, project: Path
) -> None:
    from test_look import next_head
    from test_look_ends import capture
    from test_look_findings_cover import answer

    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    install_agent(tmp_path, "claude", 1, answer(1, "image-1.png: the card is cramped"))
    run_look(project, "claude", capture(project, "/leads", PNG + b"leads"))
    next_head(project)
    log = install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", capture(project, "/deals", PNG + b"deals"))
    assert "Earlier look findings" not in prompt_text(log)


def test_an_earlier_item_is_dropped_by_its_frame_field_not_by_a_file_name_in_its_element(
    project: Path,
) -> None:
    fail = "image-1.png: image-3.png [size] Fix: change it."
    desktop = [("image-1.png", "desktop.png", "aa")]
    assert earlier_texts(project, [TABLET, DESKTOP], fail, desktop) == []


def test_a_stored_prose_part_follows_its_picture_when_the_frames_reorder(
    project: Path,
) -> None:
    fail = "The Save button is clipped on image-1.png. Fix: change it."
    (text,) = earlier_texts(project, [TABLET, DESKTOP], fail)
    assert "The Save button is clipped on image-2.png. Fix: change it." in text


def test_an_old_record_with_no_route_follows_its_file_name_when_the_pictures_reorder(
    project: Path,
) -> None:
    import ui_measure

    pairs = []
    for number, name in enumerate(("desktop.png", "tablet.png"), 1):
        image = project / ".hard-eng/browser" / name
        image.parent.mkdir(parents=True, exist_ok=True)
        image.write_bytes(name.encode())
        ui_measure.write_record(project, image, 390 * number, [], "/leads")
        digest = hashlib.sha256(image.read_bytes()).hexdigest()
        pairs.append((f"image-{number}.png", name, digest))
    fail = "The Save button is clipped on image-1.png. Fix: change it."
    (text,) = earlier_texts(project, [TABLET, DESKTOP], fail, pairs)
    assert "clipped on image-2.png. Fix: change it." in text


def captured_pairs(
    project: Path, captures: list[tuple[str, str, bytes]]
) -> list[tuple[str, str, str]]:
    """The pictures of a run, (frame name, file name, digest) each, with a capture record of the given route for every file."""
    import ui_measure

    pairs = []
    for number, (name, route, data) in enumerate(captures, 1):
        image = project / ".hard-eng/browser" / name
        image.parent.mkdir(parents=True, exist_ok=True)
        image.write_bytes(data)
        ui_measure.write_record(project, image, 390, [], route)
        pairs.append((f"image-{number}.png", name, hashlib.sha256(data).hexdigest()))
    return pairs


def test_two_routes_with_the_same_picture_bytes_keep_their_own_earlier_finding(
    project: Path,
) -> None:
    pairs = captured_pairs(
        project, [("a.png", "/leads", b"empty"), ("b.png", "/deals", b"empty")]
    )
    leads = {"name": "image-1.png", "file": "a.png", "picture": "a.png /leads"}
    deals = {"name": "image-2.png", "file": "b.png", "picture": "b.png /deals"}
    (text,) = earlier_texts(project, [leads, deals], "image-1.png: a flaw", pairs)
    assert "image-1.png: a flaw" in text


def test_a_bare_stored_picture_follows_its_file_name_when_the_capture_has_a_route(
    project: Path,
) -> None:
    pairs = captured_pairs(project, [("tablet.png", "/leads", b"tablet")])
    stored = {"name": "image-1.png", "file": "tablet.png", "picture": "tablet.png"}
    (text,) = earlier_texts(project, [stored], "image-1.png: a flaw", pairs)
    assert "image-1.png: a flaw" in text


def test_one_review_step_reads_the_capture_records_once_for_the_earlier_findings_and_the_ends(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import sys

    import ui_proof
    from test_look_ends import capture

    (project / ".gitignore").write_text(".hard-eng/\n")
    commit(project, "inputs")
    reads: list[str] = []
    real = ui_proof.browser_record_files

    def counted(root: Path) -> list[tuple[Path, dict[str, object]]]:
        caller = sys._getframe(1).f_code.co_name
        if caller in {"review", "ends_of", "picture_ids", "earlier_findings"}:
            reads.append(caller)
        return real(root)

    monkeypatch.setattr(ui_proof, "browser_record_files", counted)
    install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", capture(project, "/leads", PNG + b"leads"))
    assert reads == ["review"]
