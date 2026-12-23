"""`browser signin` says that the wait limit ended when the login form never comes."""

import subprocess
import time
from pathlib import Path
from types import ModuleType

import browser_signin
import pytest
import test_browser_signin as app

role = app.role
LIMIT_S = 1


def test_a_sign_in_past_the_tool_limit_names_the_wait_limit(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setenv("AGENT_BROWSER_DEFAULT_TIMEOUT", str(LIMIT_S * 1000))

    def no_form(handler: app.Site) -> None:
        handler.reply(200, "<p>Loading</p>")

    failed: list[tuple[tuple[str, ...], str, float]] = []
    run = browser_signin.run_tool

    def record(
        tool: str, folder: Path, session: str, *arguments: str, text: str | None = None
    ) -> subprocess.CompletedProcess[str]:
        start = time.monotonic()
        done = run(tool, folder, session, *arguments, text=text)
        if done.returncode:
            failed.append((arguments[:2], done.stderr, time.monotonic() - start))
        return done

    monkeypatch.setattr(browser_signin, "run_tool", record)
    monkeypatch.setattr(app.Site, "do_GET", no_form)
    assert app.signin(browser, tmp_path) == 1
    error = capsys.readouterr().err
    assert (
        "the sign-in did not complete within the wait limit. Check the role URL and "
        "credential names HE_TEST_USER and HE_TEST_PASSWORD, then run "
        "`hard-eng.py browser signin admin --session <new-name>` again."
    ) in error
    assert "The app saved nothing" not in error
    [(step, reason, waited)] = failed
    assert step == ("auth", "login")
    assert "Could not find the username field" in reason and waited >= LIMIT_S
    assert not role.exists()
