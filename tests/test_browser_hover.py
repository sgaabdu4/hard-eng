from pathlib import Path
from types import ModuleType

import pytest
from browser_notes import pointer_mark
from png_reader import decode
from test_browser import page, plain_step, session

HOVER_GREEN = (0, 200, 0)


def test_measure_keeps_no_hover_fill_after_a_click(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    page(
        tmp_path,
        "hover.html",
        "<style>body{margin:0}#row{width:200px;height:44px;background:#fff}"
        "#row:hover{background:#00c800}</style><div id=row>Row</div>",
    )
    name = session()
    plain_step(tmp_path, name, "set", "viewport", "768", "900")
    plain_step(tmp_path, name, "open", f"{site}/hover.html")
    plain_step(tmp_path, name, "click", "#row")
    code = browser.browser_command(
        tmp_path, ["measure", "--session", name, "--name", "hover"]
    )
    plain_step(tmp_path, name, "close")
    assert code == 0
    _, _, rows, step = decode(tmp_path / ".hard-eng/browser/hover-768.png")
    assert tuple(rows[30][150 * step : 150 * step + 3]) != HOVER_GREEN


TOOLTIP = (
    "<style>body{margin:0}#t{width:200px;height:44px;background:#fff}"
    "#tip{display:none;position:absolute;left:0;top:100px;width:200px;height:44px;"
    "background:#c800c8}#t:hover+#tip{display:block}"
    "#other{position:absolute;left:300px;top:0;width:60px;height:44px}</style>"
    "<div id=t>Target</div><div id=tip>Tip</div><button id=other>Go</button>"
)
TIP_COLOUR = (200, 0, 200)


def tooltip_pixel(
    tmp_path: Path,
    site: str,
    browser: ModuleType,
    *steps: tuple[str, ...],
) -> tuple[int, ...]:
    """The colour inside the tooltip box of a measured image, after the steps."""
    page(tmp_path, "tip.html", TOOLTIP)
    name = session()
    plain_step(tmp_path, name, "set", "viewport", "768", "900")
    plain_step(tmp_path, name, "open", f"{site}/tip.html")
    for step in steps:
        plain_step(tmp_path, name, *(part.format(site=site) for part in step))
    code = browser.browser_command(
        tmp_path, ["measure", "--session", name, "--name", "tip"]
    )
    plain_step(tmp_path, name, "close")
    assert code == 0
    _, _, rows, size = decode(tmp_path / ".hard-eng/browser/tip-768.png")
    return tuple(rows[120][100 * size : 100 * size + 3])


@pytest.mark.parametrize(
    "pointer_step", [("hover", "#t"), ("mouse", "move", "50", "20")]
)
def test_measure_keeps_the_tooltip_that_a_hover_step_opened(
    tmp_path: Path, site: str, browser: ModuleType, pointer_step: tuple[str, ...]
) -> None:
    assert tooltip_pixel(tmp_path, site, browser, pointer_step) == TIP_COLOUR


@pytest.mark.parametrize(
    "later_step", [("click", "#other"), ("open", "{site}/tip.html")]
)
def test_measure_drops_the_tooltip_once_a_later_step_moves_the_pointer(
    tmp_path: Path, site: str, browser: ModuleType, later_step: tuple[str, ...]
) -> None:
    shown = tooltip_pixel(tmp_path, site, browser, ("hover", "#t"), later_step)
    assert shown != TIP_COLOUR


@pytest.mark.parametrize(
    ("steps", "held"),
    [
        (["hover", "#t"], True),
        (["mouse", "move", "5", "5"], True),
        (["find", "text", "Save", "hover"], True),
        (["find", "nth", "2", ".row", "hover"], True),
        (["click", "#t"], False),
        (["find", "role", "button", "click"], False),
        (["mouse", "down"], False),
        (["open", "http://127.0.0.1/x"], False),
        (["wait", "#t"], None),
        (["eval", "1"], None),
    ],
)
def test_the_pointer_note_follows_the_last_step_that_moves_it(
    browser: ModuleType, steps: list[str], held: bool | None
) -> None:
    expected = None if held is None else ("s", held)
    assert pointer_mark(["--session", "s", *steps]) == expected
    assert pointer_mark(["--session=s", *steps]) == expected
    assert pointer_mark([*steps, "--session", "s"]) is None


@pytest.mark.parametrize(
    ("argv", "expected"),
    [
        (["--session", "s", "--json", "click", "#t"], ("s", False)),
        (["--session", "s", "--headed", "--json", "hover", "#t"], ("s", True)),
        (["--json", "--session", "s", "click", "#t"], ("s", False)),
        (["--session", "s", "--ignore-https-errors", "hover", "#t"], ("s", True)),
        (["--session", "s", "--ignore-https-errors", "open", "/"], ("s", False)),
        (["--ignore-https-errors", "--session=s", "hover", "#t"], ("s", True)),
        (["--state", "x.json", "--session", "s", "open", "/"], ("s", False)),
        (["--session", "s", "--state", "x.json", "click", "#t"], ("s", False)),
        (
            ["--args", "--disable-dev-shm-usage", "--session", "s", "open", "/"],
            ("s", False),
        ),
        (
            ["--session", "s", "--args=--disable-dev-shm-usage", "open", "/"],
            ("s", False),
        ),
    ],
)
def test_a_plain_flag_beside_the_step_is_read_past(
    browser: ModuleType, argv: list[str], expected: tuple[str, bool] | None
) -> None:
    assert pointer_mark(argv) == expected


@pytest.mark.usefixtures("browser")
def test_launch_arguments_keep_the_opened_route(tmp_path: Path, site: str) -> None:
    from browser_notes import session_position

    page(tmp_path, "start.html", "<p>Start</p>")
    tab = session()
    try:
        plain_step(
            tmp_path,
            tab,
            "--args",
            "--disable-dev-shm-usage",
            "open",
            f"{site}/start.html",
        )
        route, _, context = session_position(
            tmp_path / ".hard-eng/browser", tab, float("inf")
        )
        assert (route, context) == ("/start.html", ["browser-args"])
    finally:
        plain_step(tmp_path, tab, "close")
