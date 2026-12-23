"""Two captures opened with the same start scripts can prove the position of an old finding; any other noted step still blocks it."""

import json
from pathlib import Path
from types import ModuleType

import pytest
import ui_measure
from conftest import git
from measure_pages import repro_page
from test_browser import plain_step, session
from test_local_ui_proof import DESIGN, web_change_repo

CSS = ".card{border:1px solid #d0d0d0;border-radius:12px;padding:16px}"
NESTED = "<section class=card><h2>Orders</h2><div class=card><h3>Current</h3></div></section>"
SEEDED = "window.seeded = 1"


def measured(
    root: Path, site: str, browser: ModuleType, name: str, script: str, resize: bool
) -> dict[str, object]:
    tab = session()
    start = root / f"{name}.js"
    start.write_text(script)
    try:
        plain_step(root, tab, "set", "viewport", "390" if resize else "1280", "900")
        plain_step(
            root, tab, "open", f"{site}/orders.html", "--init-script", str(start)
        )
        if resize:
            plain_step(root, tab, "set", "viewport", "1280", "900")
        assert (
            browser.browser_command(root, ["measure", "--session", tab, "--name", name])
            == 0
        )
    finally:
        plain_step(root, tab, "close")
    return json.loads((root / f".hard-eng/browser/{name}-1280.json").read_text())


@pytest.mark.parametrize(
    ("script", "resize", "old"),
    [(SEEDED, False, True), ("window.seeded = 2", False, False), (SEEDED, True, False)],
    ids=["equal-scripts", "different-bytes", "equal-scripts-and-a-resize"],
)
def test_start_scripts_prove_position_only_when_equal(
    tmp_path: Path, site: str, browser: ModuleType, script: str, resize: bool, old: bool
) -> None:
    from ui_proof import unrecorded

    (tmp_path / "pages/orders.html").write_text(repro_page(NESTED, CSS))
    base = measured(tmp_path, site, browser, "before", SEEDED, False)
    head = measured(tmp_path, site, browser, "after", script, resize)
    steps = base["navigation_steps"]
    assert isinstance(steps, list) and "init-script" in steps
    new = [
        item["at"] for item in unrecorded(head, base) if item["rule"] == "nested-card"
    ]
    assert new == ([] if old else ["Current"])


POSITIONED: list[dict[str, object]] = [
    {"rule": "long-line", "at": "Terms text", "element_path": "main > p"}
]


def hand_record(
    root: Path, name: str, scripts: list[str] | None, commit: str = ""
) -> dict[str, object]:
    folder = root / ".hard-eng/browser"
    folder.mkdir(parents=True, exist_ok=True)
    image = folder / f"{name}-1280.png"
    image.write_bytes(name.encode())
    path = ui_measure.write_record(
        root,
        image,
        1280,
        POSITIONED,
        "/account",
        image_height=900,
        viewport_height=900,
        navigation_steps=["init-script"],
        manual_start="/account",
    )
    record = json.loads(path.read_text())
    if scripts is not None:
        record["start_scripts"] = scripts
    if commit:
        record.update(commit=commit, dirty=False)
    path.write_text(json.dumps(record))
    return record


@pytest.mark.parametrize(
    ("head_scripts", "old"),
    [(["a" * 64], True), (["b" * 64], False), (None, False)],
    ids=["equal-hashes", "different-hashes", "an-old-record-with-no-hash"],
)
def test_the_old_finder_accepts_equal_start_scripts(
    tmp_path: Path, head_scripts: list[str] | None, old: bool
) -> None:
    from ui_regress import old_finder

    root = web_change_repo(tmp_path, design=DESIGN)
    base = git(root, "rev-parse", "origin/main")
    hand_record(root, "after-base", ["a" * 64], commit=base)
    head = hand_record(root, "after", head_scripts)
    assert (
        old_finder(root, root, lambda: base, git(root, "rev-parse", "HEAD"))(head)
        is None
    ) is old


MEASURE_BASE = "run `python3 .hooks/hard-eng.py browser --session <fresh-name> set viewport 1280 900`, then `python3 .hooks/hard-eng.py browser --session <fresh-name> open '<url>/account'`, then `python3 .hooks/hard-eng.py browser measure --session <fresh-name> --name after-base`"
STATES_BASE = "--session <fresh-name>` using a states file entry named after-base with the same starting route and steps, with `--state <file>`"
SAME_SCRIPTS = "the same start scripts as the head capture"
STATES_HEAD: dict[str, object] = {
    "route": "/account",
    "width": 1280,
    "viewport_height": 900,
    "replay": {
        "url": "http://localhost:3000/account",
        "opening": "fresh",
        "steps": [["click", "#a"]],
    },
}


PLAIN_BASE = "run `python3 .hooks/hard-eng.py browser capture '<url>/account' --session <fresh-name> --name after-base`"
PLAIN_HEAD: dict[str, object] = {
    "route": "/account",
    "width": 1280,
    "viewport_height": 900,
    "replay": {
        "url": "http://localhost:3000/account",
        "opening": "plain-batch",
        "steps": [],
    },
}


@pytest.mark.parametrize(
    ("head", "scripts", "named"),
    [
        (
            {"manual_start": "/account", "navigation_steps": ["init-script"]},
            True,
            "--init-script '<file>'",
        ),
        ({"manual_start": "/account"}, False, MEASURE_BASE),
        (STATES_HEAD, True, "AGENT_BROWSER_INIT_SCRIPTS"),
        (STATES_HEAD, False, STATES_BASE),
        (PLAIN_HEAD, True, "AGENT_BROWSER_INIT_SCRIPTS"),
        (PLAIN_HEAD, False, PLAIN_BASE),
    ],
    ids=[
        "a-hand-measure-with-a-start-script",
        "a-hand-measure-with-no-start-script",
        "a-states-capture-with-a-start-script",
        "a-states-capture-with-no-start-script",
        "a-plain-capture-with-a-start-script",
        "a-plain-capture-with-no-start-script",
    ],
)
def test_the_base_steps_name_the_start_scripts_of_the_head(
    tmp_path: Path, head: dict[str, object], scripts: bool, named: str
) -> None:
    from ui_regress import old_finder

    root = web_change_repo(tmp_path, design=DESIGN)
    base = git(root, "rev-parse", "origin/main")
    record = {
        "route": "/account",
        "width": 1280,
        "viewport_height": 900,
        **head,
        "image": "after-1280.png",
        "findings": POSITIONED,
    }
    if scripts:
        record["start_scripts"] = ["a" * 64]
    text = (
        old_finder(root, root, lambda: base, git(root, "rev-parse", "HEAD"))(record)
        or ""
    )
    assert "take its capture so they count as old" in text
    assert named in text
    assert (SAME_SCRIPTS in text) is scripts
    assert ("--init-script" in text or "INIT_SCRIPTS" in text) is scripts


@pytest.mark.parametrize(
    ("variable", "kept"),
    [("AGENT_BROWSER_INIT_SCRIPTS", True), ("AGENT_BROWSER_ARGS", False)],
    ids=["a-start-script", "browser-arguments"],
)
def test_a_states_capture_keeps_its_opening_with_a_start_script(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, variable: str, kept: bool
) -> None:
    import hashlib

    from browser_states import Page, keep_replay

    start = tmp_path / "seed.js"
    start.write_text(SEEDED)
    monkeypatch.setenv(variable, str(start) if kept else "--no-sandbox")
    image = tmp_path / "a-390.png"
    record = image.with_suffix(".json")
    record.write_text(json.dumps({"image": image.name, "replay": {"opening": "fresh"}}))
    keep_replay([image], Page("a", "http://localhost:3000/orders", [["click", "#a"]]))
    saved = json.loads(record.read_text())
    assert ("opening" in saved["replay"]) is kept
    digest = hashlib.sha256(SEEDED.encode()).hexdigest()
    assert saved.get("start_scripts") == ([digest] if kept else None)


HAND = {"manual_start": "/orders", "route": "/orders", "width": 1280}


@pytest.mark.parametrize(
    ("record", "named", "again", "replay"),
    [
        (
            {**HAND, "navigation_steps": ["resize", "wait", "init-script"]},
            "resize, wait, init-script",
            True,
            False,
        ),
        (
            {
                **HAND,
                "navigation_steps": ["init-script", "resize"],
                "start_scripts": ["a" * 64],
            },
            "resize",
            False,
            False,
        ),
        ({**HAND, "steps": ["click"]}, "", False, True),
    ],
    ids=[
        "hand-steps-and-an-old-script-note",
        "a-resize-after-a-hashed-script",
        "a-click-replay",
    ],
)
def test_the_recovery_names_the_noted_steps(
    record: dict[str, object], named: str, again: bool, replay: bool
) -> None:
    from ui_position import position_replay_recovery

    text = position_replay_recovery({**record, "viewport_height": 1000}, POSITIONED)
    assert (f"The noted steps {named} block" in text) is bool(named)
    assert ("hard-eng.py browser signin <role> --session <new-name>" in text) is bool(
        named
    )
    assert ("capture both revisions again" in text) is again
    assert ("900 px" in text) is replay


@pytest.mark.parametrize(
    ("element", "old"),
    [("main > p", True), ("main > aside", False)],
    ids=["equal-finding-keys", "a-finding-on-another-element"],
)
def test_same_bytes_count_as_old_with_noted_steps(
    tmp_path: Path, element: str, old: bool
) -> None:
    from look_ends import untouched

    digest, commit = "f" * 64, "c" * 40
    noted = {**HAND, "viewport_height": 900, "navigation_steps": ["resize", "wait"]}
    capture = {**noted, "sha256": digest, "findings": POSITIONED, "dirty": False}
    head = {**noted, "findings": [{**POSITIONED[0], "element_path": element}]}
    assert (
        untouched(
            digest, [{**capture, "commit": commit}], head, (tmp_path, commit, commit)
        )
        is old
    )
