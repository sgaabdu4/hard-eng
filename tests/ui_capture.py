"""Helpers that capture a served page at each width, for the screen quality tests."""

import json
import os
import re
import subprocess
from collections import Counter
from collections.abc import Callable, Generator
from contextlib import contextmanager
from pathlib import Path
from types import ModuleType
from urllib.parse import urlsplit

import pytest
from test_browser import session
from ui_measure import LIMITS

WIDTHS = (390, 768, 1280)
PRESS_STYLE = "button:active,a:active,[role=button]:active{transform:scale(.98)}"
SHARED = "test-shared"
NAMESPACE = f"he-test-{os.getpid()}"
CLEAR_PATH = "/clear-site-data"
CLEAN = ["", 0, 0, 0, 0, 0, 0]
LEFT = (
    "(async () => JSON.stringify([document.cookie, localStorage.length,"
    " sessionStorage.length, (await indexedDB.databases()).length,"
    " (await navigator.serviceWorker.getRegistrations()).length,"
    " (await caches.keys()).length,"
    " await fetch(PAGE, {cache: 'only-if-cached', mode: 'same-origin'})"
    ".then((reply) => (reply.ok ? 1 : 0), () => 0)]))()"
)
# A page text with none of these cannot change after its load, so its capture needs no quiet time.
CAN_CHANGE = re.compile(
    r"<(script|i?frame|object|embed|video|audio|animate|set|template|link|image|use|marquee|\w+-)|src|url\(|image-set\(|\sbackground\s*=|@import|http-equiv|animation|transition|\son\w+\s*=",
    re.IGNORECASE,
)
opened: list[str] = []
worker_tools: list[Path] = []


def cleared(
    run: Callable[..., subprocess.CompletedProcess[str]],
    tool: str,
    folder: Path,
    name: str,
) -> bool:
    """The page's own server answers CLEAR_PATH with Clear-Site-Data for its cache, cookies and storage; the check reads each back, with the cache entry of the last page."""
    try:
        page = json.loads(run(tool, folder, name, "eval", "location.href").stdout)
        if not str(page).startswith("http"):
            return False
        origin = "{0.scheme}://{0.netloc}".format(urlsplit(page))
        if run(tool, folder, name, "open", origin + CLEAR_PATH).returncode:
            return False
        left = run(tool, folder, name, "eval", LEFT.replace("PAGE", json.dumps(page)))
        return not left.returncode and json.loads(json.loads(left.stdout)) == CLEAN
    except ValueError:
        return False


@contextmanager
def shared_session(browser: ModuleType) -> Generator[str]:
    """One browser per test worker: the shared session lives in the worker's namespace and keeps the first test's tool folder, so its init scripts keep one path while each test has its own temporary folder; its close clears the page's cookies, storage and HTTP cache instead; a clear that fails or leaves anything closes it for real."""
    space, run = browser.checkout_space, browser.run_tool

    def worker_space(folder: Path, name: str = "") -> dict[str, str]:
        env = space(folder, name)
        return {**env, "AGENT_BROWSER_NAMESPACE": NAMESPACE} if name == SHARED else env

    def clear_on_close(
        tool: str, folder: Path, name: str, *arguments: str, text: str | None = None
    ) -> subprocess.CompletedProcess[str]:
        if name != SHARED or arguments[:1] != ("close",):
            return run(tool, folder, name, *arguments, text=text)
        opened[:] = [tool]
        if cleared(run, tool, folder, name):
            return subprocess.CompletedProcess([tool, *arguments], 0, "", "")
        return run(tool, folder, name, *arguments, text=text)

    import tool_setup

    worker_tools[:] = worker_tools or [tool_setup.shared_tool_folder()]
    with pytest.MonkeyPatch.context() as patch:
        patch.setattr(tool_setup, "shared_tool_folder", lambda: worker_tools[0])
        patch.setattr(browser, "checkout_space", worker_space)
        patch.setattr(browser, "run_tool", clear_on_close)
        yield SHARED


def close_shared() -> None:
    """Close this worker's shared browser at the end of the test session; the run's seal folder holds its namespace."""
    env = {**os.environ, "AGENT_BROWSER_NAMESPACE": NAMESPACE}
    for tool in opened:
        subprocess.run(
            [tool, "--session", SHARED, "close"],
            env=env,
            capture_output=True,
            check=False,
            timeout=60,
        )


def capture(
    browser: ModuleType,
    tmp_path: Path,
    site: str,
    name: str,
    skip: tuple[str, ...] = (),
) -> dict[int, Counter[str]]:
    """Capture one served page at each width; return the finding rules at each width. A page that cannot change after its load skips the quiet time of the tool; every other page gets it in full."""
    page = tmp_path / f"pages/{name}.html"
    with shared_session(browser) as shared, pytest.MonkeyPatch.context() as patch:
        if page.is_file() and not CAN_CHANGE.search(page.read_text()):
            patch.setitem(LIMITS, "action_quiet_ms", 0)
        code = browser.browser_command(
            tmp_path,
            ["capture", f"{site}/{name}.html", "--session", shared, "--name", name],
        )
    folder = tmp_path / ".hard-eng/browser"
    assert code == findings_code(folder, name)
    return {
        width: Counter(
            finding["rule"]
            for finding in json.loads((folder / f"{name}-{width}.json").read_text())[
                "findings"
            ]
            if finding.get("selector") not in skip
        )
        for width in WIDTHS
    }


def findings_code(folder: Path, name: str) -> int:
    """The exit code of a finished capture: 1 when a record of the page has a finding."""
    return int(
        any(
            json.loads((folder / f"{name}-{width}.json").read_text())["findings"]
            for width in WIDTHS
        )
    )


def measure_refusal(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    hold: str | None,
) -> tuple[int, str]:
    """Open a page in a session with this hold script file (or none), then run `browser measure`: its exit code and its error text."""
    (tmp_path / "pages/plain.html").write_text(
        "<!doctype html><title>Plain</title><p>Plain</p>"
    )
    name = session()
    monkeypatch.setattr(browser, "hold_script_file", lambda: hold)
    tool, folder = browser.ensure_tool(), browser.output_folder(tmp_path)
    try:
        browser.require(
            browser.run_tool(tool, folder, name, "open", f"{site}/plain.html")
        )
        code = browser.browser_command(
            tmp_path, ["measure", "--session", name, "--name", "state"]
        )
        return code, capsys.readouterr().err
    finally:
        browser.run_tool(tool, folder, name, "close")
