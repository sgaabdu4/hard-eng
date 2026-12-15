"""`browser capture --states` takes each listed state after its steps, `--again` retakes one from its record, and capture exits 1 on findings."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import page, session

OPENS_LATE_TEXT = (
    "<button id=show style='width:60px;height:44px;font-size:16px' "
    "onclick=\"document.body.insertAdjacentHTML('beforeend',"
    "'<p id=late style=font-size:10px>Opened</p>')\">Show</button>"
)
STEPS = [["click", "#show"], ["wait", "#late"]]


def capture(browser: ModuleType, root: Path, *arguments: str) -> int:
    return int(
        browser.browser_command(
            root, ["capture", *arguments, "--session", session(), "--ring", "#late"]
        )
    )


def test_a_states_file_captures_a_dialog_after_its_click_and_again_retakes_it(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
) -> None:
    page(tmp_path, "state.html", OPENS_LATE_TEXT)
    states = tmp_path / "states.json"
    url = f"{site}/state.html"
    states.write_text(json.dumps([{"name": "opened", "url": url, "steps": STEPS}]))
    folder = tmp_path / ".hard-eng/browser"

    assert capture(browser, tmp_path, "--states", str(states)) == 1
    record = json.loads((folder / "opened-390.json").read_text())
    assert "text-size" in [item["rule"] for item in record["findings"]]
    assert record["replay"] == {"url": url, "steps": STEPS}
    assert record["steps"] == ["click"]
    summary = [
        line
        for line in capsys.readouterr().err.splitlines()
        if line.startswith("browser: opened ")
    ]
    assert len(summary) == 1
    assert "/state.html: 390 px text-size x" in summary[0]
    assert "(commit " in summary[0]
    assert len(list(folder.glob("opened-*.png"))) == 3

    for image in folder.glob("opened-*.png"):
        image.unlink()
    assert capture(browser, tmp_path, "--again", str(folder / "opened-768.json")) == 1
    assert sorted(image.name for image in folder.glob("opened-*.png")) == [
        "opened-1280.png",
        "opened-390.png",
        "opened-768.png",
    ]


@pytest.mark.parametrize(
    ("entry", "reason"),
    [
        ({"name": "form", "steps": [["fill", "#q", "typed"]]}, "click or wait"),
        ({"name": "../up", "steps": []}, "name"),
        ({"name": "long", "steps": [["wait", "100"]] * 9}, "at most 8 steps"),
        ({"name": "bare"}, "steps must be a list"),
    ],
)
def test_a_states_file_takes_only_click_and_wait_steps(
    tmp_path: Path,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
    entry: dict[str, object],
    reason: str,
) -> None:
    states = tmp_path / "states.json"
    states.write_text(json.dumps([{"url": "http://127.0.0.1:9/", **entry}]))

    assert capture(browser, tmp_path, "--states", str(states)) == 1
    assert reason in capsys.readouterr().err


def test_a_wait_takes_milliseconds_as_a_number_and_name_needs_a_url(
    tmp_path: Path, browser: ModuleType, capsys: pytest.CaptureFixture[str]
) -> None:
    from browser_states import read_steps

    assert read_steps([["wait", 600], ["click", "#a"]], "x") == [
        ["wait", "600"],
        ["click", "#a"],
    ]
    states = tmp_path / "states.json"
    states.write_text(json.dumps([{"name": "a", "url": "http://x/", "steps": []}]))
    assert capture(browser, tmp_path, "--states", str(states), "--name", "b") == 1
    assert "--name works only with a url" in capsys.readouterr().err


@pytest.mark.parametrize("click", [False, True])
def test_positional_findings_keep_the_replay_route_after_the_page_strips_its_filter(
    tmp_path: Path, site: str, browser: ModuleType, click: bool
) -> None:
    from ui_proof import unrecorded
    from ui_regress import _same_screen

    page(
        tmp_path,
        "orders.html",
        (
            "<style>.card{border:1px solid #ccc;border-radius:12px;padding:16px}</style>"
            "<script>const orderFilter=new URLSearchParams(location.search).get('filter');"
            "document.addEventListener('DOMContentLoaded',()=>{document.querySelector('h3').textContent=orderFilter});"
            "history.replaceState(null,'','/orders.html')</script>"
            "<button id=show onclick=\"document.querySelector('h3').textContent=orderFilter\">Details</button>"
            "<section class=card><h2>Orders</h2><div class=card><h3 id=late>Details</h3></div></section>"
        ),
    )
    states = tmp_path / "states.json"
    states.write_text(
        json.dumps(
            [
                {
                    "name": name,
                    "url": f"{site}/orders.html?filter={name}",
                    "steps": [["click", "#show"]] if click else [],
                }
                for name in ("archived", "current")
            ]
        )
    )
    assert capture(browser, tmp_path, "--states", str(states)) == 1
    folder = tmp_path / ".hard-eng/browser"
    base, head = (
        json.loads((folder / f"{name}-1280.json").read_text())
        for name in ("archived", "current")
    )
    assert base["route"] == head["route"] == "/orders.html"
    assert base["replay"]["steps"] == head["replay"]["steps"]
    assert _same_screen(base, head)
    nested = [item for item in head["findings"] if item["rule"] == "nested-card"]
    assert {item["at"] for item in nested} == {"current"}
    assert unrecorded(head, base) == nested
    if not click:
        from ui_regress import _base_steps

        assert "?filter=current" in _base_steps(
            "base", "current", head, positional=True
        )


@pytest.mark.parametrize(
    "url",
    [
        "https://user:pass@example.com/",
        "https://example.com/?token=abc123",
        "https://preview.example.com/?x-vercel-protection-bypass=opaque123",
    ],
)
def test_a_url_with_a_password_or_a_secret_keeps_its_steps_but_no_url(
    tmp_path: Path, url: str
) -> None:
    from browser_states import Page, keep_replay, replay_page
    from route_privacy import recorded_route

    if "x-vercel-protection-bypass" in url:
        assert recorded_route(url) == "https://preview.example.com/"
    image = tmp_path / "a-390.png"
    record = image.with_suffix(".json")
    record.write_text(json.dumps({"image": image.name}))
    keep_replay([image], Page("a", url, STEPS))
    assert json.loads(record.read_text())["replay"] == {"steps": STEPS}
    with pytest.raises(TypeError, match="no replay"):
        replay_page(str(record))


def test_a_click_selector_with_a_signed_href_keeps_only_a_hash_and_keeps_states_apart(
    tmp_path: Path,
) -> None:
    from browser_states import Page, keep_replay, replay_page
    from ui_regress import _same_screen

    first_img, second_img = tmp_path / "a-390.png", tmp_path / "b-390.png"
    shared = {"route": "/invites", "width": 390, "steps": ["click"]}
    for img, secret in ((first_img, "secret123"), (second_img, "other456")):
        img.with_suffix(".json").write_text(json.dumps({"image": img.name, **shared}))
        keep_replay(
            [img],
            Page(
                img.stem,
                "https://app.example.com/invites",
                [["click", f'a[href="/invite?token={secret}"]']],
            ),
        )
    first_raw = first_img.with_suffix(".json").read_text()
    second_raw = second_img.with_suffix(".json").read_text()
    assert "secret123" not in first_raw
    assert "other456" not in second_raw
    first_rec, second_rec = json.loads(first_raw), json.loads(second_raw)
    assert "url" not in first_rec["replay"] and "steps" not in first_rec["replay"]
    assert first_rec["replay"].get("steps_hash")
    assert not _same_screen(first_rec, second_rec)
    assert _same_screen(first_rec, {**first_rec})
    with pytest.raises(TypeError, match="no replay"):
        replay_page(str(first_img.with_suffix(".json")))
    sub_img = tmp_path / "c-390.png"
    sub_img.with_suffix(".json").write_text(json.dumps({"image": sub_img.name}))
    keep_replay(
        [sub_img],
        Page(
            "c",
            "https://app.example.com/",
            [["click", 'a[href*="token=secret789"]']],
        ),
    )
    assert "secret789" not in sub_img.with_suffix(".json").read_text()
    safe_img = tmp_path / "d-390.png"
    safe_img.with_suffix(".json").write_text(json.dumps({"image": safe_img.name}))
    safe_steps = [["click", 'input[name="password"]']]
    keep_replay([safe_img], Page("d", "https://app.example.com/login", safe_steps))
    assert json.loads(safe_img.with_suffix(".json").read_text())["replay"] == {
        "url": "https://app.example.com/login",
        "steps": safe_steps,
    }
    esc_img = tmp_path / "e-390.png"
    esc_img.with_suffix(".json").write_text(json.dumps({"image": esc_img.name}))
    keep_replay(
        [esc_img],
        Page(
            "e",
            "https://app.example.com/invites",
            [["click", r'a[href="\/invite\?token\=escaped999"]']],
        ),
    )
    esc_raw = esc_img.with_suffix(".json").read_text()
    assert "escaped999" not in esc_raw
    assert json.loads(esc_raw)["replay"].get("steps_hash")
    hex_img = tmp_path / "f-390.png"
    hex_img.with_suffix(".json").write_text(json.dumps({"image": hex_img.name}))
    keep_replay(
        [hex_img],
        Page(
            "f",
            "https://app.example.com/invites",
            [["click", r"a[href=\/invite\?token\3d hexsecret1]"]],
        ),
    )
    assert "hexsecret1" not in hex_img.with_suffix(".json").read_text()
    hex_key_img = tmp_path / "g-390.png"
    hex_key_img.with_suffix(".json").write_text(json.dumps({"image": hex_key_img.name}))
    keep_replay(
        [hex_key_img],
        Page(
            "g",
            "https://app.example.com/invites",
            [["click", r"a[href*=tok\65 n\=hexsecret2]"]],
        ),
    )
    assert "hexsecret2" not in hex_key_img.with_suffix(".json").read_text()
    crlf_img = tmp_path / "h-390.png"
    crlf_img.with_suffix(".json").write_text(json.dumps({"image": crlf_img.name}))
    keep_replay(
        [crlf_img],
        Page(
            "h",
            "https://app.example.com/invites",
            [["click", "a[href*=tok\\65\r\nn\\=crlfsecret3]"]],
        ),
    )
    assert "crlfsecret3" not in crlf_img.with_suffix(".json").read_text()
    for name, newline, secret in (
        ("i", "\n", "contsecret4"),
        ("j", "\r\n", "contsecret5"),
    ):
        cont_img = tmp_path / f"{name}-390.png"
        cont_img.with_suffix(".json").write_text(json.dumps({"image": cont_img.name}))
        keep_replay(
            [cont_img],
            Page(
                name,
                "https://app.example.com/invites",
                [["click", f'a[href*="/invite?tok\\{newline}en={secret}"]']],
            ),
        )
        assert secret not in cont_img.with_suffix(".json").read_text()


def test_again_refuses_a_record_with_no_replay(
    tmp_path: Path, browser: ModuleType, capsys: pytest.CaptureFixture[str]
) -> None:
    record = tmp_path / "measured-390.json"
    record.write_text(json.dumps({"image": "measured-390.png", "steps": ["click"]}))

    assert capture(browser, tmp_path, "--again", str(record)) == 1
    assert "no replay" in capsys.readouterr().err


def test_the_page_line_names_findings_by_rule_the_commit_and_screen_changes(
    tmp_path: Path,
) -> None:
    from browser_states import page_line

    images: list[Path] = []
    pages: list[tuple[int, list[dict[str, str]]]] = [
        (390, [{"rule": "overflow"}] * 2),
        (768, []),
    ]
    for width, findings in pages:
        image = tmp_path / f"home-{width}.png"
        image.with_suffix(".json").write_text(
            json.dumps(
                {
                    "width": width,
                    "findings": findings,
                    "route": "/",
                    "commit": "a" * 40,
                    "dirty": True,
                }
            )
        )
        images.append(image)

    assert page_line("home", images) == (
        f"browser: home at /: 390 px overflow x2 (commit {'a' * 12}, uncommitted screen changes)",
        True,
    )
    assert page_line("home", images[1:])[1] is False


def test_two_states_of_one_route_with_other_steps_are_not_one_screen() -> None:
    from ui_regress import _same_screen

    shared = {"route": "/team", "width": 390, "steps": ["click"]}
    invite = {**shared, "replay": {"url": "u", "steps": [["click", "#invite"]]}}
    edit = {**shared, "replay": {"url": "u", "steps": [["click", "#edit"]]}}

    assert not _same_screen(invite, edit)
    assert _same_screen(invite, {**invite})
    assert not _same_screen(shared, edit)
    assert not _same_screen(edit, shared)
    plain: dict[str, object] = {"route": "/team", "width": 390, "steps": []}
    assert _same_screen(plain, {**plain, "replay": {"url": "u", "steps": []}})
    from ui_regress import _base_steps

    guide = _base_steps("a" * 40, "dialog", edit)
    assert "browser capture --states" in guide
    assert "dialog-base" in guide
    assert "browser measure" not in guide
    measured_guide = _base_steps("a" * 40, "dialog", shared)
    assert "browser measure" in measured_guide
    assert "<url>/team" in _base_steps(
        "base", "head", {**plain, "manual_start": "/home"}
    )


def test_replay_root_url_spellings_keep_the_same_positional_finding() -> None:
    from ui_proof import _unchanged_findings_problem, unrecorded

    finding = {"rule": "nested-card", "at": "Details", "element_path": "main > section"}
    base, head = (
        {
            "route": "/",
            "steps": ["click"],
            "replay": {"url": url, "steps": [["click", "#show"]]},
            "findings": [finding],
        }
        for url in ("http://localhost:3000", "http://localhost:3000/")
    )
    assert unrecorded(head, base) == []
    head.pop("steps")
    assert _unchanged_findings_problem(base, head, 390) is None


def test_withheld_start_route_cannot_prove_a_positional_finding() -> None:
    from ui_proof import unrecorded

    finding = {"rule": "nested-card", "at": "Details", "element_path": "main > section"}
    base = {"route": "/dashboard", "findings": [finding]}
    steps: list[list[str]] = []
    head = {**base, "replay": {"steps": steps}}
    assert unrecorded(head, base) == [finding]


def test_each_tool_step_runs_in_its_own_process_group(
    tmp_path: Path, browser: ModuleType
) -> None:
    seen = tmp_path / "group.txt"
    tool = tmp_path / "agent-browser"
    tool.write_text(f'#!/bin/sh\necho "$$ $(ps -o pgid= -p $$)" > {seen}\n')
    tool.chmod(0o755)
    folder = browser.output_folder(tmp_path)
    browser.limit_sessions(str(tool), folder, "s")

    browser.require(browser.run_tool(str(tool), folder, "s", "open", "x"))
    process, group = seen.read_text().split()
    assert process == group
