"""An image whose measure record at the head holds findings is not sent to the reviewer: code writes its Fails, and it gets no read."""

import json
from pathlib import Path

import pytest
import ui_measure
from conftest import git
from test_look import good_answer, install_agent, look_project, next_head, run_look
from test_look_proof_kinds import captures, prompt_of, stored

project = pytest.fixture(look_project)
TOO_SMALL: list[dict[str, object]] = [{"rule": "text-size", "at": "DD-48230"}]
NEW_FINDINGS = [
    pytest.param(
        {"rule": "label", "at": "button.save", "check": "button-name"},
        id="a removed aria-label",
    ),
    pytest.param(
        {"rule": "heading-hierarchy", "at": "h3.title", "px": 18, "weight": 600},
        id="a changed heading level",
    ),
    pytest.param(
        {"rule": "text-size", "at": "DD-99999"}, id="the same rule on another element"
    ),
]


def entries(record: dict[str, object]) -> dict[str, dict[str, object]]:
    images = record["images"]
    assert isinstance(images, list)
    return {str(item["file"]): item for item in images}


def capture_all(
    project: Path, images: list[Path], found: list[dict[str, object]]
) -> None:
    for image, width in zip(images, (390, 768, 1280), strict=True):
        ui_measure.write_record(project, image, width, found, "/home")


def test_only_the_images_without_findings_reach_the_reviewer(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    images = captures(project)
    ui_measure.write_record(project, images[0], 390, TOO_SMALL, "/home")
    log = install_agent(tmp_path, "claude", 2, good_answer(2))
    record = run_look(project, "codex", images)
    prompt = prompt_of(log)
    assert "reader: image-1.png, image-2.png. Judge" in prompt
    assert "image-3.png" not in prompt
    assert record["outcome"] == "findings"
    assert "text-size" in stored(record)["Accessibility"]
    found = entries(record)
    assert found["home-390.png"]["read"] is False
    assert found["home-390.png"]["passes"] == []
    assert found["home-768.png"]["read"] is True
    assert "home-390.png has measure findings, so the reviewer did not get it" in (
        capsys.readouterr().out
    )


def test_a_set_where_every_image_has_findings_never_starts_the_reviewer(
    tmp_path: Path, project: Path
) -> None:
    images = captures(project)
    capture_all(project, images, TOO_SMALL)
    log = install_agent(tmp_path, "claude", 3, good_answer(3))
    record = run_look(project, "codex", images)
    assert not log.exists()
    assert record["outcome"] == "findings"
    assert record["reviewer"] == "code"
    assert all(item["read"] is False for item in entries(record).values())
    assert stored(record)["Widths"].startswith("Widths: Fail — measured:")
    assert stored(record)["Spacing"].startswith("Spacing: N/A — not read:")


def test_a_code_only_record_is_a_plain_refusal_in_both_proof_readers(
    tmp_path: Path, project: Path
) -> None:
    import local_ui_proof
    import look
    import ui_proof

    images = captures(project)
    capture_all(project, images, TOO_SMALL)
    install_agent(tmp_path, "claude", 3, good_answer(3))
    head = str(run_look(project, "codex", images)["head"])
    after = [image.read_bytes() for image in images]
    hashes = [{look.sha256(data)} for data in after]
    shipped = ui_proof.look_problem(project, head, "", after)
    local = local_ui_proof._local_look_problem(
        project, project, head, hashes, False, 0, lambda _: None
    )
    for message in (shipped, local):
        assert message == (
            f"Look review: the record for {head[:12]} is findings; fix the screen and run `look` again"
        )


def spaced(images: int, frame: str) -> str:
    """An answer with one judgement Fail of the Spacing rule on this frame."""
    return good_answer(images).replace(
        "- Spacing: Pass — looked at it",
        f"- Spacing: Fail — {frame}: the badge touches the row edge [judgement] Fix: pad it.",
    )


def skipped_then_read(
    tmp_path: Path, project: Path, answer: str
) -> tuple[Path, dict[str, object]]:
    """A run where every image has findings, then a run at the next head after the fix, with this answer."""
    images = captures(project)
    capture_all(project, images, TOO_SMALL)
    install_agent(tmp_path, "claude", 3, good_answer(3))
    run_look(project, "codex", images)
    next_head(project)
    capture_all(project, images, [])
    log = install_agent(tmp_path, "claude", 3, answer)
    return log, run_look(project, "codex", images)


def test_a_skipped_image_is_sent_once_its_findings_are_fixed(
    tmp_path: Path, project: Path
) -> None:
    log, record = skipped_then_read(tmp_path, project, good_answer(3))
    assert "reader: image-1.png, image-2.png, image-3.png. Judge" in prompt_of(log)
    assert record["outcome"] == "clean"
    assert all(item["read"] is True for item in entries(record).values())


def recapture(
    project: Path, images: list[Path], first: list[dict[str, object]]
) -> None:
    for image, width in zip(images, (390, 768, 1280), strict=True):
        found = first if width == 390 else []
        ui_measure.write_record(project, image, width, found, "/home")


def test_an_earlier_reviewer_fail_is_rechecked_after_a_skipped_run(
    tmp_path: Path, project: Path
) -> None:
    images = captures(project)
    install_agent(tmp_path, "claude", 3, spaced(3, "image-1.png"))
    assert run_look(project, "codex", images)["outcome"] == "findings"
    next_head(project)
    recapture(project, images, TOO_SMALL)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "codex", images)
    next_head(project)
    recapture(project, images, [])
    log = install_agent(tmp_path, "claude", 3, good_answer(3))
    run_look(project, "codex", images)
    assert "the badge touches the row edge" in prompt_of(log)


def test_a_skipped_image_first_leaves_the_frames_of_the_sent_images_in_place(
    tmp_path: Path, project: Path
) -> None:
    import look
    import look_dispute

    images = captures(project)
    recapture(project, images, TOO_SMALL)
    install_agent(tmp_path, "claude", 2, spaced(2, "image-1.png"))
    record = run_look(project, "codex", images)
    found = entries(record)
    assert found["home-768.png"]["name"] == "image-1.png"
    assert found["home-768.png"]["passes"] == []
    assert found["home-1280.png"]["passes"] == [record["head"]]
    passed = [(image, look.sha256(image.read_bytes())) for image in images]
    assert look_dispute.image_of(record, "image-1.png", passed)[0] == images[1]


def test_the_first_read_after_a_skipped_run_is_the_open_read(
    tmp_path: Path, project: Path
) -> None:
    record = skipped_then_read(tmp_path, project, spaced(3, "image-2.png"))[1]
    assert record["outcome"] == "findings"
    assert "not_counted" not in record
    assert "the badge touches the row edge" in stored(record)["Spacing"]


def test_only_a_finished_reviewer_read_replaces_the_timed_look_run(
    tmp_path: Path, project: Path
) -> None:
    import ship_status

    ship_status.record_step(project, "look", 412.0)
    images = captures(project)
    capture_all(project, images, TOO_SMALL)
    run_look(project, "codex", images)
    assert ship_status.recorded(project)["look"] == 412.0
    next_head(project)
    capture_all(project, images, [])
    install_agent(tmp_path, "claude", 1, good_answer(3))
    assert str(run_look(project, "codex", images)["outcome"]).startswith("not done")
    assert ship_status.recorded(project)["look"] == 412.0
    install_agent(tmp_path, "claude", 3, good_answer(3))
    assert run_look(project, "codex", images, ["--all"])["outcome"] == "clean"
    assert ship_status.recorded(project)["look"] != 412.0


def old_pages(
    project: Path,
    found: list[dict[str, object]],
    *,
    base: bool = True,
    recorded: list[dict[str, object]] | None = None,
) -> list[Path]:
    """The three pages of `captures` with these findings at the head, and, when `base`, byte-equal copies captured from the clean branch point with `recorded` as their findings, or these findings when `recorded` is None."""
    from test_look_ends import branch_off

    branch_off(project)
    images = captures(project)
    if base:
        for image, width in zip(images, (390, 768, 1280), strict=True):
            before = image.with_name(f"before-{width}.png")
            before.write_bytes(image.read_bytes())
            ui_measure.write_record(
                project, before, width, found if recorded is None else recorded, "/home"
            )
    next_head(project)
    capture_all(project, images, found)
    return images


def test_a_picture_with_old_findings_and_the_bytes_of_a_base_capture_gets_a_read(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    images = old_pages(project, TOO_SMALL)
    log = install_agent(tmp_path, "claude", 3, good_answer(3))
    record = run_look(project, "codex", images)
    assert "reader: image-1.png, image-2.png, image-3.png. Judge" in prompt_of(log)
    assert record["outcome"] == "clean"
    assert all(item["read"] is True for item in entries(record).values())
    shown = capsys.readouterr().out
    for name in ("home-390.png", "home-768.png", "home-1280.png"):
        assert f"{name} has measure findings that are old" in shown
    assert "reviewer did not get it" not in shown
    from test_look_full_read import look_problem_at

    assert look_problem_at(project, images, str(record["head"])) is None


@pytest.mark.parametrize("new", NEW_FINDINGS)
def test_a_picture_with_a_finding_that_its_base_capture_did_not_record_still_fails(
    tmp_path: Path, project: Path, new: dict[str, object]
) -> None:
    images = old_pages(project, [*TOO_SMALL, new], recorded=TOO_SMALL)
    assert_none_read(tmp_path, project, images)


OLD_AXE: dict[str, object] = {
    "rule": "contrast",
    "at": "button.bg-blue-600",
    "check": "color-contrast",
}
SWAPPED_AXE = {**OLD_AXE, "at": "button.bg-primary"}
EXTRA_AXE = [
    pytest.param([OLD_AXE, OLD_AXE], id="a second element with the same selector"),
    pytest.param(
        [SWAPPED_AXE, {**OLD_AXE, "at": "a.link"}],
        id="a second element with another selector",
    ),
]


def test_an_axe_finding_whose_class_selector_changed_stays_old(
    tmp_path: Path, project: Path
) -> None:
    images = old_pages(project, [SWAPPED_AXE], recorded=[OLD_AXE])
    install_agent(tmp_path, "claude", 3, good_answer(3))
    assert run_look(project, "codex", images)["outcome"] == "clean"


@pytest.mark.parametrize("found", EXTRA_AXE)
def test_a_second_element_with_the_same_axe_check_is_new(
    tmp_path: Path, project: Path, found: list[dict[str, object]]
) -> None:
    images = old_pages(project, found, recorded=[OLD_AXE])
    assert_none_read(tmp_path, project, images)


def test_the_measured_line_counts_the_old_findings_and_the_pictures(
    tmp_path: Path, project: Path
) -> None:
    two: list[dict[str, object]] = [*TOO_SMALL, {"rule": "tap-size", "at": "DD-2"}]
    images = old_pages(project, two)
    install_agent(tmp_path, "claude", 3, good_answer(3))
    record = run_look(project, "codex", images)
    lines = [line for line in stored(record).values() if "do not count" in line]
    assert lines
    assert all("6 old findings on 3 pictures do not count" in line for line in lines)


def test_a_changed_picture_keeps_the_findings_its_base_capture_records_old(
    tmp_path: Path, project: Path
) -> None:
    images = old_pages(project, TOO_SMALL)
    images[0].write_bytes(images[0].read_bytes() + b"x")
    capture_all(project, images, TOO_SMALL)
    install_agent(tmp_path, "claude", 3, good_answer(3))
    record = run_look(project, "codex", images)
    assert record["outcome"] == "clean"
    assert entries(record)["home-390.png"]["read"] is True


def test_a_changed_picture_whose_base_capture_shows_another_page_still_fails(
    tmp_path: Path, project: Path
) -> None:
    images = old_pages(project, TOO_SMALL)
    for path in images[0].parent.glob("before-*.json"):
        path.write_text(json.dumps({**json.loads(path.read_text()), "route": "/other"}))
    images[0].write_bytes(images[0].read_bytes() + b"x")
    capture_all(project, images, TOO_SMALL)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    record = run_look(project, "codex", images)
    assert record["outcome"] == "findings"
    assert entries(record)["home-390.png"]["read"] is False


def assert_none_read(tmp_path: Path, project: Path, images: list[Path]) -> None:
    """A look of these images ends in findings and the reviewer reads none of them."""
    install_agent(tmp_path, "claude", 3, good_answer(3))
    record = run_look(project, "codex", images)
    assert record["outcome"] == "findings"
    assert all(item["read"] is False for item in entries(record).values())


def test_a_base_capture_from_a_dirty_checkout_does_not_count(
    tmp_path: Path, project: Path
) -> None:
    images = old_pages(project, TOO_SMALL)
    for path in images[0].parent.glob("before-*.json"):
        saved = json.loads(path.read_text())
        path.write_text(json.dumps({**saved, "dirty": True}))
    assert_none_read(tmp_path, project, images)


def test_a_picture_with_no_base_capture_still_fails_on_its_findings(
    tmp_path: Path, project: Path
) -> None:
    images = old_pages(project, TOO_SMALL, base=False)
    assert_none_read(tmp_path, project, images)


def test_a_head_with_no_branch_point_keeps_the_rule_for_old_findings(
    tmp_path: Path, project: Path
) -> None:
    images = captures(project)
    for image, width in zip(images, (390, 768, 1280), strict=True):
        before = image.with_name(f"before-{width}.png")
        before.write_bytes(image.read_bytes())
        ui_measure.write_record(project, before, width, TOO_SMALL, "/home")
    next_head(project)
    capture_all(project, images, TOO_SMALL)
    assert_none_read(tmp_path, project, images)


def test_a_findings_record_of_an_earlier_head_does_not_block_the_read_of_old_findings(
    tmp_path: Path, project: Path
) -> None:
    images = old_pages(project, TOO_SMALL, base=False)
    install_agent(tmp_path, "claude", 3, good_answer(3))
    assert run_look(project, "codex", images)["outcome"] == "findings"
    base = git(project, "rev-parse", "origin/main").strip()
    for image, width in zip(images, (390, 768, 1280), strict=True):
        before = image.with_name(f"before-{width}.png")
        before.write_bytes(image.read_bytes())
        record = ui_measure.write_record(project, before, width, TOO_SMALL, "/home")
        record.write_text(
            json.dumps({**json.loads(record.read_text()), "commit": base})
        )
    next_head(project)
    capture_all(project, images, TOO_SMALL)
    install_agent(tmp_path, "claude", 3, good_answer(3))
    assert run_look(project, "codex", images)["outcome"] == "clean"


def test_a_measured_item_of_the_reviewer_still_counts_on_a_picture_with_old_findings(
    tmp_path: Path, project: Path
) -> None:
    images = old_pages(project, TOO_SMALL)
    ui_measure.write_record(
        project,
        images[0],
        390,
        TOO_SMALL,
        "/home",
        measured={"radii": [{"at": "Go", "px": 0}]},
    )
    squared = good_answer(3).replace(
        "- Alignment: Pass — looked at it",
        "- Alignment: Fail — image-1.png: Go [radius] square corners Fix: round it.",
    )
    install_agent(tmp_path, "claude", 3, squared)
    record = run_look(project, "codex", images)
    assert entries(record)["home-390.png"]["read"] is True
    assert record["outcome"] == "findings"
    assert "Go [radius]" in stored(record)["Alignment"]


def refusal_lines(out: str, image: Path) -> list[str]:
    said = f"{image.name} has measure findings, so the reviewer did not get it"
    return [line for line in out.splitlines() if said in line]


def test_look_prints_the_reason_for_each_refused_picture(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    images = old_pages(project, TOO_SMALL, base=False)
    assert_none_read(tmp_path, project, images)
    out = capsys.readouterr().out
    for image in images:
        lines = refusal_lines(out, image)
        assert len(lines) == 1
        assert "take its capture so they count as old" in lines[0]


def test_look_keeps_the_general_line_with_no_branch_point(
    tmp_path: Path, project: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    images = captures(project)
    capture_all(project, images, TOO_SMALL)
    assert_none_read(tmp_path, project, images)
    out = capsys.readouterr().out
    for image in images:
        assert [
            line.endswith("run look for its clean read.")
            for line in refusal_lines(out, image)
        ] == [True]
