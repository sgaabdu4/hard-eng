import json
import subprocess
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import pytest
import test_browser_signin as app
from test_browser import SOURCE, plain_step, session

role = app.role


def fallback_login(
    root: Path,
    browser: ModuleType,
    site: str,
    role: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    app.signed_account(root, browser)
    app.account_page(root, 'location.replace("/login");')
    saved = json.loads(role.read_text())
    copy = saved.pop(app.COPY)
    copy["databases"][0]["version"] = -1
    url = site + "/app.html"
    for broken in (False, True):
        if broken:
            saved[app.COPY] = copy
        role.write_text(json.dumps(saved))
        assert app.capture(browser, root, url, "redirect", "--state", str(role)) == 1
        assert not app.kept(root, "redirect")
        error = capsys.readouterr().err
        assert ("could not restore" in error) == broken
        assert (
            f"the page went to the admin sign-in page {site}/login at width 390"
            in error
        )
        assert "hard-eng.py browser signin admin --session" in error
        assert "the saved sign-in no longer works" in error
        assert "No image was kept" in error
        assert "stop retrying" in error and "with the facts in this message" in error
        name = session()
        try:
            plain_step(root, name, "--state", str(role), "open", url)
            assert plain_step(root, name, "get", "url").strip() == site + "/login"
        finally:
            plain_step(root, name, "close")


def optional_command(
    tmp_path: Path,
    case: str,
    step: Callable[..., str],
    monkeypatch: pytest.MonkeyPatch,
    *,
    with_copy: bool,
) -> None:
    import browser_signin
    from browser_indexed_db import (
        CaptureState,
        IndexedDB,
        check_restored,
        prepare_plain_state,
    )
    from ui_load_frames import set_viewport

    state = tmp_path / "admin.json"
    origin = "https://app.front.test"
    url = origin + "/account"
    source = "https://api.backend.test"
    copy = IndexedDB(
        origin=source if case == "6-host" else origin,
        databases=[{"name": "cache", "stores": []}],
    )
    domain = "api.backend.test" if case == "7-cookie" else "app.front.test"
    data: dict[str, object] = {"cookies": [{"domain": domain}]}
    if with_copy and case != "7-cookie":
        data[app.COPY] = {} if case.startswith("5-") else copy
    state.write_text(json.dumps(data))

    def verified(*args: object, **kwargs: object) -> bool:
        return True

    if case == "8-encrypted":
        state.write_bytes(b"\xffencrypted")
        monkeypatch.setattr(browser_signin, "check_saved", verified)
        browser_signin.verify_page_state(
            step, state, url, origin + "/login", copy if with_copy else None, ""
        )
        assert state.read_bytes() == b"\xffencrypted"
    elif case.startswith(("6-", "7-")):
        if with_copy:
            check_restored(str(state), url)
        step("screenshot", "page.png")
    elif case.startswith("4-") or case == "5-capture":
        if case == "4-large":
            monkeypatch.setattr("browser_indexed_db.TRANSPORT_BYTES", 1)
        capture = CaptureState(str(state))
        set_viewport(step, 390, capture)
        assert not check_restored(capture, url)
    else:
        option = "--" + case.removeprefix("2-")
        flags = [option] if case.startswith("2-") and case != "2-reused" else []
        if option in ("--profile", "--cdp"):
            flags.append("fixture")
        args = ["--session", "fresh", *flags, "--state", str(state), "open", url]
        command = prepare_plain_state(step, tmp_path, args, case == "2-reused")
        step(*command)


def command_trace(
    tmp_path: Path,
    case: str,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    *,
    with_copy: bool,
) -> tuple[list[tuple[str, ...]], list[str]]:
    calls: list[tuple[str, ...]] = []
    errors: list[str] = []

    def record() -> None:
        if message := capsys.readouterr().err:
            errors.append(message)
            calls.append(("note",))

    def step(*args: str, text: str | None = None) -> str:
        record()
        calls.append(args)
        if args[:3] == ("--json", "state", "load"):
            if case == "4-load":
                raise ValueError(app.TOKEN)
            return json.dumps({"success": True, "data": {}})
        if args[0] == "eval":
            result = {"3-plain": False, "4-start": "already-open", "4-result": False}
            return json.dumps(json.dumps(result.get(case, True)))
        return ""

    optional_command(tmp_path, case, step, monkeypatch, with_copy=with_copy)
    record()
    return calls, errors


@pytest.mark.parametrize(
    ("case", "cause"),
    [
        ("1-open", ""),
        ("2-reused", "in use"),
        ("2-relaunch", "relaunch"),
        ("2-profile", "profile"),
        ("2-cdp", "cdp"),
        ("2-auto-connect", "auto-connect"),
        ("3-plain", "restore"),
        ("4-large", "limit"),
        ("4-load", "load"),
        ("4-start", "start script"),
        ("4-result", "restore"),
        ("5-plain", "invalid"),
        ("5-capture", "invalid"),
        ("6-host", "app.front.test"),
        ("7-cookie", ""),
        ("8-encrypted", "JSON"),
        ("9-login", "sign-in page"),
    ],
)
def test_optional_copy_keeps_the_native_step(
    tmp_path: Path,
    request: pytest.FixtureRequest,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    case: str,
    cause: str,
) -> None:
    if case == "9-login":
        fallback_login(
            tmp_path,
            request.getfixturevalue("browser"),
            request.getfixturevalue("site"),
            request.getfixturevalue("role"),
            capsys,
        )
        return
    native, errors = command_trace(tmp_path, case, capsys, monkeypatch, with_copy=False)
    assert not errors
    try:
        calls, errors = command_trace(
            tmp_path, case, capsys, monkeypatch, with_copy=True
        )
    except ValueError as error:
        raise AssertionError(f"{case} refused the native command") from error
    assert app.TOKEN not in "".join(errors)
    if case == "1-open":
        assert ("eval", "--stdin") in calls
        assert calls[-1] == (
            "--session",
            "fresh",
            "open",
            "https://app.front.test/account",
        )
        assert not errors
    elif not cause:
        assert not errors and calls == native
    else:
        assert len(errors) == 1 and "IndexedDB" in errors[0] and cause in errors[0]
        assert len(errors[0].splitlines()) == 1
        note = calls.index(("note",))
        assert calls[note + 1 :] == native
        if case.startswith(("3-", "4-")):
            assert calls[note - 1] == ("close",)


def test_signin_preserves_the_encrypted_native_state(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    import os

    monkeypatch.setenv("AGENT_BROWSER_ENCRYPTION_KEY", os.urandom(32).hex())
    app.cookie_with_cache(tmp_path, browser)
    result = capsys.readouterr()
    assert "skipped IndexedDB" in result.err
    encrypted = role.with_suffix(".json.enc")
    assert Path(result.out.strip()) == encrypted
    assert encrypted.stat().st_size > 0
    assert list(role.parent.iterdir()) == [encrypted]
    name = session()
    try:
        plain_step(
            tmp_path, name, "--state", str(encrypted), "open", site + "/app.html"
        )
        plain_step(tmp_path, name, "wait", '[data-signed="yes"]')
    finally:
        plain_step(tmp_path, name, "close")


@pytest.mark.parametrize("failure", ["timeout", "parse", "eval", "reopen", "close"])
def test_cookie_signin_survives_a_failed_dump(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    failure: str,
) -> None:
    import browser_signin

    app.login_page(
        tmp_path,
        'document.cookie = "fixture=signed; Path=/";' + app.move_to("/app.html"),
    )
    app.account_page(
        tmp_path,
        'if (!document.cookie.includes("fixture=signed")) location.replace("/login");',
    )
    real = browser_signin.run_tool

    def fail_dump(
        tool: str, folder: Path, name: str, *arguments: str, text: str | None = None
    ) -> subprocess.CompletedProcess[str]:
        if (failure == "reopen" and arguments[:1] == ("--state",)) or (
            failure == "close" and arguments == ("close",)
        ):
            real(tool, folder, name, *arguments, text=text)
            return subprocess.CompletedProcess(arguments, 1, app.TOKEN, app.TOKEN)
        if failure not in ("reopen", "close") and text and "const valueKind" in text:
            if failure == "timeout":
                raise subprocess.TimeoutExpired(arguments, 1)
            return subprocess.CompletedProcess(
                arguments, int(failure == "eval"), app.TOKEN, app.TOKEN
            )
        return real(tool, folder, name, *arguments, text=text)

    monkeypatch.setattr(browser_signin, "run_tool", fail_dump)
    assert app.signin(browser, tmp_path) == 0
    assert app.COPY not in json.loads(role.read_text())
    error = capsys.readouterr().err
    assert "skipped" in error and failure in error.lower() and app.TOKEN not in error


def test_oversized_dump_stops_reading_before_the_last_row(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    from browser_signin import dump_indexed_db
    from ui_load_frames import tool_steps

    name = session()
    step, _, _ = tool_steps(browser.ensure_tool(), tmp_path, name)
    try:
        plain_step(tmp_path, name, "open", site + "/cached")
        step(
            "eval",
            "--stdin",
            text="""
        new Promise((resolve) => {
          window.rowsRead = 0;
          const open = indexedDB.open("cache");
          open.onupgradeneeded = () => {
            const store = open.result.createObjectStore("entries");
            for (let i = 0; i < 40; i++) store.put("x".repeat(260000), i);
          };
          open.onsuccess = () => {
            open.result.close();
            for (const method of ["getAll", "openCursor"]) {
              const original = IDBObjectStore.prototype[method];
              IDBObjectStore.prototype[method] = function(...args) {
                const request = original.apply(this, args);
                request.addEventListener("success", () => {
                  if (request.result) rowsRead += method === "getAll" ? request.result.length : 1;
                });
                return request;
              };
            }
            resolve(true);
          };
        })
        """,
        )
        with pytest.raises(ValueError, match="1000000-byte"):
            dump_indexed_db(step)
        assert int(step("eval", "window.rowsRead")) == 4
    finally:
        step("close")


@pytest.mark.parametrize("stage", ["restore", "count", "moved"])
def test_cookie_signin_skips_an_unusable_copy(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    stage: str,
) -> None:
    import browser_signin

    app.login_page(
        tmp_path,
        app.write_account(
            app.TOKEN,
            'document.cookie = "fixture=signed; Path=/";' + app.move_to("/app.html"),
        ),
    )
    app.account_page(
        tmp_path,
        'if (!document.cookie.includes("fixture=signed")) location.replace("/login");',
    )
    if stage == "moved":
        real = browser_signin.run_tool

        def move(
            tool: str, folder: Path, name: str, *args: str, text: str | None = None
        ) -> subprocess.CompletedProcess[str]:
            if text and "const valueKind" in text:
                browser.require(
                    real(
                        tool,
                        folder,
                        name,
                        "open",
                        site.replace("127.0.0.1", "localhost") + "/cached",
                    )
                )
            return real(tool, folder, name, *args, text=text)

        monkeypatch.setattr(browser_signin, "run_tool", move)
    else:
        script = tmp_path / "broken.js"
        method = "add" if stage == "restore" else "count"
        script.write_text(
            ('if (location.pathname === "/app.html") ' if stage == "count" else "")
            + f'IDBObjectStore.prototype.{method} = () => {{ throw new Error("fixture-one"); }};'
        )
        monkeypatch.setenv(browser.INIT_SCRIPTS, str(script))
    assert app.signin(browser, tmp_path) == 0
    error = capsys.readouterr().err
    assert error.count("skipped") == 1 and "IndexedDB" in error
    assert "capture again" not in error and app.TOKEN not in error
    assert app.COPY not in json.loads(role.read_text())
    name = session()
    try:
        plain_step(tmp_path, name, "--state", str(role), "open", site + "/app.html")
        assert plain_step(tmp_path, name, "get", "url").strip() == site + "/app.html"
    finally:
        plain_step(tmp_path, name, "close")


@pytest.mark.parametrize(
    ("configured", "landing", "same"),
    [
        ("https://app.example:443/login", "https://app.example/login", True),
        ("http://app.example:80/login", "http://app.example/login", True),
        ("https://APP.Example/login", "https://app.example/login", True),
        ("https://app.example:8443/login", "https://app.example/login", False),
    ],
)
def test_login_place_matches_browser_origins(
    tmp_path: Path, browser: ModuleType, configured: str, landing: str, same: bool
) -> None:
    from ui_load_frames import tool_steps

    step, _, _ = tool_steps(browser.ensure_tool(), tmp_path, session())
    try:
        step("open", "about:blank")
        normalized = step("eval", f"new URL({json.dumps(configured)}).href")
        assert browser.login_place(configured) == json.loads(normalized)
        assert (browser.login_place(configured) == browser.login_place(landing)) == same
    finally:
        step("close")


def test_signin_waits_for_a_form_free_redirect(
    tmp_path: Path, browser: ModuleType, role: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    get = app.Site.do_GET

    def progress(handler: app.Site) -> None:
        if handler.path == "/login?working":
            handler.reply(
                200,
                "<p>Signing in</p><script>setTimeout(() => {"
                'localStorage.setItem("fixture", "signed");'
                'location.replace("/app.html");}, 1500)</script>',
            )
        else:
            get(handler)

    monkeypatch.setattr(app.Site, "do_GET", progress)
    app.login_page(tmp_path, app.move_to("/login?working"))
    app.account_page(tmp_path, "show(true);")
    assert app.signin(browser, tmp_path) == 0
    assert "signed" in role.read_text()


@pytest.mark.parametrize("style", ["visibility:hidden", "opacity:0"])
def test_signin_ignores_a_closed_dialog_at_the_login_address(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    style: str,
) -> None:
    get = app.Site.do_GET

    def home(handler: app.Site) -> None:
        if handler.path == "/login" and "fixture=signed" in handler.headers.get(
            "Cookie", ""
        ):
            handler.reply(
                200,
                f'<p>Home</p><div role="dialog" aria-hidden="true" style="{style}">{app.LOGIN}</div>',
            )
        else:
            get(handler)

    monkeypatch.setattr(app.Site, "do_GET", home)
    app.login_page(
        tmp_path, 'document.cookie = "fixture=signed; Path=/";' + app.move_to("/login")
    )
    assert app.signin(browser, tmp_path) == 0
    assert json.loads(role.read_text())["cookies"]
    assert "the saved sign-in check cannot tell" in capsys.readouterr().err


@pytest.mark.parametrize(
    ("fragment", "encrypted"),
    [("", False), ("#/home", False), ("", True)],
    ids=["same-url", "hash-route", "encrypted"],
)
def test_cookie_signin_at_login_address_with_empty_database(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    fragment: str,
    encrypted: bool,
) -> None:
    import os

    if encrypted:
        monkeypatch.setenv("AGENT_BROWSER_ENCRYPTION_KEY", os.urandom(32).hex())
    get = app.Site.do_GET

    def signed(handler: app.Site) -> None:
        if handler.path == "/login" and "fixture=signed" in handler.headers.get(
            "Cookie", ""
        ):
            handler.reply(
                200,
                '<p>Home</p><script>indexedDB.open("cache").onupgradeneeded = e => e.target.result.createObjectStore("entries")</script>',
            )
        else:
            get(handler)

    monkeypatch.setattr(app.Site, "do_GET", signed)
    app.login_page(
        tmp_path,
        'document.cookie = "fixture=signed; Path=/";'
        + app.move_to("/login" + fragment),
    )
    assert app.signin(browser, tmp_path) == 0
    error = capsys.readouterr().err
    assert error.count("skipped") == 1
    assert "the saved sign-in check cannot tell" in error
    if encrypted:
        assert "encrypted" in error and role.with_suffix(".json.enc").is_file()
    else:
        saved = json.loads(role.read_text())
        assert saved["cookies"] and app.COPY not in saved
        assert "no IndexedDB store held rows after a test load" in error
    assert "worked without" not in error


def test_signin_names_the_http_error_and_role_url(
    tmp_path: Path, browser: ModuleType, role: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    app.login_page(tmp_path, app.move_to("/missing.html"))
    assert app.signin(browser, tmp_path) == 1
    error = capsys.readouterr().err
    assert "HTTP 404" in error and "role URL" in error and "credential" not in error
    assert not role.exists()
    app.page(
        tmp_path,
        "missing.html",
        '<p>Account</p><script>localStorage.setItem("fixture", "signed");</script>',
    )
    assert app.signin(browser, tmp_path) == 0


def test_dump_reports_only_the_named_databases_size(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    from browser_signin import dump_indexed_db
    from ui_load_frames import tool_steps

    step, _, _ = tool_steps(browser.ensure_tool(), tmp_path, session())
    try:
        step("open", site + "/cached")
        step(
            "eval",
            "--stdin",
            text="""
          Promise.all(["one", "two"].map(name => new Promise((resolve) => {
            const open = indexedDB.open(name);
            open.onupgradeneeded = () => open.result.createObjectStore("items").put("x".repeat(600000), 1);
            open.onsuccess = () => { open.result.close(); resolve(true); };
          })))
        """,
        )
        with pytest.raises(
            ValueError, match=r'database "(one|two)".*600\d{3} bytes'
        ) as error:
            dump_indexed_db(step)
        assert "1000000-byte" in str(error.value)
    finally:
        step("close")


@pytest.mark.parametrize(
    "script_text",
    [
        """
        const ready = new Promise(resolve => indexedDB.open("preload").onsuccess = resolve);
        const list = indexedDB.databases.bind(indexedDB);
        indexedDB.databases = async () => { await ready; return list(); };
        """,
        "IDBObjectStore.prototype.add = () => {};",
    ],
    ids=["start-script", "lost-write"],
)
def test_plain_restore_falls_back_to_a_cookie(
    tmp_path: Path, site: str, browser: ModuleType, role: Path, script_text: str
) -> None:
    app.cookie_with_cache(tmp_path, browser)
    script = tmp_path / "preload.js"
    script.write_text("window.fixtureStarted = true;\n" + script_text)
    name = session()
    try:
        plain_step(
            tmp_path,
            name,
            "--init-script",
            str(script),
            "--state",
            str(role),
            "open",
            site + "/app.html",
        )
        plain_step(tmp_path, name, "wait", '[data-signed="yes"]')
        assert (
            plain_step(tmp_path, name, "eval", "window.fixtureStarted").strip()
            == "true"
        )
        assert (
            plain_step(
                tmp_path,
                name,
                "eval",
                'indexedDB.databases().then(dbs => dbs.some(db => db.name === "account"))',
            ).strip()
            == "false"
        )
    finally:
        plain_step(tmp_path, name, "close")


@pytest.mark.parametrize("command", ["capture", "stepped", "measure"])
def test_no_state_commands_skip_the_restore_modules(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    command: str,
) -> None:
    import sys

    modules = {"browser_indexed_db", "browser_signin"}
    if command == "stepped":
        modules.add("ui_load_frames")
    for module in modules:
        monkeypatch.delitem(sys.modules, module, raising=False)
    app.account_page(tmp_path, "show(true);")
    url = site + "/app.html"
    if command == "measure":
        name = session()
        try:
            plain_step(tmp_path, name, "open", url)
            assert (
                browser.browser_command(
                    tmp_path, ["measure", "--session", name, "--name", command]
                )
                == 0
            )
        finally:
            plain_step(tmp_path, name, "close")
    elif command == "stepped":
        states = tmp_path / "states.json"
        states.write_text(
            json.dumps([{"name": command, "url": url, "steps": [["click", "#status"]]}])
        )
        browser.browser_command(
            tmp_path, ["capture", "--session", session(), "--states", str(states)]
        )
    else:
        app.capture(browser, tmp_path, url, command)
    app.check_images(
        app.kept(tmp_path, command), count=1 if command == "measure" else 3
    )
    assert modules.isdisjoint(sys.modules)


def test_three_captures_do_not_resend_the_outbox(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    sent: list[str] = []
    get = app.Site.do_GET

    def observe(handler: app.Site) -> None:
        if handler.path == "/outbox":
            sent.append(handler.path)
            handler.reply(200, "")
        else:
            get(handler)

    monkeypatch.setattr(app.Site, "do_GET", observe)
    app.outbox_page(
        tmp_path,
        False,
        """
        const opening = indexedDB.open("account");
        opening.onsuccess = () => {
          const tx = opening.result.transaction("outbox", "readwrite");
          const outbox = tx.objectStore("outbox");
          const count = outbox.count();
          count.onsuccess = () => {
            if (count.result) new Image().src = "/outbox";
            outbox.clear();
          };
          tx.oncomplete = () => opening.result.close();
        };
    """,
    )
    assert app.signin(browser, tmp_path) == 0
    assert sent == ["/outbox"]
    sent.clear()
    for index in range(3):
        name = f"outbox-{index}"
        app.capture(browser, tmp_path, site + "/app.html", name, "--state", str(role))
        app.check_images(app.kept(tmp_path, name))
    assert sent == []


def test_viewport_tracks_replacement_after_fallback(tmp_path: Path) -> None:
    from browser_indexed_db import CaptureState, check_restored
    from ui_load_frames import set_viewport

    origin = "https://app.example"
    path = tmp_path / "admin.json"
    path.write_text(json.dumps({app.COPY: {"origin": origin, "databases": [{}]}}))
    state = CaptureState(str(path))
    calls = []

    def step(*args: str, text: str | None = None) -> str:
        calls.append(args)
        return ""

    set_viewport(step, 390, state)
    assert calls[-2:] == [
        ("close",),
        ("--state", state, "set", "viewport", "390", "900"),
    ]
    assert not check_restored(state, origin)
    assert getattr(state, "replaced", False)


@pytest.mark.parametrize("opening", ["fresh", "plain-batch"])
def test_capture_records_replacement_after_fallback(
    tmp_path: Path, site: str, browser: ModuleType, role: Path, opening: str
) -> None:
    app.cookie_with_cache(tmp_path, browser)
    saved = json.loads(role.read_text())
    saved[app.COPY]["databases"][0]["version"] = -1
    role.write_text(json.dumps(saved))
    url = site + "/app.html"
    name = session()
    plain_step(tmp_path, name, "open", url)
    try:
        steps = [["click", "#status"]] if opening == "fresh" else []
        app.state_capture(tmp_path, browser, role, url, "fallback", steps, name)
        images = app.kept(tmp_path, "fallback")
        app.check_images(images)
        for image in images:
            record = json.loads(image.with_suffix(".json").read_text())
            assert record["replay"].get("opening") == opening
    finally:
        plain_step(tmp_path, name, "close")


def test_stepped_capture_records_a_fresh_open_after_replacing_a_session(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    app.signed_account(tmp_path, browser)
    real = browser.run_tool
    closes = 0

    def count(
        tool: str, folder: Path, session_name: str, *args: str, text: str | None = None
    ) -> subprocess.CompletedProcess[str]:
        nonlocal closes
        if args == ("close",):
            closes += 1
        return real(tool, folder, session_name, *args, text=text)

    monkeypatch.setattr(browser, "run_tool", count)
    name = session()
    url = site + "/app.html"
    plain_step(tmp_path, name, "open", url)
    try:
        app.state_capture(
            tmp_path, browser, role, url, "steps", [["click", "#status"]], name
        )
        images = app.kept(tmp_path, "steps")
        app.check_images(images)
        for image in images:
            record = json.loads(image.with_suffix(".json").read_text())
            assert record["replay"]["opening"] == "fresh"
        assert closes == len(browser.WIDTHS) + 1
    finally:
        plain_step(tmp_path, name, "close")


@pytest.mark.parametrize(
    ("source", "host", "related"),
    [
        ("api.example.test", "app.example.test", True),
        ("api.example.test", "example.test", True),
        (".example.test", "app.example.test", True),
        ("api.example.test", "app.other.test", False),
        ("127.0.0.1", "localhost", False),
        ("127.0.0.1", "10.0.0.1", False),
        ("localhost", "app.localhost", False),
        ("127.0.0.1", "127.0.0.1", True),
    ],
)
def test_capture_checks_related_hosts(
    tmp_path: Path,
    source: str,
    host: str,
    related: bool,
    capsys: pytest.CaptureFixture[str],
) -> None:
    from browser_indexed_db import check_restored

    state = tmp_path / "admin.json"
    origin = "https://" + source.lstrip(".")
    state.write_text(
        json.dumps(
            {
                app.COPY: {
                    "origin": origin,
                    "databases": [{"name": "db", "stores": [{"name": "store"}]}],
                }
            }
        )
    )
    assert check_restored(str(state), f"https://{host}/app")
    assert ("IndexedDB" in capsys.readouterr().err) != related


def test_plain_restore_cleans_up_on_sigterm(
    tmp_path: Path, browser: ModuleType, role: Path, site: str
) -> None:
    import os
    import signal
    import sys

    app.cookie_with_cache(tmp_path, browser)
    name = session()
    script = """
import signal, sys
from pathlib import Path
import browser
real = browser.run_tool
def pause(tool, folder, name, *args, text=None):
    if args[:3] == ("--json", "state", "load"):
        print("routed", flush=True)
        signal.pause()
    result = real(tool, folder, name, *args, text=text)
    if args[:2] == ("network", "unroute") or args == ("close",):
        print(args[-1], result.returncode, flush=True)
    return result
browser.run_tool = pause
raise SystemExit(browser.browser_command(Path(sys.argv[1]), sys.argv[2:]))
"""
    args = ["--session", name, "--state", str(role), "open", site + "/app.html"]
    try:
        with subprocess.Popen(
            [sys.executable, "-c", script, str(tmp_path), *args],
            env={**os.environ, "PYTHONPATH": str(SOURCE / ".hooks")},
            stdout=subprocess.PIPE,
            text=True,
        ) as child:
            assert child.stdout is not None
            assert child.stdout.readline().strip() == "routed"
            child.send_signal(signal.SIGTERM)
            output, _ = child.communicate(timeout=30)
            assert output.splitlines() == [site + "/** 0", "close 0"]
            assert child.returncode == 128 + signal.SIGTERM
    finally:
        plain_step(tmp_path, name, "close")


def test_plain_state_keeps_the_requested_namespace(
    tmp_path: Path, browser: ModuleType, role: Path, site: str
) -> None:
    app.cookie_with_cache(tmp_path, browser)
    name = session()
    options = ["--namespace", session()]
    try:
        plain_step(
            tmp_path, name, *options, "--state", str(role), "open", site + "/app.html"
        )
        assert not browser.limit_sessions(
            browser.ensure_tool(), browser.output_folder(tmp_path), name
        )
        plain_step(tmp_path, name, *options, "wait", '[data-signed="yes"]')
    finally:
        plain_step(tmp_path, name, *options, "close")
        plain_step(tmp_path, name, "close")


@pytest.mark.parametrize("interrupt", [True, False])
def test_plain_restore_removes_routes_when_stopped(
    tmp_path: Path, interrupt: bool
) -> None:
    from browser_indexed_db import prepare_plain_state

    state = tmp_path / "admin.json"
    origin = "https://app.example.test"
    state.write_text(
        json.dumps(
            {
                "origins": [{"origin": "https://api.example.test"}],
                app.COPY: {
                    "origin": origin,
                    "databases": [{"name": "db", "stores": []}],
                },
            }
        )
    )
    active: set[str] = set()

    def stop(*arguments: str, text: str | None = None) -> str:
        if arguments[:2] == ("network", "route"):
            active.add(arguments[2])
        elif arguments[:2] == ("network", "unroute"):
            active.remove(arguments[2])
        elif arguments[:3] == ("--json", "state", "load"):
            assert len(active) == 2
            if interrupt:
                raise KeyboardInterrupt
            raise ValueError("failed")
        return ""

    args = [
        "--session",
        session(),
        "--state",
        str(state),
        "set",
        "viewport",
        "390",
        "900",
    ]
    if interrupt:
        with pytest.raises(KeyboardInterrupt):
            prepare_plain_state(stop, tmp_path, args, False)
    else:
        assert prepare_plain_state(stop, tmp_path, args, False) == args
    assert not active


def test_placeholder_refuses_measure_and_screenshot_until_the_real_open(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    site: str,
    capsys: pytest.CaptureFixture[str],
) -> None:
    app.signed_account(tmp_path, browser)
    name = session()
    image = tmp_path / "shot.png"
    try:
        plain_step(
            tmp_path, name, "--state", str(role), "set", "viewport", "390", "900"
        )
        measure = ["measure", "--session", name, "--name", "pending"]
        assert browser.browser_command(tmp_path, measure) == 1
        assert "open the real page" in capsys.readouterr().err
        assert not app.kept(tmp_path, "pending")
        with pytest.raises(AssertionError, match="open the real page"):
            plain_step(tmp_path, name, "screenshot", str(image))
        assert not image.exists()
        plain_step(tmp_path, name, "open", site + "/app.html")
        assert browser.browser_command(tmp_path, measure) == 0
        app.check_images(app.kept(tmp_path, "pending"), count=1)
        plain_step(tmp_path, name, "screenshot", str(image))
        assert image.is_file()
    finally:
        plain_step(tmp_path, name, "close")


def test_screenshot_without_a_state_note_loads_no_restore_modules(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import sys

    import browser
    import browser_notes

    modules = {"browser_indexed_db", "ui_load_frames", "ui_requests"}
    for name in modules:
        monkeypatch.delitem(sys.modules, name, raising=False)
    monkeypatch.setattr(browser, "ensure_tool", lambda: "unused")

    def fresh(*args: object) -> bool:
        return False

    monkeypatch.setattr(browser, "limit_sessions", fresh)

    def checked(*args: object, **kwargs: object) -> None:
        raise RuntimeError("checked")

    monkeypatch.setattr(browser_notes, "record_action", checked)
    with pytest.raises(RuntimeError, match="checked"):
        browser.plain_steps(
            tmp_path, ["--session", session(), "screenshot", "shot.png"]
        )
    assert modules.isdisjoint(sys.modules)
