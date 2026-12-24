import json
import stat
import subprocess
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import LOGIN, Site, page, plain_step, session
from test_browser_capture_pages import capture, check_images, kept, signed_out_state
from test_browser_engine import namespace_folder
from ui_measure import LIMITS

TOKEN = "fixture-one"
OTHER = "fixture-other-origin"
COPY = "hardEngIndexedDB"
SIGNED_IN = (
    "<h1>Account</h1><p id=status>Checking account</p>"
    '<div id=proof style="position:absolute;left:0;top:100px;width:60px;height:60px"></div>'
)
SHOW_STATE = """
function show(signed) {
  window.fixtureFirstRead ??= signed;
  delete document.documentElement.dataset.earlyShell;
  document.getElementById("status").textContent = signed ? "Signed in" : "Signed out";
  if (signed) {
    document.documentElement.dataset.signed = "yes";
    document.getElementById("proof").style.background = "red";
  }
}
"""
IDB_READ = """document.documentElement.dataset.earlyShell = "";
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
CLEAR_STORE = """
const request = indexedDB.open("account", 3);
request.onsuccess = () => {
  const db = request.result;
  const tx = db.transaction("people", "readwrite");
  tx.objectStore("people").clear();
  tx.oncomplete = () => { db.close(); show(false); };
};
"""


def signin(browser: ModuleType, root: Path) -> int:
    return int(
        browser.browser_command(root, ["signin", "admin", "--session", session()])
    )


@pytest.fixture
def role(tmp_path: Path, site: str, monkeypatch: pytest.MonkeyPatch) -> Path:
    state = signed_out_state(tmp_path, site)
    state.unlink()
    monkeypatch.setitem(LIMITS, "settle_ms", 60_000)
    monkeypatch.setenv("AGENT_BROWSER_DEFAULT_TIMEOUT", "120000")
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
    return f"""document.documentElement.dataset.earlyShell = "";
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
    assert all(
        store in error for store in ("cookies", "localStorage", "sessionStorage")
    )
    assert "IndexedDB" in error
    assert "keeps its sign-in in a place that could not be saved" in error
    assert not role.exists()


def outbox_page(tmp_path: Path, cookie: bool, flush: str) -> None:
    then = 'window.name = "first";' + move_to("/app.html")
    write = write_account(TOKEN, then).replace("people", "outbox")
    if cookie:
        write = 'document.cookie = "fixture=signed; Path=/";' + write
    else:
        write = (
            write_account(TOKEN, then)
            .replace(
                "  const store = writing",
                '  writing.result.createObjectStore("outbox");\n  const store = writing',
            )
            .replace('transaction("people",', 'transaction(["people", "outbox"],')
            .replace(
                "  transaction.oncomplete",
                '  transaction.objectStore("outbox").put("pending", 1);\n  transaction.oncomplete',
            )
        )
    login_page(tmp_path, write)
    read = 'show(document.cookie.includes("fixture=signed"));' if cookie else IDB_READ
    account_page(tmp_path, f'if (window.name !== "first") {{ {flush} }} {read}')


@pytest.mark.parametrize("cookie", [True, False], ids=["cookie", "indexeddb"])
def test_signin_learns_which_stores_survive_an_outbox_flush(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
    cookie: bool,
) -> None:
    outbox_page(
        tmp_path,
        cookie,
        CLEAR_STORE.replace("people", "outbox").replace("show(false);", ""),
    )
    assert signin(browser, tmp_path) == 0
    saved = json.loads(role.read_text())
    if cookie:
        assert COPY not in saved
        error = capsys.readouterr().err
        assert "no IndexedDB store held rows after a test load" in error
    else:
        assert "kept" not in saved[COPY]
        stores = {
            store["name"]: store["rows"]
            for store in saved[COPY]["databases"][0]["stores"]
        }
        assert stores["people"] and stores["outbox"] == []
    capture(browser, tmp_path, f"{site}/app.html", "flush", "--state", str(role))
    check_images(kept(tmp_path, "flush"))


def test_local_storage_signin_uses_only_state(
    tmp_path: Path, site: str, browser: ModuleType, role: Path
) -> None:
    login_page(
        tmp_path, 'localStorage.setItem("fixture", "signed");' + move_to("/app.html")
    )
    account_page(tmp_path, 'show(localStorage.getItem("fixture") === "signed");')
    assert signin(browser, tmp_path) == 0
    assert list(role.parent.iterdir()) == [role]
    capture(browser, tmp_path, f"{site}/app.html", "local", "--state", str(role))
    check_images(kept(tmp_path, "local"))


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
        original = Site.do_GET

        def late(handler: Site) -> None:
            if handler.path == "/login?working":
                handler.reply(
                    200,
                    LOGIN + "<script>setTimeout(() => {"
                    'localStorage.setItem("fixture", "signed");'
                    'location.replace("/app.html");}, 1500)</script>',
                )
            else:
                original(handler)

        monkeypatch.setattr(Site, "do_GET", late)
        login_page(tmp_path, move_to("/login?working"))
        account_page(tmp_path, "show(true);")
    else:
        original = Site.do_GET

        def outcome(handler: Site) -> None:
            if handler.path == "/login?submitted":
                if result == "same-url":
                    handler.reply(
                        200,
                        '<p>Account</p><script>localStorage.setItem("fixture", "signed");</script>',
                    )
                    return
                handler.path = "/login"
            original(handler)

        monkeypatch.setattr(Site, "do_GET", outcome)
        login_page(tmp_path, move_to("/login?submitted"))
    assert signin(browser, tmp_path) == (1 if result == "wrong" else 0)
    output = capsys.readouterr().err
    if result == "late":
        assert "signed" in role.read_text()
    if result == "wrong":
        assert "the sign-in did not complete" in output
        assert not role.exists()
        assert "hard-eng.py browser signin admin --session" in output
        login_page(
            tmp_path,
            'localStorage.setItem("fixture", "signed");' + move_to("/app.html"),
        )
        account_page(tmp_path, "show(true);")
        assert signin(browser, tmp_path) == 0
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
    login_page(
        tmp_path,
        'localStorage.setItem("fixture", "signed");'
        + move_to("/app.html?code=fixture-once#fixture-fragment"),
    )
    role.write_text("{}")
    role.chmod(0o644)
    assert signin(browser, tmp_path) == 0
    assert seen == ["/app.html?code=fixture-once", "/app.html"]
    assert stat.S_IMODE(role.stat().st_mode) == 0o600


def test_signin_saves_only_landing_origin(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    landing = site.replace("127.0.0.1", "localhost")
    login_page(tmp_path, write_account(OTHER, move_to(f"{landing}/land.html")))
    page(
        tmp_path,
        "land.html",
        f"<p>Signing in</p><script>{write_account(TOKEN, move_to('/app.html'))}</script>",
    )
    account_page(tmp_path)
    assert signin(browser, tmp_path) == 0
    saved = json.loads(role.read_text())[COPY]
    assert saved["origin"] == landing
    assert TOKEN in json.dumps(saved)
    assert OTHER not in json.dumps(saved)
    assert list(role.parent.iterdir()) == [role]
    capture(browser, tmp_path, f"{landing}/app.html", "landing", "--state", str(role))
    check_images(kept(tmp_path, "landing"))
    capsys.readouterr()
    capture(browser, tmp_path, f"{site}/app.html", "other", "--state", str(role))
    error = capsys.readouterr().err
    assert site in error and landing in error and error.count("IndexedDB") == 1
    assert len(kept(tmp_path, "other")) == 3
    data = json.loads(role.read_text())
    data["cookies"] = [
        {
            "name": "fixture",
            "value": "signed",
            "domain": "127.0.0.1",
            "path": "/",
            "expires": -1,
            "size": 13,
            "httpOnly": False,
            "secure": False,
            "session": True,
        }
    ]
    role.write_text(json.dumps(data))
    account_page(tmp_path, 'show(document.cookie.includes("fixture=signed"));')
    capture(browser, tmp_path, f"{site}/app.html", "cookie", "--state", str(role))
    check_images(kept(tmp_path, "cookie"))


@pytest.mark.parametrize(
    ("details", "key"),
    [
        ('new Blob(["fixture-bytes"])', "1"),
        ("new Date(0)", "1"),
        ("new Uint8Array([7])", "1"),
        ('"fixture"', "[new Date(0)]"),
    ],
    ids=["blob", "date", "typed-array", "nested-date-key"],
)
def test_signin_refuses_unsupported_indexeddb(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
    details: str,
    key: str,
) -> None:
    writing = write_account(TOKEN, move_to("/app.html"), details)
    login_page(tmp_path, writing.replace("id: 1,", f"id: {key},"))
    account_page(
        tmp_path,
        IDB_READ.replace("show(false);", 'location.replace("/login");').replace(
            'show(value?.details?.length === 262144 && value?.token.startsWith("fixture-"));',
            'if (value) show(true); else location.replace("/login");',
        ),
    )
    assert signin(browser, tmp_path) == 1
    output = capsys.readouterr()
    assert "account" in output.err and "people" in output.err
    assert TOKEN not in output.err + output.out
    assert "fixture-bytes" not in output.err + output.out
    assert "project's own browser tests" in output.err
    assert not role.exists()


def test_cookie_signin_passes_with_an_unsupported_database(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    login_page(
        tmp_path,
        write_account(
            TOKEN,
            'document.cookie = "fixture=signed; Path=/";' + move_to("/app.html"),
            'new Blob(["fixture-bytes"])',
        ),
    )
    account_page(
        tmp_path,
        'if (document.cookie.includes("fixture=signed")) show(true);'
        'else location.replace("/login");',
    )
    assert signin(browser, tmp_path) == 0
    assert COPY not in json.loads(role.read_text())
    error = capsys.readouterr().err
    assert all(word in error for word in ("skipped", "account", "people", "Blob"))
    capture(browser, tmp_path, f"{site}/app.html", "cookie", "--state", str(role))
    check_images(kept(tmp_path, "cookie"))


@pytest.mark.parametrize("size", [248_000, 260_000], ids=["fits", "too-large"])
def test_indexeddb_transport_bound(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
    site: str,
    size: int,
) -> None:
    login_page(
        tmp_path,
        write_account(
            TOKEN, move_to("/app.html"), f"String.fromCharCode(34).repeat({size})"
        ),
    )
    account_page(
        tmp_path,
        IDB_READ.replace("262144", str(size)).replace(
            'if (!db.objectStoreNames.contains("people")) { show(false); return; }',
            'if (!db.objectStoreNames.contains("people")) { location.replace("/login"); return; }',
        ),
    )
    if size > 250_000:
        assert signin(browser, tmp_path) == 1
        error = capsys.readouterr().err
        assert "account" in error and "1000000-byte" in error and "bytes" in error
        assert not role.exists()
        return
    assert signin(browser, tmp_path) == 0
    assert role.stat().st_size > size
    assert stat.S_IMODE(role.stat().st_mode) == 0o600
    capture(browser, tmp_path, f"{site}/app.html", "quotes", "--state", str(role))
    check_images(kept(tmp_path, "quotes"))


def test_indexeddb_preserves_schema(
    tmp_path: Path, site: str, browser: ModuleType, role: Path
) -> None:
    write = (
        write_account(TOKEN, move_to("/app.html"))
        .replace('keyPath: "id"', 'keyPath: "id", autoIncrement: true')
        .replace(
            "  transaction.oncomplete",
            '  transaction.objectStore("people").put({id: 41});\n'
            "  transaction.oncomplete",
        )
    )
    login_page(tmp_path, write)
    account_page(tmp_path)
    assert signin(browser, tmp_path) == 0
    name = session()
    try:
        plain_step(
            tmp_path, name, "--state", str(role), "set", "viewport", "390", "900"
        )
        plain_step(tmp_path, name, "open", f"{site}/app.html")
        plain_step(tmp_path, name, "wait", '[data-signed="yes"]')
        reply = plain_step(
            tmp_path,
            name,
            "eval",
            """
            new Promise((resolve) => {
              const old = indexedDB.open("account", 1);
              old.onerror = () => {
                const opened = indexedDB.open("account", 3);
                opened.onsuccess = () => {
                  const tx = opened.result.transaction("people", "readwrite");
                  const added = tx.objectStore("people").add({});
                  added.onsuccess = () => resolve([old.error.name, added.result]);
                };
              };
            })
        """,
        )
        assert json.loads(reply) == ["VersionError", 42]
    finally:
        plain_step(tmp_path, name, "close")


def signed_account(root: Path, browser: ModuleType, token: str = TOKEN) -> None:
    login_page(root, write_account(token, move_to("/app.html")))
    account_page(root)
    assert signin(browser, root) == 0


def state_capture(
    root: Path,
    browser: ModuleType,
    state: Path,
    url: str,
    name: str,
    steps: list[list[str]],
    existing_session: str | None = None,
) -> int:
    states = root / "states.json"
    states.write_text(json.dumps([{"name": name, "url": url, "steps": steps}]))
    return int(
        browser.browser_command(
            root,
            [
                "capture",
                "--states",
                str(states),
                "--session",
                existing_session or session(),
                "--state",
                str(state),
            ],
        )
    )


def watch_first_reads(
    browser: ModuleType, monkeypatch: pytest.MonkeyPatch, url: str
) -> list[bool]:
    opened: list[bool] = []
    real = browser.run_tool

    def watch(
        tool: str, folder: Path, name: str, *arguments: str, text: str | None = None
    ) -> subprocess.CompletedProcess[str]:
        result = real(tool, folder, name, *arguments, text=text)
        if result.returncode == 0 and arguments == ("open", url):
            browser.require(
                real(
                    tool,
                    folder,
                    name,
                    "wait",
                    "--fn",
                    "window.fixtureFirstRead !== undefined",
                )
            )
            opened.append(
                json.loads(
                    browser.require(
                        real(tool, folder, name, "eval", "window.fixtureFirstRead")
                    )
                )
            )
        return result

    monkeypatch.setattr(browser, "run_tool", watch)
    return opened


def capture_first_reads(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
    name: str,
    steps: list[list[str]],
) -> tuple[list[Path], list[bool]]:
    signed_account(tmp_path, browser)
    url = f"{site}/app.html"
    opened = watch_first_reads(browser, monkeypatch, url)
    state_capture(tmp_path, browser, role, url, name, steps)
    images = kept(tmp_path, name)
    check_images(images)
    return images, opened


def test_indexeddb_wait_capture_restores_every_start(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    images, opened = capture_first_reads(
        tmp_path,
        site,
        browser,
        role,
        monkeypatch,
        "wait",
        [["wait", '[data-signed="yes"]']],
    )
    assert all(
        "states_not_reached" not in json.loads(image.with_suffix(".json").read_text())
        for image in images
    )
    assert len(opened) == 23 and all(opened)


def test_indexeddb_click_capture_restores_each_width(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    _, opened = capture_first_reads(
        tmp_path,
        site,
        browser,
        role,
        monkeypatch,
        "clicked",
        [["click", "#status"], ["wait", '[data-signed="yes"]']],
    )
    assert opened == [True, True, True]


def check_live_files(browser: ModuleType, role: Path) -> None:
    folder = role.parent.parent
    namespace = namespace_folder(browser, browser.ensure_tool(), folder)
    assert any(path.is_file() for path in namespace.rglob("*"))
    for directory in (folder, namespace):
        for path in directory.rglob("*"):
            if path != role and path.is_file():
                assert TOKEN.encode() not in path.read_bytes(), path.name


def test_indexeddb_measure_restores_on_the_first_step(
    tmp_path: Path, site: str, browser: ModuleType, role: Path
) -> None:
    from ui_position import same_position_state

    signed_account(tmp_path, browser)
    url = f"{site}/app.html"
    first = session()
    try:
        plain_step(tmp_path, first, "--state", str(role), "open", url)
        plain_step(tmp_path, first, "wait", '[data-signed="yes"]')
    finally:
        plain_step(tmp_path, first, "close")
    records: list[dict[str, object]] = []
    for capture_name in ("manual-first", "manual-second"):
        name = session()
        try:
            plain_step(
                tmp_path, name, "--state", str(role), "set", "viewport", "390", "900"
            )
            plain_step(tmp_path, name, "open", url)
            assert (
                browser.browser_command(
                    tmp_path, ["measure", "--session", name, "--name", capture_name]
                )
                == 0
            )
            images = kept(tmp_path, capture_name)
            check_images(images, count=1)
            check_live_files(browser, role)
            record = json.loads(images[0].with_suffix(".json").read_text())
            assert not record.get("navigation_steps")
            records.append(record)
        finally:
            plain_step(tmp_path, name, "close")
    assert same_position_state(records[0], records[1])


def test_expired_indexeddb_signin_names_login(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    signed_account(tmp_path, browser)
    page(tmp_path, "expired.html", '<script>location.replace("/login");</script>')
    for retry in (False, True):
        if retry:
            assert signin(browser, tmp_path) == 0
        assert COPY in json.loads(role.read_text())
        url = f"{site}/expired.html"
        assert capture(browser, tmp_path, url, "expired", "--state", str(role)) == 1
        error = capsys.readouterr().err
        assert f"the page went to the admin sign-in page {site}/login" in error
        assert "hard-eng.py browser signin admin --session <new-name>" in error
        assert kept(tmp_path, "expired") == []
    assert "stop retrying" in error and "project's own browser tests" in error
    assert "with the facts in this message" in error


def cookie_with_cache(root: Path, browser: ModuleType) -> None:
    login_page(
        root,
        write_account(
            TOKEN, 'document.cookie = "fixture=signed; Path=/";' + move_to("/app.html")
        ),
    )
    account_page(root, 'show(document.cookie.includes("fixture=signed"));')
    assert signin(browser, root) == 0


def test_failed_restore_keeps_the_cookie_and_reports_once(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    cookie_with_cache(tmp_path, browser)
    content = json.loads(role.read_text())
    content[COPY]["databases"][0]["version"] = -1
    role.write_text(json.dumps(content))
    state_capture(
        tmp_path, browser, role, f"{site}/app.html", "broken", [["wait", "30"]]
    )
    error = capsys.readouterr().err
    assert error.count("could not restore") == 1
    assert "browser signin" not in error
    check_images(kept(tmp_path, "broken"))


@pytest.mark.parametrize("clicked", [True, False], ids=["on-click", "on-load"])
def test_capture_allows_the_app_to_empty_a_restored_store(
    tmp_path: Path, site: str, browser: ModuleType, role: Path, clicked: bool
) -> None:
    signed_account(tmp_path, browser)
    flush = CLEAR_STORE.replace("show(false);", "show(true);")
    read = (
        f'document.querySelector("#status").onclick = () => {{ {flush} }};'
        if clicked
        else flush
    )
    account_page(tmp_path, read)
    steps = [["click", "#status"], ["wait", '[data-signed="yes"]']] if clicked else []
    state_capture(tmp_path, browser, role, site + "/app.html", "empty", steps)
    check_images(kept(tmp_path, "empty"))


@pytest.mark.parametrize("command", ["measure", "screenshot"])
def test_plain_image_allows_the_app_to_empty_a_restored_store(
    tmp_path: Path, site: str, browser: ModuleType, role: Path, command: str
) -> None:
    signed_account(tmp_path, browser)
    account_page(tmp_path, CLEAR_STORE.replace("show(false);", "show(true);"))
    name = session()
    try:
        plain_step(
            tmp_path, name, "--state", str(role), "set", "viewport", "390", "900"
        )
        plain_step(tmp_path, name, "open", f"{site}/app.html")
        plain_step(tmp_path, name, "wait", '[data-signed="yes"]')
        if command == "screenshot":
            shot = tmp_path / "empty.png"
            plain_step(tmp_path, name, "screenshot", str(shot))
            check_images([shot], count=1)
        else:
            assert (
                browser.browser_command(
                    tmp_path, ["measure", "--session", name, "--name", "empty"]
                )
                == 0
            )
            check_images(kept(tmp_path, "empty"), count=1)
    finally:
        plain_step(tmp_path, name, "close")


def test_signin_refresh_recovers_from_an_app_database_upgrade(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    signed_account(tmp_path, browser)
    account_page(
        tmp_path,
        IDB_READ.replace('open("account", 3)', 'open("account", 4)')
        .replace(
            "reading.onsuccess",
            """reading.onupgradeneeded = () => {
          if (reading.result.objectStoreNames.contains("people")) {
            reading.transaction.objectStore("people").clear();
          }
        };
        reading.onsuccess""",
        )
        .replace(
            "const value = request.result;",
            'const value = request.result; if (!value) location.replace("/login");',
        ),
    )
    assert (
        capture(browser, tmp_path, f"{site}/app.html", "stale", "--state", str(role))
        == 1
    )
    assert kept(tmp_path, "stale") == []
    assert "hard-eng.py browser signin admin --session" in capsys.readouterr().err
    login_page(
        tmp_path,
        write_account(TOKEN, move_to("/app.html")).replace(
            'open("account", 3)', 'open("account", 4)'
        ),
    )
    assert signin(browser, tmp_path) == 0
    capture(browser, tmp_path, f"{site}/app.html", "stale", "--state", str(role))
    check_images(kept(tmp_path, "stale"))


def test_indexeddb_copy_capture_records_a_fresh_open_for_a_reused_session(
    tmp_path: Path, site: str, browser: ModuleType, role: Path
) -> None:
    signed_account(tmp_path, browser)
    name = session()
    plain_step(tmp_path, name, "open", f"{site}/app.html")
    try:
        browser.browser_command(
            tmp_path,
            [
                "capture",
                f"{site}/app.html",
                "--name",
                "fresh",
                "--session",
                name,
                "--state",
                str(role),
            ],
        )
        images = kept(tmp_path, "fresh")
        check_images(images)
        for image in images:
            record = json.loads(image.with_suffix(".json").read_text())
            assert record["replay"]["opening"] == "plain-batch"
    finally:
        plain_step(tmp_path, name, "close")


def test_first_read_sees_local_storage_and_indexeddb_in_twenty_fresh_sessions(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    from ui_load_frames import set_viewport, tool_steps

    def sign_in_with_cookie(handler: Site) -> None:
        handler.rfile.read(int(handler.headers.get("Content-Length", 0)))
        handler.reply(
            303,
            "",
            ("Location", "/finish.html"),
            ("Set-Cookie", "fixture_http=cookie; HttpOnly; Path=/"),
        )

    monkeypatch.setattr(Site, "do_POST", sign_in_with_cookie)
    login_page(
        tmp_path,
        write_account(
            TOKEN,
            'localStorage.setItem("fixture", "signed");'
            'sessionStorage.setItem("fixture", "signed");' + move_to("/app.html"),
        ),
    )
    read = IDB_READ.replace(
        "show(value?.details?",
        'show(localStorage.getItem("fixture") === "signed" && '
        'sessionStorage.getItem("fixture") === "signed" && '
        '!document.cookie.includes("fixture_http") && value?.details?',
    )
    account_page(tmp_path, read)
    assert signin(browser, tmp_path) == 0
    page(tmp_path, "index.html", f"{SIGNED_IN}<script>{SHOW_STATE}{read}</script>")
    original = Site.do_GET
    seen: list[tuple[str, bool]] = []

    def observe(handler: Site) -> None:
        if handler.path != "/favicon.ico":
            seen.append(
                (
                    handler.path,
                    "fixture_http=cookie" in handler.headers.get("Cookie", ""),
                )
            )
        original(handler)

    monkeypatch.setattr(Site, "do_GET", observe)
    tool = browser.ensure_tool()
    for _ in range(20):
        step, _, _ = tool_steps(tool, tmp_path, session())
        try:
            count = len(seen)
            set_viewport(step, 390, str(role))
            assert len(seen) == count
            for path in ("/", "/app.html"):
                step("open", f"{site}{path}")
                step("wait", "--fn", "window.fixtureFirstRead !== undefined")
                assert json.loads(step("eval", "window.fixtureFirstRead")) is True
        finally:
            step("close")
    assert seen == [("/", True), ("/app.html", True)] * 20


def test_session_storage_signin_keeps_signed_in_screenshots_with_wait_steps(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
) -> None:
    login_page(
        tmp_path, 'sessionStorage.setItem("fixture", "signed");' + move_to("/app.html")
    )
    account_page(tmp_path, 'show(sessionStorage.getItem("fixture") === "signed");')
    assert signin(browser, tmp_path) == 0
    state_capture(
        tmp_path, browser, role, f"{site}/app.html", "session", [["wait", "#status"]]
    )
    check_images(kept(tmp_path, "session"))


@pytest.mark.parametrize(
    "stage",
    ["dump", "restore", "capture-restore", "plain-restore", "count", "state-load"],
)
def test_indexeddb_failures_keep_saved_values_private(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    stage: str,
) -> None:
    import browser_signin

    if stage in ("count", "capture-restore", "plain-restore", "state-load"):
        cookie_with_cache(tmp_path, browser)
    else:
        login_page(tmp_path, write_account(TOKEN, move_to("/app.html")))
        account_page(
            tmp_path, IDB_READ.replace("show(false);", 'location.replace("/login");')
        )
    real = browser.run_tool
    marker = {
        "dump": "const valueKind",
        "restore": "const saved = JSON.parse",
        "capture-restore": "const saved = JSON.parse",
        "plain-restore": "const saved = JSON.parse",
        "count": ".count()",
    }

    def fails(
        tool: str, folder: Path, name: str, *arguments: str, text: str | None = None
    ) -> subprocess.CompletedProcess[str]:
        if (stage == "state-load" and arguments[:3] == ("--json", "state", "load")) or (
            text and marker.get(stage, "") and marker[stage] in text
        ):
            check_live_files(browser, role)
            return subprocess.CompletedProcess(list(arguments), 1, TOKEN, TOKEN)
        return real(tool, folder, name, *arguments, text=text)

    monkeypatch.setattr(browser, "run_tool", fails)
    monkeypatch.setattr(browser_signin, "run_tool", fails)
    if stage == "plain-restore":
        from browser_indexed_db import prepare_plain_state
        from ui_load_frames import tool_steps

        tool, name = browser.ensure_tool(), session()
        step, _, _ = tool_steps(tool, tmp_path, name)
        options = ["--session", name, "--state", str(role)]
        args = [*options, "set", "viewport", "390", "900"]
        assert prepare_plain_state(step, role.parent.parent, args, False) == args
    elif stage in ("count", "capture-restore", "state-load"):
        capture(browser, tmp_path, f"{site}/app.html", "private", "--state", str(role))
        check_images(kept(tmp_path, "private"))
    else:
        assert signin(browser, tmp_path) == 1
    output = capsys.readouterr()
    assert "IndexedDB" in output.err
    assert TOKEN not in output.err + output.out
    for path in role.parent.parent.rglob("*"):
        if path != role and path.is_file():
            assert TOKEN.encode() not in path.read_bytes(), path.name


def test_indexeddb_refresh_leaves_position_proof(
    tmp_path: Path, site: str, browser: ModuleType, role: Path
) -> None:
    from ui_position import same_position_state

    account_page(tmp_path)
    records: list[dict[str, object]] = []
    next_token = "fixture-two"
    for name, token in (("first", TOKEN), ("second", next_token)):
        login_page(tmp_path, write_account(token, move_to("/app.html")))
        assert signin(browser, tmp_path) == 0
        assert token in role.read_text()
        capture(browser, tmp_path, f"{site}/app.html", name, "--state", str(role))
        images = kept(tmp_path, name)
        check_images(images)
        text = images[0].with_suffix(".json").read_text()
        assert all(
            private not in text for private in (TOKEN, next_token, str(role), COPY)
        )
        recorded = json.loads(text)
        assert not recorded.get("start_scripts")
        records.append(recorded)
    assert same_position_state(records[0], records[1])
    for artifact in role.parent.parent.rglob("*"):
        if artifact != role and artifact.is_file():
            assert TOKEN.encode() not in artifact.read_bytes(), artifact.name
            assert next_token.encode() not in artifact.read_bytes(), artifact.name
