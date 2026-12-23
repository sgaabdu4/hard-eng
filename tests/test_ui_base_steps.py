"""The printed steps for the base capture of a page that was measured by hand are commands that run as printed."""

import json
import re
import shlex
import shutil
from pathlib import Path
from types import ModuleType

import capture_fresh
import pytest
from conftest import git
from test_browser import open_sessions, page, session
from test_local_ui_proof import DESIGN, web_change_repo
from test_ui_regress_app_commit import run_printed

LAUNCHER = "python3 .hooks/hard-eng.py"
BROWSER = f"{LAUNCHER} browser"
STEP = f"{BROWSER} --session <fresh-name>"
CARDS = (
    "<section class=card><h2>Plan</h2><div class=card><h3>Details</h3></div></section>"
)
SMALL = '<button style="width:20px;height:20px;padding:0">x</button>'


def signed_page(content: str) -> str:
    """A page that shows `content` only to a signed-in visitor."""
    return (
        "<style>.card{border:1px solid #ccc;border-radius:12px;padding:16px}</style>"
        "<main><h1>Account</h1><p id=hello>Sign in first.</p></main>"
        "<script>if (localStorage.getItem('signed')) "
        f"document.getElementById('hello').outerHTML = `{content}`;</script>"
    )


CLICKED = signed_page(
    '<button id=open name="open it" onclick="this.insertAdjacentHTML(\'afterend\', '
    "'<button style=width:20px;height:20px;padding:0>x</button>')\">Open</button>"
)
MOVED = CLICKED.replace(
    'onclick="', "onclick=\"history.pushState({}, '', '/account/5');"
)
HASHED = (
    "<main><h1>Account</h1><div id=view></div></main><script>const draw = () => {"
    "document.getElementById('view').innerHTML = location.hash === '#/b' ? "
    "`<button id=open onclick=\"this.insertAdjacentHTML('afterend', "
    "'<button style=width:20px;height:20px;padding:0>x</button>')\">Open</button>` : '<p>Other.</p>'};"
    "addEventListener('hashchange', draw); draw()</script>"
)
NAMED = "\"[name='open it']\""
HAND: dict[str, object] = {
    "route": "/account",
    "manual_start": "/account",
    "width": 1280,
    "viewport_height": 700,
}


def commands(message: str) -> list[str]:
    return [
        item
        for item in re.findall(r"`([^`]+)`", message)
        if item.startswith(("git switch", BROWSER))
    ]


def filled(command: str, name: str, state: Path, target: str) -> str:
    """The printed command with the session name, the sign-in file and the click target that its text asks for."""
    return (
        command.replace("<fresh-name>", name)
        .replace("'<target>'", target)
        .replace(" set viewport", f" --state {shlex.quote(str(state))} set viewport")
    )


@pytest.mark.parametrize(
    ("content", "height", "target", "rules", "script", "way"),
    [
        (CLICKED, 900, "'#open'", {"tap-size"}, "", ()),
        (signed_page(CARDS + SMALL), 700, "", {"tap-size", "nested-card"}, "", ()),
        (CLICKED, 900, "'#open'", {"tap-size"}, "window.route = 'orders';\n", ()),
        (CLICKED, 900, NAMED, {"tap-size"}, "", ()),
        (
            CLICKED,
            900,
            "'#open'",
            {"tap-size"},
            "",
            ("list", "click '#go'", "wait 1000"),
        ),
        (CLICKED, 900, "'#open'", {"tap-size"}, "", ("list", "open <account>")),
        (MOVED, 900, "'#open'", {"tap-size"}, "", ("account", "reload")),
        (signed_page(CARDS + SMALL), 700, "", {"nested-card"}, "", ("redirect",)),
        (HASHED, 900, "'#open'", {"tap-size"}, "", ("account", "open <account>#/b")),
    ],
    ids=[
        "a-hand-step",
        "an-own-window-height-with-a-finding-at-a-place",
        "a-start-script",
        "a-target-with-quotes",
        "a-page-that-a-link-of-another-page-opened",
        "a-second-open",
        "a-reload-then-a-click-that-changes-only-the-address",
        "a-redirect-with-a-finding-at-a-place",
        "a-second-open-that-changes-only-the-part-after-the-hash",
    ],
)
def test_the_printed_hand_measure_steps_take_the_base_capture(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    site: str,
    browser: ModuleType,
    content: str,
    height: int,
    target: str,
    rules: set[str],
    script: str,
    way: tuple[str, ...],
) -> None:
    from ui_regress import old_finder

    root = web_change_repo(tmp_path / "app", design=DESIGN)
    monkeypatch.setenv("CI", "")
    (root / ".git/info/exclude").write_text(
        ".hard-eng/\n.hooks/hard-eng.py\n.hooks/__pycache__/\n"
    )
    hooks = Path(capture_fresh.__file__).parent
    (root / ".hooks").mkdir(exist_ok=True)
    shutil.copyfile(hooks / "hard-eng.py", root / ".hooks/hard-eng.py")
    (tmp_path / "pages/account").mkdir()
    page(tmp_path, "account/index.html", content)
    page(tmp_path, "list.html", "<main><a id=go href=/account/>Account</a></main>")
    state = tmp_path / "signed.json"
    signing = session()
    for step in (
        f"open {site}/account/",
        "eval \"localStorage.setItem('signed','yes')\"",
        f"state save {state}",
        "close",
    ):
        run_printed(root, f"{BROWSER} --session {signing} {step}", site)

    head_name, scripted = session(), ""
    if script:
        (tmp_path / "route.js").write_text(script)
        scripted = f"--init-script {tmp_path / 'route.js'}"
    opened, *between = way or ("account",)
    pages = {
        "list": f"{site}/list.html",
        "account": f"{site}/account/",
        "redirect": f"{site}/account",
    }
    for command in (
        f"--session {head_name} {scripted} --state {state} set viewport 1280 {height}",
        f"--session {head_name} open {pages[opened]}",
        *(
            f"--session {head_name} {step.replace('<account>', pages['account'])}"
            for step in between
        ),
        *([f"--session {head_name} click {target}"] if target else []),
        *([f"--session {head_name} wait 1000"] if way and target else []),
        f"measure --session {head_name} --name after",
        f"--session {head_name} close",
    ):
        run_printed(root, f"{BROWSER} {command}", site)
    head = json.loads((root / ".hard-eng/browser/after-1280.json").read_text())
    assert rules <= {item["rule"] for item in head["findings"]}
    assert head["viewport_height"] == height

    base, tip = git(root, "rev-parse", "origin/main"), git(root, "rev-parse", "HEAD")
    judge = old_finder(root, root, lambda: base, tip)
    message = judge(head)
    assert message
    name = session()
    for command in commands(message):
        run_printed(
            root,
            filled(command, name, state, target).replace(
                "--init-script '<file>'", scripted
            ),
            site,
        )
    git(root, "switch", "-q", "-")

    assert git(root, "rev-parse", "HEAD") == tip
    assert name not in open_sessions(browser, root)
    assert old_finder(root, root, lambda: base, tip)(head) is None


def test_the_hand_measure_steps_are_commands() -> None:
    from ui_regress import _base_steps

    steps = _base_steps("abc123", "orders", HAND | {"steps": ["click"]})

    assert commands(steps) == [
        "git switch --detach abc123",
        f"{STEP} set viewport 1280 700",
        f"{STEP} open '<url>/account'",
        f"{STEP} click '<target>'",
        f"{BROWSER} measure --session <fresh-name> --name orders-base",
        f"{STEP} close",
    ]
    assert "put `--state '<file>'` before `set`" in steps
    assert "replace each place such as `'<target>'`, its quotes included" in steps
    assert "before a target such as `@e1`, run `snapshot`" in steps


@pytest.mark.parametrize(
    ("record", "opened"),
    [
        ({"loaded_route": "/orders", "navigation_steps": ["click"]}, "/orders"),
        (
            {
                "loaded_route": "/list",
                "manual_start": "/orders",
                "navigation_steps": ["navigation"],
            },
            "/list",
        ),
        ({"loaded_route": "/orders/", "manual_start": "/orders"}, "/orders"),
        ({"manual_start": "/orders", "navigation_steps": ["wait"]}, "/orders"),
        ({"manual_start": "/list", "navigation_steps": ["navigation"]}, "/orders/5"),
        ({"manual_start": "/list", "navigation_steps": ["find click"]}, "/orders/5"),
    ],
    ids=[
        "the-load",
        "not-the-start",
        "a-redirect",
        "old-wait",
        "old-second-open",
        "old-click",
    ],
)
def test_the_steps_open_the_page_of_the_last_load(
    record: dict[str, object], opened: str
) -> None:
    from ui_regress import _base_steps

    head = {"route": "/orders/5", "width": 390, "steps": ["click"], **record}

    assert f"{STEP} open '<url>{opened}'" in commands(_base_steps("abc", "o", head))


@pytest.mark.parametrize(
    ("verb", "words"),
    [
        ("dblclick", "dblclick '<target>'"),
        ("tap", "tap '<target>'"),
        ("check", "check '<target>'"),
        ("uncheck", "uncheck '<target>'"),
        ("fill", "fill '<target>' '<text>'"),
        ("type", "type '<target>' '<text>'"),
        ("select", "select '<target>' '<value>'"),
        ("drag", "drag '<target>' '<to>'"),
        ("upload", "upload '<target>' '<file>'"),
        ("download", "download '<target>' '<file>'"),
        ("press", "press '<key>'"),
        ("key", "key '<key>'"),
        ("keydown", "keydown '<key>'"),
        ("keyup", "keyup '<key>'"),
        ("keyboard type", "keyboard type '<text>'"),
        ("keyboard inserttext", "keyboard inserttext '<text>'"),
        ("mouse down", "mouse down"),
        ("mouse up", "mouse up"),
        ("find click", "find '<locator>' '<value>' click"),
        ("find fill", "find '<locator>' '<value>' fill '<text>'"),
    ],
)
def test_each_kind_of_hand_step_is_a_command(verb: str, words: str) -> None:
    from ui_regress import _base_steps

    steps = _base_steps("abc123", "orders", HAND | {"steps": [verb]})

    assert commands(steps)[3] == f"{STEP} {words}"
    assert ("takes `--name` or `nth`" in steps) is verb.startswith("find ")


def test_every_noted_kind_of_step_has_a_command() -> None:
    from browser_notes import INPUT_VERBS
    from ui_base_steps import STEP_ARGUMENTS

    assert INPUT_VERBS <= STEP_ARGUMENTS.keys()


@pytest.mark.parametrize(
    ("loaded", "measured", "kept"),
    [
        ("/a?tab=1", "/a?tab=1", "/a?tab=1"),
        ("/a?tab=1", "/a?tab=1&row=2", "/a?tab=1"),
        ("/a?code=once-only", "/a", "/a"),
        ("/a?code=once-only&tab=1", "/a?tab=1", "/a"),
        ("/a#code=once-only", "/a", "/a"),
        ("/a#/orders", "/a#/orders/5", "/a#/orders"),
        ("/a#/back?code=once-only", "/a#/orders", "/a#/back"),
        ("/a?token=once-only", "/a?token=once-only", None),
    ],
)
def test_the_address_of_the_last_load_keeps_no_part_that_the_page_removed(
    tmp_path: Path, loaded: str, measured: str, kept: str | None
) -> None:
    from ui_measure import write_record

    image = tmp_path / "a-390.png"
    image.write_bytes(b"image")
    site = "https://app.example.test"
    record = write_record(
        tmp_path, image, 390, [], site + measured, loaded_url=site + loaded
    )

    assert json.loads(record.read_text()).get("loaded_route") == kept
    assert "once-only" not in record.read_text().replace(measured, "")
