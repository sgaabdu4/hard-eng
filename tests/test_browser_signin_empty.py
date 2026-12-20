"""`browser signin` refuses a saved state that holds no cookie, no storage and no IndexedDB copy, plain or encrypted."""

import os
import subprocess
from pathlib import Path
from types import ModuleType

import pytest
import test_browser_signin as app
from test_browser import Site
from test_browser_signin_transit import SETTLE_STARTS
from ui_measure import LIMITS

role = app.role
NOTHING = "The app saved nothing that a later run can restore"
TIMER_MS = 2 * LIMITS["settle_ms"]
UNCHECKED = "the saved state is encrypted and was not checked for content"
THEN = app.move_to("/app.html")
COOKIE, STORED = "c00kie-v4lue", "st0rage-v4lue"
ITEMS = {
    "cookie": (f'document.cookie = "fixture={COOKIE}; Path=/";' + THEN, COOKIE),
    "cookie-other-path": (
        f'document.cookie = "fixture={COOKIE}; Path=/elsewhere";' + THEN,
        COOKIE,
    ),
    "storage": (f'localStorage.setItem("fixture", "{STORED}");' + THEN, STORED),
    "indexeddb": (app.write_account(app.TOKEN, THEN, '"x"'), app.TOKEN),
}


def encrypt(monkeypatch: pytest.MonkeyPatch) -> str:
    key = os.urandom(32).hex()
    monkeypatch.setenv("AGENT_BROWSER_ENCRYPTION_KEY", key)
    return key


def app_after(root: Path, login: str) -> None:
    app.login_page(root, login)
    app.account_page(root, "show(true);")


def refused(
    browser: ModuleType, root: Path, state: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    assert app.signin(browser, root) == 1
    error = capsys.readouterr().err
    assert "the sign-in did not complete" in error and NOTHING in error
    assert not state.exists() and not state.with_suffix(".json.enc").exists()


@pytest.mark.parametrize("cookie", [True, False], ids=["cookie", "indexeddb"])
def test_signin_refuses_a_sign_in_that_waits_on_a_timer(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
    cookie: bool,
) -> None:
    then = app.move_to("/app.html")
    write = (
        'document.cookie = "fixture=signed; Path=/";' + then
        if cookie
        else app.write_account(app.TOKEN, then, '"x"')
    )
    timer = f"settleStarts.then(() => setTimeout(() => {{ {write} }}, {TIMER_MS}));"
    app.login_page(tmp_path, SETTLE_STARTS + timer)
    app.account_page(tmp_path, "show(true);")
    refused(browser, tmp_path, role, capsys)


@pytest.mark.parametrize(
    "case", ["same-url", "wrong-second", "landing-path", "http-error-second"]
)
def test_signin_refuses_each_named_case_that_saves_nothing(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: str,
) -> None:
    if case == "same-url":
        original = Site.do_GET

        def account(handler: Site) -> None:
            if handler.path == "/login?submitted":
                handler.reply(200, "<p>Account</p>")
                return
            original(handler)

        monkeypatch.setattr(Site, "do_GET", account)
        app.login_page(tmp_path, app.move_to("/login?submitted"))
    elif case == "http-error-second":
        app.login_page(tmp_path, app.move_to("/missing.html"))
        app.page(tmp_path, "missing.html", "<p>Account</p>")
    else:
        landing = "/app.html?code=fixture-once#fixture-fragment"
        app.login_page(
            tmp_path, app.move_to(landing if case == "landing-path" else "/app.html")
        )
        app.account_page(tmp_path, "show(true);")
    refused(browser, tmp_path, role, capsys)


def test_a_refused_sign_in_leaves_no_earlier_state(
    tmp_path: Path, browser: ModuleType, role: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    role.write_text('{"cookies": [{"name": "earlier"}], "origins": []}')
    role.with_suffix(".json.enc").write_text("earlier")
    app_after(tmp_path, THEN)
    refused(browser, tmp_path, role, capsys)


def test_an_encrypted_state_that_holds_nothing_is_refused(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    encrypt(monkeypatch)
    app_after(tmp_path, THEN)
    refused(browser, tmp_path, role, capsys)


@pytest.mark.parametrize("item", list(ITEMS))
def test_an_encrypted_state_with_one_item_is_kept(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    item: str,
) -> None:
    key = encrypt(monkeypatch)
    login, value = ITEMS[item]
    app_after(tmp_path, login)
    assert app.signin(browser, tmp_path) == 0
    result = capsys.readouterr()
    assert role.with_suffix(".json.enc").is_file() and not role.exists()
    assert UNCHECKED not in result.err
    assert value not in result.out + result.err and key not in result.out + result.err


@pytest.mark.parametrize("failing", ["state", "count"])
def test_an_encrypted_state_that_cannot_be_read_keeps_todays_result(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    failing: str,
) -> None:
    import browser_signin

    encrypt(monkeypatch)
    run = browser_signin.run_tool

    def broken(
        tool: str, folder: Path, session: str, *arguments: str, text: str | None = None
    ) -> subprocess.CompletedProcess[str]:
        if (failing == "state" and arguments[:2] == ("state", "show")) or (
            failing == "count" and text == browser_signin.COUNT_JS
        ):
            return subprocess.CompletedProcess([tool], 1, "", "no reply")
        return run(tool, folder, session, *arguments, text=text)

    monkeypatch.setattr(browser_signin, "run_tool", broken)
    app_after(tmp_path, THEN)
    assert app.signin(browser, tmp_path) == 0
    assert capsys.readouterr().err.count(UNCHECKED) == 1
    assert role.with_suffix(".json.enc").is_file()


def test_a_plain_state_adds_no_tool_call(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import browser_signin

    calls: list[tuple[tuple[str, ...], str | None]] = []
    run = browser_signin.run_tool

    def record(
        tool: str, folder: Path, session: str, *arguments: str, text: str | None = None
    ) -> subprocess.CompletedProcess[str]:
        calls.append((arguments, text))
        return run(tool, folder, session, *arguments, text=text)

    monkeypatch.setattr(browser_signin, "run_tool", record)
    app_after(tmp_path, ITEMS["cookie"][0])
    assert app.signin(browser, tmp_path) == 0
    assert role.is_file() and ("state", "save") in {call[:2] for call, _ in calls}
    added = [
        call
        for call, text in calls
        if call[:2] == ("state", "show") or text == browser_signin.COUNT_JS
    ]
    assert added == []
