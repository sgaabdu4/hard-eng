"""A state whose click control the base lacks passes the push check only on a recorded failed replay of the same steps at the base, and every finding in it is new."""

import json
import re
import subprocess
from pathlib import Path
from unittest.mock import patch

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


def test_an_absent_click_and_its_anchor_can_count_at_the_update_commit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from test_ui_regress_app_commit import branch, look_at

    root, _, first, head = branch(tmp_path, monkeypatch, old_base=False)
    captures(root, "after", every(WHOLE))
    look_at(root, head)
    replayed(root, "after")
    absent(root, first)
    assert "the route group has no capture of its start route" in problem(root)
    anchor(root, first)
    assert problem(root) == ""


def test_a_click_absent_only_after_a_markdown_change_is_not_absent_at_base(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from test_ui_regress_app_commit import branch, look_at

    root, base, first, head = branch(
        tmp_path, monkeypatch, {"content/terms.md": "terms\n"}, old_base=False
    )
    captures(root, "after", every(WHOLE))
    look_at(root, head)
    replayed(root, "after")
    anchor(root, base)
    absent(root, first)
    assert REFUSED in problem(root)


def test_a_plan_commit_can_supply_the_anchor_for_a_click_absent_at_base(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from test_ui_regress_app_commit import branch, look_at

    root, base, first, head = branch(
        tmp_path, monkeypatch, {"features/x/PLAN.md": "# Plan\n"}, old_base=False
    )
    captures(root, "after", every(WHOLE))
    look_at(root, head)
    replayed(root, "after")
    absent(root, base)
    anchor(root, first)
    assert problem(root) == ""


def test_passing_absent_click_stays_within_the_git_process_budget(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    base = base_of(root)
    replayed(root, "after")
    anchor(root, base)
    absent(root, base)
    with patch.object(subprocess, "Popen", wraps=subprocess.Popen) as started:
        assert problem(root) == ""
    git_calls = [
        args[0] for args, _ in started.call_args_list if args and args[0][0] == "git"
    ]
    assert len(git_calls) <= 17, git_calls


LATER_CLICKS = {
    "menu": [["click", "#menu"], ["click", "#new-item"]],
    "wait": [["wait", "#app"], ["click", "#new"]],
}
EARLIER = "the state after the steps before that click"


def later_click(root: Path, entry: str) -> str:
    replayed(root, "after", steps=LATER_CLICKS[entry])
    base = base_of(root)
    absent(root, base, steps=LATER_CLICKS[entry], step=1)
    return base


def opened(root: Path, base: str, view: dict[str, object], url: str = URL) -> None:
    captures(root, "opened", every(view), steps=["click"])
    captures(root, "opened-base", every(WHOLE), commit=base, steps=["click"])
    for name in ("opened", "opened-base"):
        replayed(root, name, url, LATER_CLICKS["menu"][:1])


def test_a_plain_start_capture_anchors_an_absent_click_after_a_wait(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    base = later_click(root, "wait")
    assert "capture the start route" in problem(root)
    anchor(root, base)
    assert problem(root) == ""


def test_an_absent_click_after_a_click_needs_a_capture_of_the_steps_before(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    base = later_click(root, "menu")
    anchor(root, base)
    found = problem(root)
    assert f"no capture of {EARLIER} at {WIDTHS[0]} px" in found
    assert "an entry that holds only those steps" in found


@pytest.mark.parametrize(
    ("view", "found"),
    [(WHOLE, ""), (CUT, "the head makes a changed screen worse than the base")],
)
def test_a_capture_of_the_steps_before_anchors_and_is_compared(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    view: dict[str, object],
    found: str,
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    opened(root, later_click(root, "menu"), view)
    result = problem(root)
    assert found in result if found else result == ""


@pytest.mark.parametrize("entry", LATER_CLICKS)
@pytest.mark.parametrize("change", ["route", "width", "base"])
def test_a_start_capture_of_another_route_width_or_no_base_does_not_anchor(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, entry: str, change: str
) -> None:
    clear_ci(monkeypatch)
    root = screen(tmp_path, every(WHOLE), None)
    base = later_click(root, entry)
    url = "http://127.0.0.1:9/other" if change == "route" else URL
    name = "start" if entry == "wait" else "opened"
    if entry == "wait":
        anchor(root, base, url=url)
    else:
        opened(root, base, WHOLE, url=url)
    dropped = {"width": [name], "base": [f"{name}-base"]}.get(change, [])
    for stem in dropped:
        for image in images(root, stem, (WIDTHS[0],) if change == "width" else WIDTHS):
            image.unlink()
            image.with_suffix(".json").unlink()
    assert REFUSED in problem(root)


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
    assert ui_regress.old_finder(
        root, root, lambda: base, git(root, "rev-parse", "HEAD")
    )(head) == (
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
    finder = ui_regress.old_finder(
        matched, matched, lambda: base_of(matched), git(matched, "rev-parse", "HEAD")
    )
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
    found = ui_regress.old_finder(
        root, root, lambda: base, git(root, "rev-parse", "HEAD")
    )(head)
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


def test_a_nearer_update_decides_which_click_was_absent(tmp_path: Path) -> None:
    from test_base_capture_counts import read, take, update_branch

    root, base, first, head = update_branch(tmp_path)
    steps = LATER_CLICKS["menu"]
    take(root, "after")
    replayed(root, "after", steps=steps)
    absent(root, base, steps=steps)
    for image in images(root, "after-base"):
        image.with_suffix(".json").rename(image.with_name("a-" + image.stem + ".json"))
    absent(root, first, steps=steps, step=1)
    assert ui_regress._absent_step(root, base, head, read(root, "after"), root) == 1


def follow_update_steps(
    root: Path,
    site: str,
    first: str,
    text: str,
    steps: list[list[str]],
    *,
    missing: bool,
) -> None:
    from test_ui_regress_app_commit import BROWSER, run_printed

    assert "at the base" not in text and base_of(root)[:12] not in text
    commands = [
        item
        for item in re.findall(r"`([^`]+)`", text)
        if item.startswith(("git switch", BROWSER))
    ]
    switch = f"git switch --detach {first[:12]}"
    assert commands[-3] == switch and commands[-1] == "git switch -"
    assert len(commands) == (3 if missing else 4)
    names = ["after-base"] if missing else ["after-start", "after-start-base"]
    if not missing:
        assert "the same steps" not in text
        if steps:
            assert "only the steps before click 2" in text
    states = root.parent / "states.json"
    for command in commands:
        if command.startswith(BROWSER):
            name = names.pop(0)
            if steps:
                assert f"entry named {name}" in text
                states.write_text(
                    json.dumps(
                        [{"name": name, "url": f"{site}/account/", "steps": steps}]
                    )
                )
                command = command.replace("<file>", str(states))
            else:
                assert f"--name {name}" in command
        run_printed(root, command, site, absent=missing and command.startswith(BROWSER))


@pytest.mark.usefixtures("browser")
@pytest.mark.parametrize("case", ["missing", "start", "lead"])
def test_the_update_click_instructions_reach_a_passing_proof(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, site: str, case: str
) -> None:
    from test_browser import page
    from test_ui_regress_app_commit import browser_branch, look_at
    from ui_capture import PRESS_STYLE

    root, _, first, head = browser_branch(tmp_path, monkeypatch)
    page(
        tmp_path,
        "account/index.html",
        f"<style>{PRESS_STYLE}</style><main><h1>Account</h1><button id=menu style='width:80px;height:48px;font-size:16px'>Menu</button></main>",
    )
    steps = LATER_CLICKS["menu"] if case == "lead" else STEPS
    url = f"{site}/account/"
    captures(root, "after", every(WHOLE))
    replayed(root, "after", url, steps)
    look_at(root, head)
    if case == "missing":
        follow_update_steps(root, site, first, problem(root), steps, missing=True)
    else:
        absent(root, first, steps=steps, url=url, step=int(case == "lead"))
    refusal = problem(root)
    assert "the route group has no capture" in refusal
    lead = steps[:1] if case == "lead" else []
    follow_update_steps(root, site, first, refusal, lead, missing=False)
    assert git(root, "rev-parse", "HEAD") == head
    assert problem(root) == ""


@pytest.mark.parametrize("hidden", [False, True])
def test_a_missing_update_state_never_sends_the_click_to_the_original_base(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, hidden: bool
) -> None:
    from test_ui_regress_app_commit import branch, look_at

    root, base, first, head = branch(tmp_path, monkeypatch, old_base=False)
    captures(root, "after", every(WHOLE))
    if hidden:
        for image in images(root, "after"):
            path = image.with_suffix(".json")
            data = json.loads(path.read_text())
            data["replay"] = {"steps_hash": DIGEST, "opening": "fresh"}
            path.write_text(json.dumps(data))
    look_at(root, head)
    refusal = problem(root)
    assert first[:12] in refusal and base[:12] not in refusal
    assert "at the base" not in refusal
    assert (HIDDEN in refusal) is hidden
