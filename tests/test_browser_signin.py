import json
import stat
from pathlib import Path
from types import ModuleType

import pytest
from png_reader import decode
from test_browser import SOURCE, Site, is_red, page, plain_step, session
from test_browser_capture_pages import capture, kept, signed_out_state

TOKEN = "fixture-one"
OTHER = "fixture-other-origin"
SIGNED_IN = (
    '<h1>Account</h1><p id=status>Checking account</p>'
    '<div id=proof style="position:absolute;left:0;top:100px;width:60px;height:60px"></div>'
)
SHOW_STATE = """
function show(signed) {
  document.getElementById("status").textContent = signed ? "Signed in" : "Signed out";
  if (signed) {
    document.documentElement.dataset.signed = "yes";
    document.getElementById("proof").style.background = "red";
  }
}
"""
IDB_READ = """
const reading = indexedDB.open("account", 3);
reading.onsuccess = () => {
  const db = reading.result;
  if (!db.objectStoreNames.contains("people")) { show(false); return; }
  const store = db.transaction("people").objectStore("people");
  const request = store.index("kind").get("session");
  request.onsuccess = () => {
    const value = request.result;
    show(value?.details?.length === 262144 && value?.token.startsWith("fixture-"));
  };
};
"""


def signin(browser: ModuleType, root: Path) -> int:
    return int(browser.browser_command(root, ["signin", "admin", "--session", session()]))


@pytest.fixture
def role(tmp_path: Path, site: str, monkeypatch: pytest.MonkeyPatch) -> Path:
    state = signed_out_state(tmp_path, site)
    state.unlink()
    monkeypatch.setenv("HE_TEST_USER", "fixture-user")
    monkeypatch.setenv("HE_TEST_PASSWORD", "fixture-password")

    def finish(handler: Site) -> None:
        handler.rfile.read(int(handler.headers.get("Content-Length", 0)))
        handler.reply(303, "", ("Location", "/finish.html"))

    monkeypatch.setattr(Site, "do_POST", finish, raising=False)
    return state


def move_to(url: str) -> str:
    return f"location.replace({json.dumps(url)})"


def login_page(root: Path, script: str) -> None:
    page(root, "finish.html", f"<p>Signing in</p><script>{script}</script>")


def write_account(token: str, then: str, details: str = '"x".repeat(262144)') -> str:
    return f"""
const writing = indexedDB.open("account", 3);
writing.onupgradeneeded = () => {{
  const store = writing.result.createObjectStore("people", {{keyPath: "id"}});
  store.createIndex("kind", "kind", {{unique: true}});
}};
writing.onsuccess = () => {{
  const transaction = writing.result.transaction("people", "readwrite");
  transaction.objectStore("people").put({{
    id: 1, kind: "session", token: {json.dumps(token)}, details: {details}
  }});
  transaction.oncomplete = () => {{ {then}; }};
}};
"""


def account_page(root: Path, read: str = IDB_READ) -> None:
    page(root, "app.html", f"{SIGNED_IN}<script>{SHOW_STATE}{read}</script>")


def test_signin_refuses_unrestorable_login(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    login_page(tmp_path, 'window.name = "fixture-session";' + move_to("/app.html"))
    account_page(
        tmp_path, 'if (window.name !== "fixture-session") location.replace("/login");'
    )
    role.write_text("{}")
    assert signin(browser, tmp_path) == 1
    error = capsys.readouterr().err
    assert all(store in error for store in ("cookies", "localStorage", "sessionStorage"))
    assert "IndexedDB" in error
    assert "keeps its sign-in in a place that could not be saved" in error
    assert not role.exists()


def test_local_storage_signin_uses_only_state(
    tmp_path: Path, site: str, browser: ModuleType, role: Path
) -> None:
    login_page(tmp_path, 'localStorage.setItem("fixture", "signed");' + move_to("/app.html"))
    account_page(
        tmp_path, 'show(localStorage.getItem("fixture") === "signed");'
    )
    assert signin(browser, tmp_path) == 0
    assert list(role.parent.iterdir()) == [role]
    capture(browser, tmp_path, f"{site}/app.html", "local", "--state", str(role))
    check_images(kept(tmp_path, "local"))



def check_images(images: list[Path], count: int = 3) -> None:
    assert len(images) == count
    for image in images:
        _, _, rows, step = decode(image)
        assert is_red(rows, step, 20, 120), image.name


@pytest.mark.parametrize("result", ["late", "wrong", "same-url"])
def test_signin_waits_and_distinguishes_the_login_result(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    result: str,
) -> None:
    if result == "late":
        login_page(tmp_path, 'setTimeout(() => location.replace("/app.html"), 200);')
        account_page(tmp_path, "show(true);")
    else:
        original = Site.do_GET

        def outcome(handler: Site) -> None:
            if handler.path == "/login?submitted":
                if result == "same-url":
                    handler.reply(200, "<p>Account</p>")
                    return
                handler.path = "/login"
            original(handler)

        monkeypatch.setattr(Site, "do_GET", outcome)
        login_page(tmp_path, move_to("/login?submitted"))
    assert signin(browser, tmp_path) == (1 if result == "wrong" else 0)
    output = capsys.readouterr().err
    if result == "wrong":
        assert "the sign-in did not complete" in output
        assert not role.exists()
    if result == "same-url":
        assert "the saved sign-in check cannot tell" in output


def test_signin_uses_only_the_landing_path_and_replaces_state(
    tmp_path: Path, browser: ModuleType, role: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    seen: list[str] = []
    original = Site.do_GET

    def observe(handler: Site) -> None:
        if handler.path.startswith("/app.html"):
            seen.append(handler.path)
        original(handler)

    monkeypatch.setattr(Site, "do_GET", observe)
    account_page(tmp_path, "show(true);")
    login_page(tmp_path, move_to("/app.html?code=fixture-once#fixture-fragment"))
    role.write_text("{}")
    role.chmod(0o644)
    assert signin(browser, tmp_path) == 0
    assert seen == ["/app.html?code=fixture-once", "/app.html"]
    assert stat.S_IMODE(role.stat().st_mode) == 0o600
