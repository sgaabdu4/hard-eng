"""A saved look record of a drift gives way when the base captures change, and a saved clean record leaves the drift to the UI proof."""

import json
import re
from collections.abc import Callable
from pathlib import Path

import local_ui_proof
import look
import pytest
import ui_drift
import ui_proof
from conftest import commit, git
from test_look import good_answer, install_agent, look_project, run_look
from test_look_old_drift import OLD, SAME_PART, Pages, button, capture, redrawn
from test_ui_quality import WIDTHS

project = pytest.fixture(look_project)

KEPT = "this head already has a"
NONE: Pages = {}


def base_captures(root: Path, pages: Pages) -> None:
    point = git(root, "rev-parse", "origin/main").strip()
    names = {"a": "b", "b": "c"}
    for page, parts in pages.items():
        for width in WIDTHS:
            capture(root, page, f"{names[page]}-old", parts, width, point)


def old_records(root: Path) -> list[Path]:
    return sorted((root / ".hard-eng/browser").glob("*-old-*.json"))


def set_dirty(root: Path, dirty: bool) -> None:
    for path in old_records(root):
        path.write_text(json.dumps(json.loads(path.read_text()) | {"dirty": dirty}))


def delete_base(root: Path) -> None:
    for path in old_records(root):
        path.unlink()


def hide_base(root: Path) -> None:
    git(root, "branch", "-f", "kept", "origin/main")
    git(root, "update-ref", "-d", "refs/remotes/origin/main")


def fetch_base(root: Path) -> None:
    git(root, "update-ref", "refs/remotes/origin/main", "kept")


type Step = Callable[[Path], None]

STATES: dict[str, tuple[Pages, Step, Step]] = {
    "no base capture yet": (
        NONE,
        lambda root: None,
        lambda root: base_captures(root, OLD),
    ),
    "a dirty base capture that is then clean": (
        OLD,
        lambda root: set_dirty(root, True),
        lambda root: set_dirty(root, False),
    ),
    "a base branch that is fetched later": (OLD, hide_base, fetch_base),
}
COMMANDS: dict[str, list[str]] = {
    "look": [],
    "look --all": ["--all"],
    "look prepare": ["prepare", "--url", "http://127.0.0.1:9/"],
}


@pytest.mark.parametrize("command", COMMANDS.values(), ids=COMMANDS)
@pytest.mark.parametrize("state", STATES.values(), ids=STATES)
def test_a_saved_refusal_ends_once_the_base_captures_show_an_old_difference(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    state: tuple[Pages, Step, Step],
    command: list[str],
) -> None:
    base, before, after = state
    root, images = redrawn(tmp_path, monkeypatch, base, OLD)
    plan = ["--plan", str(root / "PLAN.md")]
    prepare = command[:1] == ["prepare"]
    if prepare:
        images = [image for image in images if image.name.startswith("a-")]
    install_agent(tmp_path, "claude", len(images), good_answer(len(images)))
    before(root)
    assert run_look(root, "codex", images, extra=plan)["outcome"] == "findings"
    after(root)
    given: list[str] = [] if prepare else [*plan, *map(str, images)]
    assert look.look_main(root, [*command, "--host", "codex", *given]) == 0
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None


def test_a_refusal_with_no_skipped_picture_ends_too(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, images = redrawn(tmp_path, monkeypatch, OLD, OLD)
    install_agent(tmp_path, "claude", len(images), good_answer(len(images)))
    assert run_look(root, "codex", images)["outcome"] == "clean"
    (root / "tests").mkdir(exist_ok=True)
    (root / "tests/test_more.py").write_text("def test_more() -> None: ...\n")
    commit(root, "a test only")
    set_dirty(root, True)
    refused = run_look(root, "codex", images)
    assert refused["outcome"] == "findings" and "skipped" not in str(refused["images"])
    set_dirty(root, False)
    assert run_look(root, "codex", images)["outcome"] == "clean"


def test_a_saved_refusal_that_names_an_old_pair_gives_way_to_the_new_pair(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, images = redrawn(tmp_path, monkeypatch, {}, OLD | {"c": [button(22)]})
    run_look(root, "codex", images)
    assert f"a-390.png and b-390.png {SAME_PART}" in capsys.readouterr().out
    base_captures(root, OLD)
    record = run_look(root, "codex", images)
    shown = capsys.readouterr().out
    assert record["outcome"] == "findings" and KEPT not in shown
    for text in (shown, str(record["rules"])):
        assert f"b-390.png and c-390.png {SAME_PART}" in text
        assert f"a-390.png and b-390.png {SAME_PART}" not in text


def test_a_saved_refusal_stays_while_its_drift_stays(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, images = redrawn(tmp_path, monkeypatch, OLD, OLD | {"a": [button(30)]})
    first = run_look(root, "codex", images)
    capsys.readouterr()
    assert run_look(root, "codex", images) == first
    assert KEPT in capsys.readouterr().out


LATER: dict[str, Step] = {
    "base captures with other values": lambda root: base_captures(
        root, OLD | {"a": [button(40)]}
    ),
    "base captures that become dirty": lambda root: set_dirty(root, True),
    "base captures that are deleted": delete_base,
}


@pytest.mark.parametrize("later", LATER.values(), ids=LATER)
def test_a_saved_clean_record_stays_and_the_ui_proof_refuses_the_drift(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    later: Step,
) -> None:
    root, images = redrawn(tmp_path, monkeypatch, OLD, OLD)
    install_agent(tmp_path, "claude", len(images), good_answer(len(images)))
    clean = run_look(root, "codex", images)
    assert clean["outcome"] == "clean"
    later(root)
    capsys.readouterr()
    assert run_look(root, "codex", images) == clean
    assert KEPT in capsys.readouterr().out
    line = f"a-390.png and b-390.png {SAME_PART}"
    assert line in (local_ui_proof.local_ui_proof_problem(root, "origin/main") or "")
    after, url = images[0].read_bytes(), "https://example.test/after.png"
    shipped = ui_proof.ship_problem(
        root,
        git(root, "rev-parse", "HEAD").strip(),
        look.block_text(clean),
        [{"filename": "src/App.tsx", "patch": "+export const App = 1;"}],
        ["src/**", "app/**"],
        (root / "PLAN.md").read_text(),
        [url],
        "main",
        downloaded={url: after},
    )
    assert line in (shipped or "")


@pytest.mark.parametrize("outcome", ["clean", "findings"])
def test_a_saved_record_with_no_drift_asks_for_no_drift(
    tmp_path: Path, project: Path, monkeypatch: pytest.MonkeyPatch, outcome: str
) -> None:
    def refuse(*args: object, **kwargs: object) -> list[str]:
        raise AssertionError("a saved record with no drift asked for the drift")

    alike: Pages = {"a": [button(22)], "b": [button(22)]}
    root, images = redrawn(tmp_path, monkeypatch, alike, alike)
    fresh = len(images)
    if outcome == "findings":
        path = root / ".hard-eng/browser/a-390.json"
        found = {"findings": [{"rule": "text-size", "at": "Name"}]}
        path.write_text(json.dumps(json.loads(path.read_text()) | found))
        fresh -= 1
    install_agent(tmp_path, "claude", fresh, good_answer(fresh))
    first = run_look(root, "codex", images)
    assert first["outcome"] == outcome
    monkeypatch.setattr(ui_drift, "drift_problem", refuse)
    assert run_look(root, "codex", images) == first


def step_in(shown: str) -> list[str]:
    return [
        line
        for line in shown.splitlines()
        if "take a base capture of each page" in line
    ]


def test_the_printed_step_lets_an_old_difference_pass(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, images = redrawn(tmp_path, monkeypatch, NONE, OLD)
    install_agent(tmp_path, "claude", len(images), good_answer(len(images)))
    assert run_look(root, "codex", images)["outcome"] == "findings"
    shown = capsys.readouterr().out
    [step] = step_in(shown)
    lines = shown.splitlines()
    assert SAME_PART in lines[lines.index(step) - 1]
    assert "each with its own session name: /a, /b. `look` passes" in step
    [point] = re.findall(r"`git switch --detach (\w+)`", step)
    takes = re.findall(
        r"`python3 \.hooks/hard-eng\.py browser capture '<url>/(\w+)' "
        r"--session <fresh-name> --name ([\w-]+)`",
        step,
    )
    assert len(takes) == 2
    for page, name in takes:
        for width in WIDTHS:
            taken = git(root, "rev-parse", point).strip()
            capture(root, page, name, OLD[page], width, taken)
    assert step.endswith("After these steps, run `look` again on the same images.")
    assert run_look(root, "codex", images)["outcome"] == "clean"
    assert step_in(capsys.readouterr().out) == []


LACKING: dict[str, tuple[Pages, Pages, list[str]]] = {
    "one page has none": ({"a": OLD["a"]}, OLD, ["/b"]),
    "both pages have one": (OLD, OLD | {"a": [button(30)]}, []),
    "the old pair is not named": (OLD, OLD | {"c": [button(22)]}, ["/c"]),
    "each failing pair is named": (
        NONE,
        {
            "a": [button(22)],
            "b": [button(12), button(22, lines=2)],
            "c": [button(12, lines=2)],
        },
        ["/a, /b, /c"],
    ),
}


@pytest.mark.parametrize("case", LACKING.values(), ids=LACKING)
def test_the_step_names_the_pages_with_no_clean_base_capture(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: tuple[Pages, Pages, list[str]],
) -> None:
    base, head, pages = case
    root, images = redrawn(tmp_path, monkeypatch, base, head)
    assert run_look(root, "codex", images)["outcome"] == "findings"
    steps = step_in(capsys.readouterr().out)
    assert [
        named[1]
        for step in steps
        if (named := re.search(r"session name: (.+?)\. `look`", step))
    ] == pages
    assert len(steps) == len(pages)


def test_no_step_is_printed_with_no_branch_point_or_by_the_ui_proof(
    tmp_path: Path,
    project: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, images = redrawn(tmp_path, monkeypatch, NONE, OLD)
    assert (
        step_in(local_ui_proof.local_ui_proof_problem(root, "origin/main") or "") == []
    )
    hide_base(root)
    run_look(root, "codex", images)
    shown = capsys.readouterr().out
    assert SAME_PART in shown and step_in(shown) == []
