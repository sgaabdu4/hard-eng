import json
from pathlib import Path
from types import ModuleType

from png_reader import decode
from test_browser import is_red, page, plain_step, session

STICKY_PAGE = (
    "<style>*{box-sizing:border-box}body{margin:0;background:#fafafa;font:15px/1.55 sans-serif}"
    "main{padding-bottom:64px;background:#f0dcc8}"
    "header{position:sticky;top:0;z-index:20;height:80px;background:#fff}"
    "section{margin:16px;padding:16px;border-radius:20px;background:#fff}"
    "button{min-height:44px;border-radius:22px;border:1px solid #ccc;background:#fff}"
    "nav{position:fixed;left:0;right:0;bottom:0;z-index:30;height:64px;display:grid;"
    "grid-template-columns:1fr 1fr;border-top:4px solid #c80000;background:#0000c8}"
    "nav span{margin:18px auto;width:40px;height:20px;background:#00c800}"
    "</style><main><div><header>Title</header><h1>Title</h1>"
    + "<section><h2>Day</h2><p>Line one</p><p>Line two</p><button>Act</button></section>"
    * 4
    + "</div></main><nav aria-label=Tabs><span></span><span></span></nav>"
)
STRICT_PAGE = (
    "<!doctype html><html lang=en><head><title>Page</title>"
    "<meta http-equiv=Content-Security-Policy content=\"style-src 'self'\">"
    "<link rel=stylesheet href=strict.css></head><body><main></main>"
    "<nav aria-label=Tabs><span></span></nav>"
    "<script>document.querySelector('nav').style.setProperty('--tone', '#0000c8')</script>"
    "</body></html>"
)
STRICT_STYLE = (
    "body{margin:0}main{height:2400px}"
    "nav{position:fixed;left:0;right:0;bottom:0;height:64px;background:var(--tone)}"
    "nav span{display:block;margin:18px auto;width:40px;height:20px;background:#00c800}"
)


def test_measure_draws_the_whole_bottom_bar_beside_a_sticky_header_every_time(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page(tmp_path, "sticky.html", STICKY_PAGE)
    name = session()
    plain_step(tmp_path, name, "set", "viewport", "390", "900")
    drawn = []
    try:
        for _ in range(10):
            plain_step(tmp_path, name, "open", f"{site}/sticky.html")
            code = browser.browser_command(
                tmp_path,
                ["measure", "--session", name, "--name", "sticky", "--ring", "nav"],
            )
            assert code == 0
            _, height, rows, step = decode(
                tmp_path / ".hard-eng/browser/sticky-390.png"
            )
            border = rows[height - 61][5 * step : 5 * step + 3]
            child = rows[height - 36][97 * step : 97 * step + 3]
            drawn.append(
                (tuple(border), tuple(child)) == ((200, 0, 0), (0, 200, 0))
                and is_red(rows, step, 1, height - 32)
            )
    finally:
        plain_step(tmp_path, name, "close")
    assert all(drawn), f"{drawn.count(True)} of {len(drawn)} captures drew the bar"


def test_measure_after_a_scroll_keeps_the_page_height_and_the_bar_on_screen(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page(tmp_path, "sticky.html", STICKY_PAGE)
    name = session()
    folder = tmp_path / ".hard-eng/browser"
    plain_step(tmp_path, name, "set", "viewport", "390", "900")
    heights = []
    try:
        plain_step(tmp_path, name, "open", f"{site}/sticky.html")
        page_height = int(
            plain_step(tmp_path, name, "eval", "document.documentElement.scrollHeight")
        )
        for scroll in (0, 300):
            plain_step(tmp_path, name, "eval", f"scrollTo(0, {scroll})")
            code = browser.browser_command(
                tmp_path,
                ["measure", "--session", name, "--name", "sticky", "--ring", "nav"],
            )
            assert code == 0
            record = json.loads((folder / "sticky-390.json").read_text())
            heights.append(record["image_height"])
        plain_step(tmp_path, name, "click", "nav span")
    finally:
        plain_step(tmp_path, name, "close")
    _, height, rows, step = decode(folder / "sticky-390.png")
    assert heights == [page_height, page_height] == [height, height]
    assert tuple(rows[height - 61][5 * step : 5 * step + 3]) == (200, 0, 0)


def test_measure_gives_the_bar_its_style_back_on_a_page_that_blocks_style_attributes(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    (tmp_path / "pages" / "strict.css").write_text(STRICT_STYLE)
    (tmp_path / "pages" / "strict.html").write_text(STRICT_PAGE)
    name = session()
    plain_step(tmp_path, name, "set", "viewport", "390", "900")
    try:
        plain_step(tmp_path, name, "open", f"{site}/strict.html")
        code = browser.browser_command(
            tmp_path,
            ["measure", "--session", name, "--name", "strict", "--ring", "nav"],
        )
        assert code == 0
        plain_step(tmp_path, name, "click", "nav span")
    finally:
        plain_step(tmp_path, name, "close")


def test_a_measure_that_stops_on_a_missing_ring_gives_the_bar_back(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page(tmp_path, "sticky.html", STICKY_PAGE)
    name = session()
    plain_step(tmp_path, name, "set", "viewport", "390", "900")
    try:
        plain_step(tmp_path, name, "open", f"{site}/sticky.html")
        code = browser.browser_command(
            tmp_path,
            ["measure", "--session", name, "--name", "sticky", "--ring", "#none"],
        )
        assert code == 1
        plain_step(tmp_path, name, "click", "nav span")
    finally:
        plain_step(tmp_path, name, "close")
