"""A state whose click control the base lacks passes the push check only on a recorded failed replay of the same steps at the base, and every finding in it is new."""

import json
from pathlib import Path

import browser_states
import pytest
import ui_regress
from conftest import git
from test_local_ui_proof import clear_ci
from test_ui_quality import WIDTHS
from test_ui_regress import CUT, WHOLE, captures, every, problem, screen

URL = "http://127.0.0.1:9/account"
STEPS = [["click", "#new"], ["wait", "#step"]]
REFUSED = f"has no capture of /account at {WIDTHS[0]} px"
FIELDS: dict[str, dict[str, object]] = {
    "height": {"viewport_height": 700},
    "scripts": {"start_scripts": ["0" * 64]},
    "dirty": {"dirty": True},
}
DIGEST = "d" * 64
HIDDEN = "keeps no URL, or only the hash of its steps"


def images(root: Path, name: str, widths: tuple[int, ...] = WIDTHS) -> list[Path]:
    folder = root / ".hard-eng/browser"
    folder.mkdir(parents=True, exist_ok=True)
    return [folder / f"{name}-{width}.png" for width in widths]


def replayed(
    root: Path, name: str, url: str = URL, steps: list[list[str]] = STEPS
) -> None:
    found = images(root, name)
    for image in found:
        record = image.with_suffix(".json")
        data = json.loads(record.read_text())
        data.update(replay={"opening": "fresh"}, viewport_height=900)
        record.write_text(json.dumps(data))
    browser_states.keep_replay(found, browser_states.Page(name, url, steps))


def anchor(root: Path, base: str, url: str = URL) -> None:
    captures(root, "start", every(WHOLE))
    captures(root, "start-base", every(WHOLE), commit=base)
    for name in ("start", "start-base"):
        found = images(root, name)
        for image in found:
            record = image.with_suffix(".json")
            data = json.loads(record.read_text())
            data["replay"] = {"opening": "plain-batch"}
            record.write_text(json.dumps(data))
        browser_states.keep_replay(found, browser_states.Page(name, url, []))


def absent(
    root: Path,
    commit: str,
    *,
    widths: tuple[int, ...] = WIDTHS,
    steps: list[list[str]] | None = None,
    url: str = URL,
    step: int = 0,
    fields: dict[str, object] | None = None,
    opening: str = "fresh",
) -> None:
    found = images(root, "after-base", widths)
    for image in found:
        written = browser_states.absent_record(
            root, image, int(image.stem.rpartition("-")[2]), step, opening
        )
        record = written.with_suffix(".json")
        data = json.loads(record.read_text())
        data.update(commit=commit, dirty=False)
        data.update(fields or {})
        record.write_text(json.dumps(data))
    browser_states.keep_replay(
        found, browser_states.Page("after-base", url, steps or STEPS)
    )


def base_of(root: Path) -> str:
    return git(root, "rev-parse", "origin/main").strip()


def measured(targets: list[str] | None) -> dict[str, object]:
    record: dict[str, object] = {
        "route": "/account",
        "width": 390,
        "viewport_height": 900,
        "steps": ["click"],
    }
    if targets is not None:
        record["step_targets"] = targets
    return record


def test_a_state_absent_at_the_base_passes_the_push_check(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    replayed(root, "after")
    anchor(root, base_of(root))
    assert REFUSED in problem(root)
    absent(root, base_of(root))
    assert problem(root) == ""


LATER_CLICKS = {
    "menu": [["click", "#menu"], ["click", "#new-item"]],
    "wait": [["wait", "#app"], ["click", "#new"]],
}


@pytest.mark.parametrize("entry", LATER_CLICKS)
def test_a_plain_start_capture_anchors_a_later_absent_click(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, entry: str
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    replayed(root, "after", steps=LATER_CLICKS[entry])
    base = base_of(root)
    absent(root, base, steps=LATER_CLICKS[entry], step=1)
    assert "capture the start route" in problem(root)
    anchor(root, base)
    assert problem(root) == ""


@pytest.mark.parametrize("change", ["route", "width", "base"])
def test_a_plain_start_capture_of_another_route_width_or_no_base_does_not_anchor(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, change: str
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    replayed(root, "after", steps=LATER_CLICKS["menu"])
    base = base_of(root)
    absent(root, base, steps=LATER_CLICKS["menu"], step=1)
    anchor(root, base, url="http://127.0.0.1:9/other" if change == "route" else URL)
    dropped = {"width": ["start"], "base": ["start-base"]}.get(change, [])
    for name in dropped:
        for image in images(root, name, (WIDTHS[0],) if change == "width" else WIDTHS):
            image.unlink()
            image.with_suffix(".json").unlink()
    assert "capture the start route" in problem(root)


def test_the_state_before_an_absent_click_is_judged_only_by_its_own_capture(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    steps = LATER_CLICKS["menu"]
    replayed(root, "after", steps=steps)
    base = base_of(root)
    absent(root, base, steps=steps, step=1)
    anchor(root, base)
    assert problem(root) == ""
    captures(root, "opened", every(CUT), steps=["click"])
    captures(root, "opened-base", every(WHOLE), commit=base, steps=["click"])
    replayed(root, "opened", steps=steps[:1])
    replayed(root, "opened-base", steps=steps[:1])
    assert "the head makes a changed screen worse than the base" in problem(root)


def test_an_absent_record_without_a_matched_start_capture_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    replayed(root, "after")
    absent(root, base_of(root))
    found = problem(root)
    assert REFUSED in found
    assert (
        f"the route group has no capture of its start route at {WIDTHS[0]} px "
        "that matches a base capture" in found
    )


@pytest.mark.parametrize(
    "change",
    [
        "steps",
        "route",
        "width",
        "height",
        "scripts",
        "commit",
        "dirty",
        "wait step",
        "reused",
    ],
)
def test_an_absent_record_that_differs_does_not_open_the_exit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, change: str
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    replayed(root, "after")
    base = base_of(root)
    anchor(root, base)
    match change:
        case "steps":
            absent(root, base, steps=[["click", "#other"], ["wait", "#step"]])
        case "route":
            absent(root, base, url="http://127.0.0.1:9/other")
        case "width":
            absent(root, base, widths=WIDTHS[1:])
        case "wait step":
            absent(root, base, step=1)
        case "commit":
            absent(root, git(root, "rev-parse", "HEAD").strip())
        case "reused":
            absent(root, base, opening="")
        case _:
            absent(root, base, fields=FIELDS[change])
    assert REFUSED in problem(root)


def test_the_refusal_names_the_absent_record_exit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    found = problem(root)
    assert "an entry named after-base" in found
    assert (
        "first update Hard Eng on the base branch, then rebase this branch on it, "
        "then take the base capture" in found
    )


def test_every_finding_in_a_state_absent_at_the_base_is_new(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    replayed(root, "after")
    base = base_of(root)
    absent(root, base)
    head = json.loads((root / f".hard-eng/browser/after-{WIDTHS[0]}.json").read_text())
    head["findings"] = [{"rule": "text-size", "check": "Save"}]
    assert ui_regress.old_finder(root, root, lambda: base)(head) == (
        f"the state after does not exist at the base {base[:12]}: its click step 1 "
        "finds no element there, so each of its findings is new; "
        "fix the screen and capture it again"
    )


@pytest.mark.parametrize(
    ("before", "after", "same"),
    [
        (["a"], ["b"], False),
        (["a"], ["a"], True),
        (None, None, True),
        (None, ["a"], False),
        (["a"], None, True),
    ],
)
def test_a_measured_click_on_another_control_does_not_match(
    before: list[str] | None, after: list[str] | None, same: bool
) -> None:
    assert (
        ui_regress.retain_comparison_screen(measured(before), measured(after)) is same
    )


def test_a_matched_base_reads_no_absent_record(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    reads: list[Path] = []
    real = ui_regress.absent_records

    def spy(evidence: Path) -> list[tuple[Path, dict[str, object]]]:
        reads.append(evidence)
        return real(evidence)

    monkeypatch.setattr(ui_regress, "absent_records", spy)
    matched = screen(tmp_path / "matched", every(WHOLE), every(WHOLE))
    stray = images(matched, "stray-base")[0]
    browser_states.absent_record(matched, stray, WIDTHS[0], 0, "fresh")
    assert problem(matched) == ""
    head = json.loads(images(matched, "after")[0].with_suffix(".json").read_text())
    head["findings"] = [{"rule": "text-size", "check": "Save"}]
    finder = ui_regress.old_finder(matched, matched, lambda: base_of(matched))
    assert finder(head) == "fix the screen and capture it again"
    assert reads == []
    refused = screen(tmp_path / "refused", every(WHOLE), None)
    replayed(refused, "after")
    assert REFUSED in problem(refused)
    assert reads


def test_plain_records_compare_no_click_digest(monkeypatch: pytest.MonkeyPatch) -> None:
    calls: list[str] = []
    real = ui_regress._same_targets

    def spy(base: dict[str, object], head: dict[str, object]) -> bool:
        calls.append("compared")
        return real(base, head)

    monkeypatch.setattr(ui_regress, "_same_targets", spy)
    plain: dict[str, object] = {"route": "/a", "width": 390, "viewport_height": 900}
    assert ui_regress.retain_comparison_screen(plain, dict(plain))
    assert calls == []
    assert not ui_regress.retain_comparison_screen(measured(["a"]), measured(["b"]))
    assert calls == ["compared"]


def test_a_base_run_keeps_the_head_records(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    replayed(root, "after")
    head = images(root, "after")
    kept = [
        (image.read_bytes(), image.with_suffix(".json").read_text()) for image in head
    ]
    absent(root, base_of(root))
    assert [
        (image.read_bytes(), image.with_suffix(".json").read_text()) for image in head
    ] == kept


def hidden_replay(tmp_path: Path, replay: dict[str, object]) -> str:
    root = screen(tmp_path, every(WHOLE), None)
    base = base_of(root)
    anchor(root, base)
    absent(root, base)
    for name in ("after", "after-base"):
        for image in images(root, name):
            record = image.with_suffix(".json")
            data = json.loads(record.read_text())
            data.update(replay=replay, viewport_height=900)
            record.write_text(json.dumps(data))
    return problem(root)


def test_a_hashed_step_list_gets_no_exit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    found = hidden_replay(tmp_path, {"steps_hash": DIGEST, "opening": "fresh"})
    assert REFUSED in found
    assert HIDDEN in found


def test_a_replay_with_no_url_gets_no_exit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    found = hidden_replay(tmp_path, {"steps": STEPS, "opening": "fresh"})
    assert REFUSED in found
    assert HIDDEN in found
    assert "an entry named after-base" not in found


def test_old_finder_gives_the_update_message_for_an_older_base(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    base = base_of(root)
    captures(root, "after-base", every(WHOLE), commit=base, steps=["click"])
    head = json.loads(images(root, "after")[0].with_suffix(".json").read_text())
    head.update(
        steps=["click"],
        step_targets=[DIGEST],
        findings=[{"rule": "text-size", "check": "Save"}],
    )
    found = ui_regress.old_finder(root, root, lambda: base)(head)
    assert found is not None
    assert "keeps no digest of its step targets, as an older Hard Eng took it" in found


def test_an_old_base_record_without_a_digest_gets_the_update_message(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    captures(root, "after-base", every(WHOLE), commit=base_of(root), steps=["click"])
    for image in images(root, "after"):
        record = image.with_suffix(".json")
        data = json.loads(record.read_text())
        data.update(steps=["click"], step_targets=[DIGEST])
        record.write_text(json.dumps(data))
    found = problem(root)
    assert "keeps no digest of its step targets, as an older Hard Eng took it" in found
    assert (
        "Update the base branch to this release, rebase onto it, "
        "and take the base capture again" in found
    )
    for image in images(root, "after-base"):
        record = image.with_suffix(".json")
        data = json.loads(record.read_text())
        data.update(step_targets=[DIGEST])
        record.write_text(json.dumps(data))
    assert problem(root) == ""
