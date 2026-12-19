"""`browser capture --states` takes each listed state after its steps, `--again` retakes one from its record, and capture exits 1 on findings."""

import json
import subprocess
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
    assert record["replay"] == {"url": url, "steps": STEPS, "opening": "fresh"}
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


def test_a_click_on_a_control_the_page_lacks_writes_an_absent_record(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
) -> None:
    page(tmp_path, "plain.html", "<p>Plain</p>")
    url = f"{site}/plain.html"
    steps = [["click", "#gone"], ["wait", "#late"]]
    states = tmp_path / "states.json"
    states.write_text(json.dumps([{"name": "gone", "url": url, "steps": steps}]))
    folder = tmp_path / ".hard-eng/browser"

    assert capture(browser, tmp_path, "--states", str(states)) == 1
    seen = capsys.readouterr()
    assert (
        "browser: gone: click step 1 finds no element at 390 px, 768 px, 1280 px"
        in seen.err
    )
    assert seen.out.split() == [
        str(folder / f"gone-{w}.json") for w in (390, 768, 1280)
    ]
    assert not list(folder.glob("gone-*.png"))
    for width in (390, 768, 1280):
        record = json.loads((folder / f"gone-{width}.json").read_text())
        assert record["absent"] == {"step": 0}
        assert record["replay"] == {"url": url, "steps": steps, "opening": "fresh"}
        assert (record["width"], record["viewport_height"]) == (width, 900)
        assert "image" not in record and "sha256" not in record

    states.write_text(
        json.dumps([{"name": "bad", "url": url, "steps": [["click", "#gone["]]}])
    )
    assert capture(browser, tmp_path, "--states", str(states)) == 1
    assert "agent-browser failed" in capsys.readouterr().err
    assert not list(folder.glob("bad-*"))


def test_a_real_absent_record_opens_the_exit_and_marks_findings_new(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import ui_regress
    from conftest import git
    from test_local_ui_proof import clear_ci
    from test_ui_regress import WHOLE, every, problem, screen
    from test_ui_regress_absent import STEPS, anchor, base_of, images, replayed

    clear_ci(monkeypatch)
    page(tmp_path, "plain.html", "<p>Plain</p>")
    url = f"{site}/plain.html"
    root = screen(tmp_path / "repo", every(WHOLE), None)
    base = base_of(root)
    replayed(root, "after", url)
    anchor(root, base, url)
    states = tmp_path / "states.json"
    states.write_text(json.dumps([{"name": "after-base", "url": url, "steps": STEPS}]))

    assert capture(browser, root, "--states", str(states)) == 1
    for image in images(root, "after-base"):
        record = image.with_suffix(".json")
        data = json.loads(record.read_text())
        assert data["absent"] == {"step": 0}
        data.update(commit=base, dirty=False)
        record.write_text(json.dumps(data))
    assert problem(root) == ""
    head = json.loads(images(root, "after")[0].with_suffix(".json").read_text())
    head["findings"] = [{"rule": "text-size", "check": "Save"}]
    found = ui_regress.old_finder(
        root, root, lambda: base, git(root, "rev-parse", "HEAD")
    )(head)
    assert found is not None and "does not exist at the base" in found


@pytest.mark.parametrize(
    ("before", "after", "allowed"),
    [
        (("http://h/a", False), ("http://h/a", False), True),
        (("http://h/b", False), ("http://h/a", False), False),
        (("http://h/a", True), ("http://h/a", False), False),
        (("http://h/a", False), ("http://h/a", True), False),
        (("http://h/a", False), ("http://h/sign-in", False), False),
        (("http://h/a?next=1", False), ("http://h/a?next=1", False), False),
    ],
)
def test_an_absent_record_needs_the_asked_route_and_a_settled_page(
    before: tuple[str, bool], after: tuple[str, bool], allowed: bool
) -> None:
    from browser_states import absent_allowed

    assert absent_allowed("http://h/a", before, after) is allowed


def test_the_page_line_names_absent_and_taken_widths(tmp_path: Path) -> None:
    from browser_states import absent_record, page_line
    from ui_measure import write_record

    folder = tmp_path / ".hard-eng/browser"
    folder.mkdir(parents=True)
    images = [folder / f"p-{width}.png" for width in (390, 768, 1280)]
    absent_record(tmp_path, images[0], 390, 0, "fresh")
    shown: list[list[dict[str, object]]] = [[{"rule": "text-size"}], []]
    for image, findings in zip(images[1:], shown, strict=True):
        image.write_bytes(image.name.encode())
        write_record(tmp_path, image, int(image.stem[2:]), findings, "/a")
    line, found = page_line("p", images)
    assert found
    assert line.startswith("browser: p at /a: 768 px text-size x1; ")
    assert "click step 1 finds no element at 390 px" in line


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
        "https://example.com/login?next=http%253A%252F%252Fservice%253A%2540127.0.0.1%252Forders",
        "https://example.com/login?next=http%25253A%25252F%25252Fuser%25253Apass%252540127.0.0.1%25252Forders",
        "https://example.com/preview/http%3A%2F%2Fuser%3Apass%40localhost%2Forders",
        "https://example.com/preview/http://user:pass@localhost/orders",
        "https://example.com/preview/http://user:part%2Fpass@localhost/orders",
        "https://example.com/login?next=http://user:part%2Fpass@localhost/orders",
        "https://example.com/preview/http%3A%2F%2Flocalhost%2Fpreview%2Fhttp%253A%252F%252Fuser%253Apass%2540localhost%252Forders",
        "https://example.com/#/preview/http://user:pass@localhost/orders",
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


def test_replay_root_url_spellings_keep_the_same_positional_finding(
    tmp_path: Path,
) -> None:
    from test_ui_regress import ordinary_history
    from ui_proof import unrecorded
    from ui_unchanged import _unchanged_findings_problem

    finding = {"rule": "nested-card", "at": "Details", "element_path": "main > section"}
    base, head = (
        {
            "route": "/",
            "steps": ["click"],
            "replay": {"url": url, "steps": [["click", "#show"]], "opening": "fresh"},
            "findings": [finding],
        }
        for url in ("http://localhost:3000", "http://localhost:3000/")
    )
    assert unrecorded(head, base) == []
    head.pop("steps")
    assert (
        _unchanged_findings_problem(base, head, 390, ordinary_history(tmp_path)) is None
    )


def test_withheld_start_route_cannot_prove_a_positional_finding() -> None:
    from ui_proof import unrecorded

    finding = {"rule": "nested-card", "at": "Details", "element_path": "main > section"}
    base = {"route": "/dashboard", "findings": [finding]}
    steps: list[list[str]] = []
    head = {**base, "replay": {"steps": steps}}
    assert unrecorded(head, base) == [finding]


@pytest.mark.parametrize(
    "pattern",
    [
        "/invite/{token}/accept",
        "//{token}/accept",
        "/#/invite/{token}",
        "/#!/invite/{token}",
        "/#{token}",
        "/%2Finvite%2F{token}%2Faccept",
        "/login?next=%2Finvite%2F{token}",
        "/download/{token}.archive.pdf",
        "/download/invoice.{token}.pdf",
        "/download/invoice-{token}.pdf",
        "/download/{token}/preview/https://hooks.slack.com/services/TTEST/BTEST/sample-signature",
        "/download?file=invoice.{token}.pdf",
        "/login?next=%2Fdownload%2F{token}.pdf",
        "/login?next=%2Flogin%3Fnext%3D%252Finvite%252F{token}",
        "/invite;token={token}",
        "/#/invite;token={token}",
        "/login?next=%2Finvite%3Btoken%3D{token}",
        "/login?next=reset%3Btoken%3D{token}",
        "/#%2Finvite%3Ftoken%3D{token}",
        "/#!/callback&theme=dark&access_token={token}",
        "/#!/invite/{token}&lang=en",
        "/#/invite/{token}#confirm",
        "/callback?authorization=Bearer+{token}",
        "/#access_token={token}&state=/orders?tab=current",
        "/#access_token%3D{token}%26token_type%3DBearer",
        "/login?next=http%253A%252F%252Fname%253A{token}%2540127.0.0.1%252Forders",
        "/preview/http%3A%2F%2Fname%3A{token}%40localhost%2Forders",
        "/preview/https%3A%2F%2Fexample.com%2Fcallback%23access_token%3D{token}",
    ],
)
def test_a_signed_path_is_removed_from_browser_evidence(
    tmp_path: Path, pattern: str
) -> None:
    from browser_notes import position_file, record_action, session_position
    from ui_measure import write_record

    header, payload = "eyJhbGciOiJIUzI1NiJ9", "eyJzdWIiOiJ1In0"
    token = f"{header}.{payload}.sample-signature"
    route = pattern.format(token=token)
    record_action(tmp_path, ["--session", "invite", "open", f"http://localhost{route}"])
    assert token not in position_file(tmp_path, "invite").read_text()
    assert session_position(tmp_path, "invite", float("inf"))[0] == ""

    image = tmp_path / "page.png"
    image.write_bytes(b"capture")
    capture = write_record(tmp_path, image, 390, [], route)
    assert token not in capture.read_text()
    assert json.loads(capture.read_text())["route_redacted"] is True


def test_a_safe_nested_redirect_keeps_its_empty_query() -> None:
    from route_privacy import recorded_route

    route = "/login?next=%2Forders%3F"
    assert recorded_route(route) == route


def test_a_double_encoded_query_email_is_left_out_of_capture_evidence(
    tmp_path: Path,
) -> None:
    from browser_notes import position_file, record_action, session_position
    from ui_measure import write_record

    route = "/login?email=person%2540example.com&tab=current"
    record_action(tmp_path, ["--session", "login", "open", f"http://localhost{route}"])
    assert "person" not in position_file(tmp_path, "login").read_text()
    assert session_position(tmp_path, "login", float("inf"))[0] == ""

    image = tmp_path / "login.png"
    image.write_bytes(b"capture")
    capture = write_record(tmp_path, image, 390, [], route)
    assert json.loads(capture.read_text())["route"] == "/login?tab=current"


def test_a_webhook_open_does_not_save_its_path(tmp_path: Path) -> None:
    from browser_notes import position_file, record_action, session_position
    from browser_states import Page, keep_replay
    from ui_measure import write_record

    token = "synthetic-" + "sample-credential"
    url = "https://discord.com/api/webhooks/12345/" + token
    record_action(tmp_path, ["--session", "preview", "open", url])
    assert token not in position_file(tmp_path, "preview").read_text()
    assert session_position(tmp_path, "preview", float("inf"))[0] == ""

    image = tmp_path / "preview.png"
    image.write_bytes(b"capture")
    record = write_record(tmp_path, image, 390, [], url)
    keep_replay([image], Page("preview", url, []))
    assert token not in record.read_text()
    saved = json.loads(record.read_text())
    assert saved["route_redacted"] is True
    assert "url" not in saved["replay"]


@pytest.mark.parametrize("form", ["literal", "encoded", "encoded-relative"])
def test_a_webhook_is_removed_from_a_preview_path(form: str) -> None:
    from urllib.parse import quote

    from route_privacy import recorded_route

    destination = "https://hooks.slack.com/services/" + "TTEST/BTEST/sample-signature"
    if form == "encoded-relative":
        destination = destination.removeprefix("https:")
    route = "/preview/" + (
        destination if form == "literal" else quote(destination, safe="")
    )
    assert recorded_route(route) == "/preview/[hidden]"


@pytest.mark.parametrize("prefix", ["https://example.com", ""])
def test_an_encoded_destination_does_not_keep_an_email(prefix: str) -> None:
    from urllib.parse import quote

    from route_privacy import recorded_route

    destination = f"{prefix}/profile/person%40example.com"
    assert (
        recorded_route("/preview/" + quote(destination, safe="")) == "/preview/[hidden]"
    )


@pytest.mark.parametrize(
    ("flag", "value", "kind"),
    [
        ("--headers", '{"X-Preview-Variant":"archive"}', "network"),
        ("--user-agent", "FixtureBrowser/1", "user-agent"),
        ("--proxy", "http://localhost:9999", "network"),
        ("--args", "--force-prefers-reduced-motion", "browser-args"),
        ("--config", "fixture-browser.json", "browser-args"),
        ("--profile", "fixture-browser-profile", "browser-args"),
    ],
)
def test_open_with_options_records_an_override_without_the_value(
    tmp_path: Path, flag: str, value: str, kind: str
) -> None:
    from browser_notes import position_file, record_action, session_position

    record_action(
        tmp_path,
        ["--session", "orders", flag, value, "open", "http://localhost/orders"],
    )
    assert session_position(tmp_path, "orders", float("inf"))[2] == [kind]
    assert value not in position_file(tmp_path, "orders").read_text()


def test_an_open_option_does_not_replace_its_route(tmp_path: Path) -> None:
    from browser_notes import record_action, session_position

    record_action(
        tmp_path, ["--session", "orders", "open", "--json", "http://localhost/orders"]
    )
    assert session_position(tmp_path, "orders", float("inf"))[0] == "/orders"


@pytest.mark.parametrize(
    "option", [("--cdp", "http://localhost:9222"), ("--auto-connect",)]
)
def test_open_attached_browser_cannot_prove_a_direct_open(
    tmp_path: Path, option: tuple[str, ...]
) -> None:
    from browser_notes import record_action, session_position
    from ui_regress import _same_positional_screen

    opening = ["--session", "orders", "open", "https://example.test/orders"]
    record_action(tmp_path, [*option, *opening])
    route, _, context = session_position(tmp_path, "orders", float("inf"))
    ordinary = {"route": "/orders", "manual_start": "/orders", "width": 390}
    attached = {**ordinary, "manual_start": route, "navigation_steps": context}
    assert not _same_positional_screen(ordinary, attached)


@pytest.mark.parametrize("encoded", [False, True])
def test_padded_password_in_preview_fragment_is_not_saved(encoded: bool) -> None:
    from urllib.parse import quote

    from route_privacy import capture_location

    destination = "https://sample:preview-test=@example.test/orders"
    fragment = quote(destination, safe="") if encoded else destination
    route, redacted = capture_location(f"https://example.test/preview#{fragment}")
    assert redacted and "preview-test" not in route


def test_open_in_an_unknown_existing_session_cannot_prove_the_route(
    tmp_path: Path,
) -> None:
    from browser_notes import record_action, session_position

    record_action(
        tmp_path,
        ["--session", "orders", "open", "http://localhost/orders"],
        reused=True,
    )
    assert session_position(tmp_path, "orders", float("inf"))[0] == ""


def test_launch_arguments_from_the_environment_mark_the_opening(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from browser_notes import position_file, record_action, session_position

    flag = "--force-prefers-reduced-motion"
    monkeypatch.setenv("AGENT_BROWSER_ARGS", flag)
    record_action(tmp_path, ["--session", "orders", "open", "http://localhost/orders"])
    assert session_position(tmp_path, "orders", float("inf"))[2] == ["browser-args"]
    assert flag not in position_file(tmp_path, "orders").read_text()


@pytest.mark.parametrize(
    "step", [("network", "route", "**/api", "--abort"), ("set", "device", "iPhone 13")]
)
def test_setup_overrides_before_open_withhold_positional_proof(
    tmp_path: Path, step: tuple[str, ...]
) -> None:
    from browser_notes import record_action, session_position

    record_action(tmp_path, ["--session", "orders", *step])
    record_action(tmp_path, ["--session", "orders", "open", "http://localhost/orders"])
    assert session_position(tmp_path, "orders", float("inf"))[2]


@pytest.mark.parametrize("replay", [False, True])
def test_redacted_landing_route_cannot_prove_a_positional_finding(
    tmp_path: Path,
    replay: bool,
) -> None:
    from ui_measure import write_record
    from ui_proof import unrecorded

    finding: dict[str, object] = {
        "rule": "nested-card",
        "at": "Details",
        "element_path": "main > section",
    }
    image = tmp_path / "page.png"
    image.write_bytes(b"capture")
    base, head = (
        json.loads(
            write_record(
                tmp_path, image, 390, [finding], f"/invite?token={value}"
            ).read_text()
        )
        for value in ("sample-one", "sample-two")
    )
    assert base["route"] == head["route"] == "/invite"
    if replay:
        base["replay"] = head["replay"] = {
            "url": "http://localhost/invitations",
            "steps": [["click", "#open-invitation"]],
            "opening": "fresh",
        }
    else:
        base["manual_start"] = head["manual_start"] = "/invitations"
    assert unrecorded(head, base) == [finding]
    for record in (base, head):
        del record["route_redacted"]
    assert unrecorded(head, base) == []


def test_old_manual_measurement_cannot_prove_a_positional_finding() -> None:
    from ui_proof import unrecorded

    old = {"rule": "nested-card", "at": "Details"}
    new = {**old, "element_path": "main > section"}
    base = {"route": "/orders", "width": 390, "findings": [old]}
    head = {**base, "manual_start": "/orders", "findings": [new]}
    assert unrecorded(head, base) == [new]


def test_batch_replay_wait_does_not_change_position_history(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    from browser_notes import position_file
    from browser_states import take_steps
    from test_browser import plain_step

    page(tmp_path, "orders.html", OPENS_LATE_TEXT)
    name = session()
    folder = browser.output_folder(tmp_path)
    try:
        plain_step(tmp_path, name, "open", f"{site}/orders.html")
        opening = position_file(folder, name).read_text()
        take_steps(browser.ensure_tool(), folder, name, [["wait", "#show"]])
        assert position_file(folder, name).read_text() == opening
    finally:
        plain_step(tmp_path, name, "close")


@pytest.mark.parametrize("mode", ["plain", "plain-fresh", "click", "wait"])
def test_batch_replay_proves_only_fresh_openings(
    tmp_path: Path, site: str, browser: ModuleType, mode: str
) -> None:
    from test_browser import plain_step
    from ui_position import same_position_state

    page(tmp_path, "orders.html", OPENS_LATE_TEXT)
    tab = session()
    url = f"{site}/orders.html"
    if mode != "plain-fresh":
        plain_step(tmp_path, tab, "open", url)
    args = ["capture", "--session", tab]
    if mode in ("click", "wait"):
        states = tmp_path / "states.json"
        steps = STEPS if mode == "click" else [["wait", "#show"]]
        states.write_text(json.dumps([{"name": "orders", "url": url, "steps": steps}]))
        args.extend(["--states", str(states)])
    else:
        args.extend([url, "--name", "orders"])
    assert browser.browser_command(tmp_path, args) in (0, 1)
    folder = tmp_path / ".hard-eng/browser"
    record = json.loads((folder / "orders-390.json").read_text())
    wider = json.loads((folder / "orders-768.json").read_text())
    assert record["replay"]["url"] == wider["replay"]["url"] == url
    assert same_position_state(record, record) is (mode in ("plain-fresh", "wait"))
    assert same_position_state(wider, wider) is (mode != "plain")
    if mode == "plain-fresh":
        replay: dict[str, object] = {"url": url, "steps": []}
        direct = {**record, "replay": replay}
        assert not same_position_state(record, direct)
        assert not same_position_state(wider, direct)
        assert not same_position_state(direct, {"manual_start": "/orders.html"})
    if mode == "click":
        old = {**wider, "replay": {"url": url, "steps": STEPS}}
        assert not same_position_state(wider, old)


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


TOOL_PAGE = """<h1>Plain page</h1>
<script>
setTimeout(() => {
  const context = document.modelContext ?? navigator.modelContext;
  if (context) {
    context.registerTool({
      name: "ping",
      description: "Answers ok.",
      inputSchema: { type: "object", properties: {} },
      execute: async () => ({ content: [{ type: "text", text: "ok" }] }),
    });
  }
  document.body.dataset.tool = "tried";
}, 800);
</script>"""
TOOL_TRIED = (
    "new Promise(done => { const look = () => "
    "document.body.dataset.tool ? done(1) : setTimeout(look, 20); look(); })"
)


def raw_eval(tool: str, env: dict[str, str], url: str) -> tuple[str, str]:
    run = [tool, "--session", session()]
    try:
        opened = subprocess.run(
            [*run, "open", url], capture_output=True, text=True, check=True, env=env
        )
        shown = subprocess.run(
            [*run, "eval", TOOL_TRIED],
            capture_output=True,
            text=True,
            check=True,
            env=env,
        )
    finally:
        subprocess.run([*run, "close"], capture_output=True, check=False, env=env)
    return opened.stdout, shown.stdout


def test_a_page_with_a_webmcp_tool_still_gives_capture_plain_eval_output(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page(tmp_path, "tools.html", TOOL_PAGE)
    url = f"{site}/tools.html"
    tool = browser.ensure_tool()
    space = browser.checkout_space(browser.output_folder(tmp_path))
    bare = {
        key: value for key, value in space.items() if key != "AGENT_BROWSER_NO_WEBMCP"
    }

    assert "WebMCP" in raw_eval(tool, bare, url)[1]
    opened, shown = raw_eval(tool, space, url)
    assert "WebMCP" not in opened
    assert json.loads(shown) == 1
    browser.browser_command(
        tmp_path, ["capture", url, "--session", session(), "--name", "tools"]
    )
    folder = tmp_path / ".hard-eng/browser"
    for width in (390, 768, 1280):
        assert json.loads((folder / f"tools-{width}.json").read_text())["sha256"]
