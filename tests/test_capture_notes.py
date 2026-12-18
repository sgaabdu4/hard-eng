import json
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import decode, page, plain_step, session
from test_look import (
    first_prompt,
    good_answer,
    install_agent,
    look_project,
    make_images,
    prompt_text,
    run_look,
)
from ui_capture import findings_code

project = pytest.fixture(look_project)


def test_a_capture_record_holds_the_image_and_screen_height(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page(
        tmp_path,
        "tall.html",
        "<style>body{margin:0;height:1600px}</style><p>Tall</p>",
    )
    name = session()
    plain_step(tmp_path, name, "set", "viewport", "768", "700")
    plain_step(tmp_path, name, "open", f"{site}/tall.html")
    code = browser.browser_command(
        tmp_path, ["measure", "--session", name, "--name", "tall"]
    )
    plain_step(tmp_path, name, "close")
    assert code == 0
    folder = tmp_path / ".hard-eng/browser"
    record = json.loads((folder / "tall-768.json").read_text())
    assert record["viewport_height"] == 700
    assert record["image_height"] == decode(folder / "tall-768.png")[1] >= 1600


def test_the_prompt_gives_the_reviewer_each_image_and_screen_height(
    tmp_path: Path, project: Path
) -> None:
    import ui_measure

    images, log, prompt = first_prompt(tmp_path, project)
    assert "Capture notes" not in prompt
    ui_measure.write_record(
        project,
        images[0],
        390,
        [],
        "/kpi",
        image_height=2400,
        viewport_height=900,
    )
    run_look(project, "codex", images)
    prompt = prompt_text(log)
    assert "image-1.png: 2400 px tall, screen 900 px" in prompt
    assert "image-2.png:" not in prompt.partition("Capture notes")[2]


def test_a_capture_record_holds_the_steps_taken_on_the_page(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page(
        tmp_path,
        "menu.html",
        "<button id=open>Open</button><input id=agree type=checkbox>",
    )
    name = session()
    plain_step(tmp_path, name, "open", f"{site}/menu.html")
    plain_step(tmp_path, name, "click", "#open")
    plain_step(tmp_path, name, "check", "#agree")
    code = browser.browser_command(
        tmp_path, ["measure", "--session", name, "--name", "menu"]
    )
    plain_step(tmp_path, name, "close")
    assert code == 0
    folder = tmp_path / ".hard-eng/browser"
    record = json.loads((folder / "menu-1280.json").read_text())
    assert record["steps"] == ["click", "check"]
    assert [len(target) for target in record["step_targets"]] == [64, 64]
    assert browser.browser_command(
        tmp_path,
        ["capture", f"{site}/menu.html", "--session", name, "--name", "fresh"],
    ) == findings_code(folder, "fresh")
    assert "steps" not in json.loads((folder / "fresh-390.json").read_text())


def test_a_measured_record_keeps_a_digest_of_each_click_target(tmp_path: Path) -> None:
    import browser_notes

    for step in (
        ["click", "#a"],
        ["check", "#agree"],
        ["find", "role", "button", "click", "--name", "Save"],
        ["click", "#b"],
    ):
        browser_notes.record_action(tmp_path, ["--session", "s", *step])
    noted = browser_notes.noted_steps(tmp_path, "s", 0)
    assert noted["steps"] == ["click", "check", "find click", "click"]
    targets = noted["step_targets"]
    assert {len(target) for target in targets} == {64} and len(set(targets)) == 4
    assert "#a" not in browser_notes.actions_file(tmp_path, "s").read_text()
    assert [verb for _, verb in browser_notes.session_actions(tmp_path, "s")] == [
        "click",
        "check",
        "find click",
        "click",
    ]


def test_each_input_verb_keeps_a_digest_of_its_target_only(tmp_path: Path) -> None:
    import browser_notes

    sessions = {
        "s": (
            ["fill", "#email", "typed-one"],
            ["fill", "#email", "typed-two"],
            ["fill", "#name", "typed-one"],
            ["select", "#size", "large"],
            ["press", "Enter"],
            ["drag", "#from", "#to"],
            ["find", "label", "Email", "fill", "typed-one"],
            ["find", "label", "Email", "fill", "typed-two"],
        ),
        "t": (["keyboard", "type", "typed-one"], ["mouse", "down"]),
    }
    for session, steps in sessions.items():
        for step in steps:
            browser_notes.record_action(tmp_path, ["--session", session, *step])
    email, again, name, size, enter, drag, found, found_again, typed, mouse = [
        target
        for session in sessions
        for target in browser_notes.noted_steps(tmp_path, session, 0)["step_targets"]
    ]
    assert email == again and found == found_again
    assert len({email, name, size, enter, drag, found}) == 6
    assert all(len(target) == 64 for target in (email, name, size, enter, drag, found))
    assert typed == mouse == ""
    for session in sessions:
        assert "typed" not in browser_notes.actions_file(tmp_path, session).read_text()


def test_the_prompt_names_the_steps_that_led_to_a_changed_image(
    tmp_path: Path, project: Path
) -> None:
    import ui_measure

    images = make_images(project, 2)
    ui_measure.write_record(
        project,
        images[0],
        390,
        [],
        "/kpi",
        image_height=900,
        viewport_height=900,
        steps=["click", "check"],
    )
    ui_measure.write_record(
        project, images[1], 390, [], "/kpi", image_height=900, viewport_height=900
    )
    log = install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "codex", images)
    notes = prompt_text(log).partition("Capture notes")[2]
    assert "image-1.png: 900 px tall, screen 900 px, after click, check" in notes
    assert "image-2.png: 900 px tall, screen 900 px\n" in notes + "\n"
