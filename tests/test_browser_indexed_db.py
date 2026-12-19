import json
import subprocess
from pathlib import Path
from types import ModuleType

import pytest
import test_browser_signin as app
from test_browser import plain_step, session

role = app.role


@pytest.mark.parametrize("failure", ["timeout", "parse", "eval"])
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
        if text and "const valueKind" in text:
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
    from browser_indexed_db import dump_indexed_db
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
