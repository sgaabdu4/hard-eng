"""`browser capture` and `browser measure` wait while the page shows its early shell (#1201): the shell's small text is a fault that only a read of the shell finds."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from test_browser import plain_step, session

SHELL_PAGE = (
    "<!doctype html><html lang=en><title>Orders</title>"
    "<style>body{margin:0;font:16px/1.5 system-ui,sans-serif;color:#1d1d1f;background:#fff}"
    "main{padding:24px}h1,p{margin:0 0 16px}</style><body>"
    "<main id=root MARK><h1>Orders</h1><p style=font-size:9px>Early shell</p></main>"
    "<script>TAKE_OVER</script></body></html>"
)
TAKE_OVER = (
    "setTimeout(() => { const root = document.getElementById('root');"
    " root.innerHTML = '<h1>Orders</h1><p>Three orders wait.</p>';"
    " root.removeAttribute('data-early-shell'); }, 1500);"
)


def write_page(tmp_path: Path, mark: str, script: str) -> None:
    page = SHELL_PAGE.replace("MARK", mark).replace("TAKE_OVER", script)
    (tmp_path / "pages/orders.html").write_text(page)


def rules(tmp_path: Path, name: str) -> list[list[str]]:
    records = sorted((tmp_path / ".hard-eng/browser").glob(f"{name}-*.json"))
    return [
        [str(item["rule"]) for item in json.loads(record.read_text())["findings"]]
        for record in records
    ]


@pytest.mark.parametrize(
    ("mark", "found"),
    [
        pytest.param("data-early-shell", [], id="the-app-is-read"),
        pytest.param("", ["text-size"], id="no-mark-no-wait"),
    ],
)
def test_capture_waits_for_the_app(
    tmp_path: Path, site: str, browser: ModuleType, mark: str, found: list[str]
) -> None:
    write_page(tmp_path, mark, TAKE_OVER)
    url = f"{site}/orders.html"
    assert browser.browser_command(
        tmp_path, ["capture", url, "--session", session()]
    ) == (1 if found else 0)
    assert rules(tmp_path, "capture") == [found] * 3


def measure_page(tmp_path: Path, site: str, browser: ModuleType, script: str) -> int:
    write_page(tmp_path, "data-early-shell", script)
    name = session()
    try:
        plain_step(tmp_path, name, "set", "viewport", "390", "900")
        plain_step(tmp_path, name, "open", f"{site}/orders.html")
        return browser.browser_command(
            tmp_path, ["measure", "--session", name, "--name", "open"]
        )
    finally:
        plain_step(tmp_path, name, "close")


def test_measure_waits_for_the_app(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert measure_page(tmp_path, site, browser, TAKE_OVER) == 0
    assert rules(tmp_path, "open") == [[]]


def test_measure_keeps_no_image_while_the_shell_stays(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
) -> None:
    assert measure_page(tmp_path, site, browser, "") != 0
    assert "still shows its early shell" in capsys.readouterr().err
    assert not list((tmp_path / ".hard-eng/browser").glob("open-*.png"))


@pytest.mark.parametrize(
    "script",
    [
        pytest.param("", id="never"),
        pytest.param(TAKE_OVER.replace("1500", "4000"), id="after-the-settle-time"),
    ],
)
def test_a_page_that_keeps_its_shell_keeps_no_image(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    capsys: pytest.CaptureFixture[str],
    script: str,
) -> None:
    write_page(tmp_path, "data-early-shell", script)
    url = f"{site}/orders.html"
    assert (
        browser.browser_command(tmp_path, ["capture", url, "--session", session()]) != 0
    )
    assert "still shows its early shell" in capsys.readouterr().err
    assert not list((tmp_path / ".hard-eng/browser").glob("capture-*.png"))
