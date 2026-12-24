"""`browser signin` waits for the reopened page's database work, inside the settle limit, and names what was not saved."""

import json
import subprocess
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import pytest
import test_browser_signin as app
import test_browser_signin_transit as transit
from ui_measure import LIMITS

role = app.role
SETTLE_MS = LIMITS["settle_ms"]
PAST_MS = 600_000
FIRST = 'window.name = "first";' + app.move_to("/app.html")
# Work in another database, so a row count of the account store cannot wait for it.
HOLDS = {
    "open": """
const holding = indexedDB.open("hold", 1);
holding.onsuccess = () => {
  settleStarts.then(() => setTimeout(() => holding.result.close(), HOLD_MS));
  indexedDB.open("hold", 2).onsuccess = () => { WRITE };
};
""",
    "transaction": transit.HOLDS["transaction"],
}
IDLE = 'indexedDB.open("idle", 1).onsuccess = (event) => { window.idle = event.target.result; };'


def held(hold: str, ms: float, then: str) -> str:
    script = HOLDS[hold].replace("HOLD_MS", str(ms)).replace("WRITE", then)
    return transit.SETTLE_STARTS + script


def writes_again(hold: str, ms: float) -> str:
    """The reopened page empties its session record and writes it again after the held work."""
    again = held(hold, ms, app.write_account(app.TOKEN, "show(true)", '"x"'))
    cleared = app.CLEAR_STORE.replace("show(false);", again).replace(
        "request.onsuccess",
        'request.onupgradeneeded = () => request.result.createObjectStore("people",'
        ' {keyPath: "id"}).createIndex("kind", "kind", {unique: true});\n'
        "request.onsuccess",
    )
    read = app.IDB_READ.replace("262144", "1")
    return f'if (window.name === "first") {{ {read} }} else {{ {cleared} }}'


@pytest.mark.parametrize("hold", sorted(HOLDS))
def test_signin_waits_for_a_late_write_on_the_reopened_page(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
    hold: str,
) -> None:
    app.login_page(tmp_path, app.write_account(app.TOKEN, FIRST, '"x"'))
    app.account_page(tmp_path, writes_again(hold, transit.HOLD_MS))
    assert app.signin(browser, tmp_path) == 0
    saved = json.loads(role.read_text())[app.COPY]
    assert app.TOKEN in json.dumps(saved)
    assert "skipped" not in capsys.readouterr().err


@pytest.mark.parametrize("page", ["sign-in", "reopened"])
def test_signin_says_nothing_was_saved_in_time(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
    page: str,
) -> None:
    # The sign-in tests have a long limit for a busy machine; this one waits for its end.
    monkeypatch.setitem(LIMITS, "settle_ms", SETTLE_MS)
    if page == "sign-in":
        write = app.write_account(app.TOKEN, FIRST, '"x"')
        app.login_page(tmp_path, held("transaction", PAST_MS, write))
        app.account_page(tmp_path, "show(true);")
    else:
        app.login_page(tmp_path, app.write_account(app.TOKEN, FIRST, '"x"'))
        app.account_page(tmp_path, writes_again("transaction", PAST_MS))
    assert app.signin(browser, tmp_path) == 1
    error = capsys.readouterr().err
    assert (
        "the sign-in did not complete. The app saved nothing in time that a later "
        "run can restore: no cookie, no storage and no IndexedDB copy. Check the role "
        "URL and credential names HE_TEST_USER and HE_TEST_PASSWORD, then run "
        "`hard-eng.py browser signin admin --session <new-name>` again."
    ) in error
    assert "wait limit" not in error
    assert not role.exists()


def test_an_idle_database_connection_does_not_slow_the_sign_in(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import ui_load_frames

    limited: list[bool] = []
    settled = ui_load_frames.settled

    def recorded(
        step: Callable[..., str], storage: bool = False
    ) -> tuple[int, bool, str, bool]:
        reply = settled(step, storage)
        limited.append(reply[3])
        return reply

    monkeypatch.setattr(ui_load_frames, "settled", recorded)
    write = app.write_account(app.TOKEN, app.move_to("/app.html"), '"x"')
    app.login_page(tmp_path, IDLE + write)
    app.account_page(tmp_path, IDLE + app.IDB_READ.replace("262144", "1"))
    assert app.signin(browser, tmp_path) == 0
    assert app.TOKEN in role.read_text()
    assert limited == [False, False]


def test_a_failed_login_step_keeps_the_wait_limit_message(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    import browser_signin

    run = browser_signin.run_tool

    def broken(
        tool: str, folder: Path, session: str, *arguments: str, text: str | None = None
    ) -> subprocess.CompletedProcess[str]:
        if arguments[:2] == ("auth", "login"):
            return subprocess.CompletedProcess([tool], 1, "", "Timeout")
        return run(tool, folder, session, *arguments, text=text)

    monkeypatch.setattr(browser_signin, "run_tool", broken)
    assert app.signin(browser, tmp_path) == 1
    error = capsys.readouterr().err
    assert (
        "the sign-in did not complete within the wait limit. Check the role URL and "
        "credential names HE_TEST_USER and HE_TEST_PASSWORD, then run "
        "`hard-eng.py browser signin admin --session <new-name>` again."
    ) in error
    assert "saved nothing" not in error
    assert not role.exists()
