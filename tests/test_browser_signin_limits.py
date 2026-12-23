"""`browser signin` says that the wait limit ended when the login form never comes."""

from pathlib import Path
from types import ModuleType

import pytest
import test_browser_signin as app

role = app.role


def test_a_sign_in_past_the_tool_limit_names_the_wait_limit(
    tmp_path: Path,
    browser: ModuleType,
    role: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setenv("AGENT_BROWSER_DEFAULT_TIMEOUT", "1000")

    def no_form(handler: app.Site) -> None:
        handler.reply(200, "<p>Loading</p>")

    monkeypatch.setattr(app.Site, "do_GET", no_form)
    assert app.signin(browser, tmp_path) == 1
    assert (
        "the sign-in did not complete within the wait limit. Check the role URL and "
        "credential names HE_TEST_USER and HE_TEST_PASSWORD, then run "
        "`hard-eng.py browser signin admin --session <new-name>` again."
    ) in capsys.readouterr().err
    assert not role.exists()
