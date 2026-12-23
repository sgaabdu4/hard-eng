"""A capture keeps no picture of an error page, a blank page or a sign-in page, and waits for late images."""

import json
import time
from pathlib import Path
from types import ModuleType

import pytest
from png_reader import decode
from test_browser import LOGIN, Site, is_red, page, session
from ui_capture import findings_code

RED_SQUARE = (
    '<svg xmlns="http://www.w3.org/2000/svg" width="60" height="60">'
    '<rect width="60" height="60" fill="#f00"/></svg>'
)
LATE_IMAGE = (
    "<p>Hi</p><script>addEventListener('load', () => setTimeout(() => {"
    "const image = new Image(); image.src = '/slow.svg';"
    "image.style = 'position:absolute;left:0;top:100px;width:60px;height:60px';"
    "document.body.append(image); }, 50));</script>"
)
ALWAYS_BUSY = """<p>Hi</p><script>
const note = document.querySelector('p');
const finish = (text) => {
  clearInterval(poll);
  note.textContent = text;
};
const poll = setInterval(() => {
  fetch('/data.json').then(response => response.json()).then(items => {
    if (!items.length) finish('No items yet');
  }, () => finish('The data request failed'));
}, 100);
</script>"""
PLAIN_GET = Site.do_GET


def extra_routes(handler: Site) -> None:
    if handler.path == "/broken":
        handler.reply(500, "<p>Server error</p>")
    elif handler.path == "/slow.svg":
        time.sleep(1.5)
        handler.send_response(200)
        handler.send_header("Content-Type", "image/svg+xml")
        handler.end_headers()
        handler.wfile.write(RED_SQUARE.encode())
    elif handler.path.startswith("/login?"):
        handler.reply(200, LOGIN)
    elif handler.path == "/private":
        handler.reply(302, "", ("Location", "/login?next=/private"))
    else:
        PLAIN_GET(handler)


@pytest.fixture
def routes(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(Site, "do_GET", extra_routes)


def capture(browser: ModuleType, root: Path, url: str, name: str, *extra: str) -> int:
    return int(
        browser.browser_command(
            root, ["capture", url, "--session", session(), "--name", name, *extra]
        )
    )


def kept(root: Path, name: str) -> list[Path]:
    return sorted((root / ".hard-eng/browser").glob(f"{name}-*.png"))


@pytest.mark.parametrize(
    ("path", "status"), [("/broken", 500), ("/missing.html", 404)], ids=["500", "404"]
)
@pytest.mark.usefixtures("routes")
def test_a_capture_of_an_error_page_fails_with_its_status(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
    path: str,
    status: int,
) -> None:
    assert capture(browser, tmp_path, f"{site}{path}", "error") == 1
    assert f"the page answered HTTP {status}" in capsys.readouterr().err
    assert kept(tmp_path, "error") == []


def test_a_capture_of_a_blank_page_fails(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
) -> None:
    page(tmp_path, "blank.html", "<div id=root></div><script>1</script>")
    assert capture(browser, tmp_path, f"{site}/blank.html", "blank") == 1
    assert "the page is blank" in capsys.readouterr().err
    assert kept(tmp_path, "blank") == []


DRAWN = {
    "a-canvas": "<canvas width=40 height=40></canvas>",
    "an-svg": RED_SQUARE,
    "a-custom-element-such-as-a-flutter-view": "<flutter-view></flutter-view>",
    "a-coloured-box": "<div style='width:40px;height:40px;background:#def'></div>",
}


@pytest.mark.parametrize("body", DRAWN.values(), ids=DRAWN)
def test_a_page_with_no_text_that_draws_something_is_not_blank(
    tmp_path: Path, site: str, browser: ModuleType, body: str
) -> None:
    page(tmp_path, "drawn.html", body)
    assert capture(browser, tmp_path, f"{site}/drawn.html", "drawn") == 0


LAZY_IN_VIEW = (
    "<p>Hi</p><img loading=lazy src=/slow.svg alt=''"
    " style='position:absolute;left:0;top:100px;width:60px;height:60px'>"
)


@pytest.mark.parametrize(
    "body", [LATE_IMAGE, LAZY_IN_VIEW], ids=["added-after-load", "lazy-in-view"]
)
@pytest.mark.usefixtures("routes")
def test_a_capture_waits_for_an_image_that_the_page_adds_after_its_load(
    tmp_path: Path, site: str, browser: ModuleType, body: str
) -> None:
    page(tmp_path, "late.html", body)
    code = capture(browser, tmp_path, f"{site}/late.html", "late")
    assert code == findings_code(tmp_path / ".hard-eng/browser", "late")
    for image in kept(tmp_path, "late"):
        _, _, rows, step = decode(image)
        assert is_red(rows, step, 30, 130)


def check_images(images: list[Path], count: int = 3) -> None:
    assert len(images) == count
    for image in images:
        _, _, rows, step = decode(image)
        assert is_red(rows, step, 20, 120), image.name


def signed_out_state(root: Path, site: str) -> Path:
    config = {
        "packages": list[str](),
        "shared": list[str](),
        "browser": {
            "roles": {
                "admin": {
                    "url": f"{site}/login",
                    "username_env": "HE_TEST_USER",
                    "password_env": "HE_TEST_PASSWORD",
                }
            }
        },
    }
    (root / "hard-eng.gates.json").write_text(json.dumps(config))
    state = root / ".hard-eng/browser/state/admin.json"
    state.parent.mkdir(parents=True)
    state.write_text(json.dumps({"cookies": [], "origins": []}))
    return state


@pytest.mark.usefixtures("routes")
def test_a_capture_with_a_saved_sign_in_that_lands_on_the_sign_in_page_fails(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
) -> None:
    state = signed_out_state(tmp_path, site)
    code = capture(browser, tmp_path, f"{site}/private", "out", "--state", str(state))
    assert code == 1
    err = capsys.readouterr().err
    assert f"the page went to the admin sign-in page {site}/login" in err
    assert "browser signin admin" in err
    assert kept(tmp_path, "out") == []


@pytest.mark.usefixtures("routes")
def test_a_capture_of_the_sign_in_page_itself_with_a_saved_sign_in_passes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    state = signed_out_state(tmp_path, site)
    state.write_text(
        json.dumps({"cookies": [], "origins": [{"origin": site, "localStorage": []}]})
    )
    code = capture(browser, tmp_path, f"{site}/login", "in", "--state", str(state))
    assert code == findings_code(tmp_path / ".hard-eng/browser", "in")


def test_state_redirect_without_requests_names_signin(
    tmp_path: Path, site: str, browser: ModuleType, capsys: pytest.CaptureFixture[str]
) -> None:
    state = signed_out_state(tmp_path, site)
    page(
        tmp_path,
        "private.html",
        '<p>Private</p><script>location.replace("/login")</script>',
    )
    assert (
        capture(browser, tmp_path, f"{site}/private.html", "out", "--state", str(state))
        == 1
    )
    error = capsys.readouterr().err
    assert f"the page went to the admin sign-in page {site}/login" in error
    assert "browser signin admin" in error
    assert kept(tmp_path, "out") == []


def test_a_page_still_busy_at_the_settle_limit_is_marked_in_its_record(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
) -> None:
    page(tmp_path, "busy.html", ALWAYS_BUSY)
    (tmp_path / "pages/data.json").write_text("[1]")
    page(tmp_path, "calm.html", "<p>Hi</p>")
    assert capture(browser, tmp_path, f"{site}/busy.html", "busy") == 0
    assert capture(browser, tmp_path, f"{site}/calm.html", "calm") == 0
    assert "still busy when the settle limit ended" in capsys.readouterr().err
    folder = tmp_path / ".hard-eng/browser"
    for width in (390, 768, 1280):
        assert json.loads((folder / f"busy-{width}.json").read_text())["settle_limit"]
        assert "settle_limit" not in json.loads(
            (folder / f"calm-{width}.json").read_text()
        )
