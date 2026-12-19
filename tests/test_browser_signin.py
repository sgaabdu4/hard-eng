import json
import stat
import subprocess
from pathlib import Path
from types import ModuleType

import pytest
from png_reader import decode
from test_browser import Site, is_red, page, plain_step, session
from test_browser_capture_pages import capture, kept, signed_out_state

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
    return int(
        browser.browser_command(root, ["signin", "admin", "--session", session()])
    )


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
    assert all(
        store in error for store in ("cookies", "localStorage", "sessionStorage")
    )
    assert "IndexedDB" in error
    assert "keeps its sign-in in a place that could not be saved" in error
    assert not role.exists()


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


def test_signin_saves_only_landing_origin(
    tmp_path: Path, site: str, browser: ModuleType, role: Path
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
    capture(browser, tmp_path, f"{site}/app.html", "other", "--state", str(role))
    assert len(images := kept(tmp_path, "other")) == 3
    for image in images:
        _, _, rows, step = decode(image)
        assert not is_red(rows, step, 20, 120)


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
    account_page(tmp_path)
    assert signin(browser, tmp_path) == 1
    output = capsys.readouterr()
    assert "account" in output.err and "people" in output.err
    assert TOKEN not in output.err + output.out
    assert "fixture-bytes" not in output.err + output.out
    assert not role.exists()


@pytest.mark.parametrize("size", [800_000, 1_100_000], ids=["fits", "too-large"])
def test_indexeddb_transport_bound(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
    size: int,
) -> None:
    login_page(
        tmp_path, write_account(TOKEN, move_to("/app.html"), f'"x".repeat({size})')
    )
    account_page(tmp_path, IDB_READ.replace("262144", str(size)))
    if size > 1_000_000:
        assert signin(browser, tmp_path) == 1
        assert "account" in capsys.readouterr().err
        assert not role.exists()
        return
    assert signin(browser, tmp_path) == 0
    assert role.stat().st_size > size
    assert stat.S_IMODE(role.stat().st_mode) == 0o600


def test_indexeddb_preserves_schema(
    tmp_path: Path, site: str, browser: ModuleType, role: Path
) -> None:
    write = (
        write_account(TOKEN, move_to("/app.html"))
        .replace('keyPath: "id"', 'keyPath: "id", autoIncrement: true')
        .replace(
            "  transaction.oncomplete",
            '  transaction.objectStore("people").put({id: 41});\n'
            '  transaction.objectStore("people").delete(41);\n'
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
                session(),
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


def test_indexeddb_wait_capture_restores_every_start(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    signed_account(tmp_path, browser)
    url = f"{site}/app.html"
    opened = watch_first_reads(browser, monkeypatch, url)
    state_capture(
        tmp_path, browser, role, url, "wait", [["wait", '[data-signed="yes"]']]
    )
    images = kept(tmp_path, "wait")
    check_images(images)
    assert all(
        "states_not_reached" not in json.loads(image.with_suffix(".json").read_text())
        for image in images
    )
    assert len(opened) == 21 and all(opened)


def test_indexeddb_click_capture_restores_each_width(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    signed_account(tmp_path, browser)
    url = f"{site}/app.html"
    opened = watch_first_reads(browser, monkeypatch, url)
    state_capture(
        tmp_path,
        browser,
        role,
        url,
        "clicked",
        [["click", "#status"], ["wait", '[data-signed="yes"]']],
    )
    check_images(kept(tmp_path, "clicked"))
    assert opened == [True, True, True]


def test_indexeddb_measure_restores_on_the_first_step(
    tmp_path: Path, site: str, browser: ModuleType, role: Path
) -> None:
    from ui_regress import _same_position_state

    signed_account(tmp_path, browser)
    url = f"{site}/app.html"
    refused = session()
    try:
        with pytest.raises(AssertionError, match="set viewport"):
            plain_step(tmp_path, refused, "--state", str(role), "open", url)
    finally:
        plain_step(tmp_path, refused, "close")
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
            record = json.loads(images[0].with_suffix(".json").read_text())
            assert not record.get("navigation_steps")
            records.append(record)
        finally:
            plain_step(tmp_path, name, "close")
    assert _same_position_state(records[0], records[1])


def test_expired_indexeddb_signin_names_login(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    signed_account(tmp_path, browser)
    assert COPY in json.loads(role.read_text())
    account_page(tmp_path, 'location.replace("/login");')
    assert (
        capture(browser, tmp_path, f"{site}/app.html", "expired", "--state", str(role))
        == 1
    )
    assert (
        f"the page went to the admin sign-in page {site}/login"
        in capsys.readouterr().err
    )
    assert kept(tmp_path, "expired") == []


@pytest.mark.parametrize("fault", ["bad-copy", "deleted-db", "empty-store"])
def test_indexeddb_restore_failure_keeps_no_image(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
    fault: str,
) -> None:
    signed_account(tmp_path, browser)
    if fault == "bad-copy":
        content = json.loads(role.read_text())
        content[COPY]["databases"][0]["version"] = -1
        role.write_text(json.dumps(content))
    elif fault == "deleted-db":
        account_page(
            tmp_path,
            'indexedDB.deleteDatabase("account").onsuccess = () => show(false);',
        )
    else:
        account_page(
            tmp_path,
            """
          const request = indexedDB.open("account", 3);
          request.onsuccess = () => {
            const db = request.result;
            const tx = db.transaction("people", "readwrite");
            tx.objectStore("people").clear();
            tx.oncomplete = () => { db.close(); show(false); };
          };
        """,
        )
    assert (
        capture(browser, tmp_path, f"{site}/app.html", "broken", "--state", str(role))
        == 1
    )
    assert "IndexedDB" in capsys.readouterr().err
    assert kept(tmp_path, "broken") == []


@pytest.mark.parametrize("stage", ["dump", "restore", "count"])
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

    if stage == "count":
        signed_account(tmp_path, browser)
    else:
        login_page(tmp_path, write_account(TOKEN, move_to("/app.html")))
        account_page(tmp_path)
    real = browser.run_tool
    marker = {
        "dump": "const jsonValue",
        "restore": "const saved = JSON.parse",
        "count": ".count()",
    }

    def fails(
        tool: str, folder: Path, name: str, *arguments: str, text: str | None = None
    ) -> subprocess.CompletedProcess[str]:
        if text and marker[stage] in text:
            return subprocess.CompletedProcess(list(arguments), 1, TOKEN, TOKEN)
        return real(tool, folder, name, *arguments, text=text)

    monkeypatch.setattr(browser, "run_tool", fails)
    monkeypatch.setattr(browser_signin, "run_tool", fails)
    code = (
        capture(browser, tmp_path, f"{site}/app.html", "private", "--state", str(role))
        if stage == "count"
        else signin(browser, tmp_path)
    )
    assert code == 1
    output = capsys.readouterr()
    assert "IndexedDB" in output.err
    assert TOKEN not in output.err + output.out
    for path in role.parent.parent.rglob("*"):
        if path != role and path.is_file():
            assert TOKEN.encode() not in path.read_bytes(), path.name


def test_indexeddb_refresh_leaves_position_proof(
    tmp_path: Path, site: str, browser: ModuleType, role: Path
) -> None:
    from ui_regress import _same_position_state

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
    assert _same_position_state(records[0], records[1])
