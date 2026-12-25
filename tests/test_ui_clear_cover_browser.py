"""The base comparison counts a press area only when it hides words or takes the press of a control (#1915)."""

import copy
from pathlib import Path
from types import ModuleType
from typing import cast

import pytest
from measure_pages import measure_page_text
from test_ui_view_browser import worse

STYLE = (
    "<!doctype html><html lang=en><title>Homes</title><style>"
    "body{margin:24px;font:16px/1.5 sans-serif;color:#222;background:#fff}"
    "li{position:relative;padding:16px 0}ul{list-style:none;padding:0;margin:0}"
    "a{color:inherit}p{margin:0}%s</style><h1>Homes</h1><ul>%s</ul>"
)
WHOLE = STYLE % (
    "a{display:block;text-decoration:none}",
    "<li><a href=/a><p>Mill Lane</p><p>Two bedrooms, first floor</p></a></li>",
)
AREA = "a::after{content:'';position:absolute;inset:0}"
PLACED = ".x{position:absolute;inset:0}"
WORDS = "<p>Two bedrooms, first floor</p>"
LINK = "<p><a href=/a>Mill Lane</a></p>"
ROW = f"<li>{LINK}{WORDS}</li>"


def covered(lines: list[str]) -> bool:
    return any(
        line.startswith("Two bedrooms") and "covered by" in line for line in lines
    )


TOP = AREA + "a::after{z-index:2}"
BOX = f"<li>{LINK}{WORDS}<a class=x href=/a aria-label='Mill Lane page'></a></li>"
# A painted layer that takes no press, below the clear press area.
FLAT = "position:absolute;inset:0;background:#fff;pointer-events:none;z-index:1"
ICON = "<svg viewBox='0 0 9 9'><path d='M0 0h9v9z'/></svg>"
ICON_ROW = f"<li><p><a href=/a>{ICON}Mill Lane</a></p>{WORDS}</li>"
SHOWN = "<script>document.querySelector('#p').%s()</script>"

CASES = {
    "clear": (AREA, ROW, False),
    "clear with its own box": (
        PLACED,
        f"<li>{LINK}{WORDS}<a class=x href=/a aria-label='Mill Lane page'></a></li>",
        False,
    ),
    "no opacity": (AREA + "a::after{background:#fff;opacity:0}", ROW, False),
    "colour": (AREA + "a::after{background:#fff}", ROW, True),
    "gradient": (
        AREA + "a::after{background:linear-gradient(#fff,#fff)}",
        ROW,
        True,
    ),
    "blur": (AREA + "a::after{backdrop-filter:blur(8px)}", ROW, True),
    "inner shadow": (AREA + "a::after{box-shadow:inset 0 0 0 99px #fff}", ROW, True),
    "words in the area": (AREA + "a::after{content:'Open this home now'}", ROW, True),
    "colour on the other part": (
        AREA + "a::before{content:'';position:absolute;inset:0;background:#fff}",
        ROW,
        True,
    ),
    "painted child that takes no press": (
        AREA + ".x{position:absolute;inset:0;background:#fff;pointer-events:none}",
        f"<li><p><a href=/a>Mill Lane<span class=x></span></a></p>{WORDS}</li>",
        True,
    ),
    "painted layer below the clear one": (
        AREA + "a::after{z-index:2}.x{position:absolute;inset:0;background:#fff}",
        f"<li>{LINK}{WORDS}<div class=x></div></li>",
        True,
    ),
    "frame": (
        PLACED + ".x{border:0;width:100%;height:100%}",
        f"<li>{LINK}{WORDS}<iframe class=x title=Map srcdoc='<body bgcolor=white>'></iframe></li>",
        True,
    ),
    "link words with no box of their own": (
        PLACED + ".x{text-align:center;padding-top:40px}",
        f"<li>{LINK}{WORDS}<a class=x href=/a><span style='display:contents'>Two different words over it</span></a></li>",
        True,
    ),
    "layer that takes no press": (
        TOP + ".x{" + FLAT + "}",
        f"<li>{LINK}{WORDS}<div class=x></div></li>",
        True,
    ),
    "drawn part of the row that takes no press": (
        TOP + "li::after{content:'';" + FLAT + "}",
        ROW,
        True,
    ),
    "layer elsewhere that takes no press": (
        TOP + ".x{" + FLAT + ";position:fixed}",
        f"{ROW}<div class=x></div>",
        True,
    ),
    "clear layer that takes no press": (
        TOP + ".x{" + FLAT + ";background:none}",
        f"{ROW}<div class=x></div>",
        False,
    ),
    "outline drawn inwards": (
        PLACED + ".x{outline:60px solid #fff;outline-offset:-60px}",
        BOX,
        True,
    ),
    "border picture": (
        AREA
        + "a::after{border:40px solid transparent;border-image:linear-gradient(#fff,#fff) 1 fill}",
        ROW,
        True,
    ),
    "marker words": (
        PLACED + ".x{display:list-item;list-style:inside 'Open this home now please'}",
        BOX,
        True,
    ),
    "sheet behind a popover": (
        "[popover]{top:600px;margin:0}[popover]::backdrop{background:#fff}" + TOP,
        f"{ROW}<div popover id=p>Hi there</div>{SHOWN % 'showPopover'}",
        True,
    ),
    "wide shadow of a small part": (
        AREA
        + "a::before{content:'';display:inline-block;width:8px;height:8px;box-shadow:0 0 0 99px #fff}",
        ROW,
        True,
    ),
    "icon in the link": (AREA + "svg{width:16px;height:16px}", ICON_ROW, False),
    "icon in the link with visible overflow": (
        AREA + "svg{width:16px;height:16px;overflow:visible}",
        ICON_ROW,
        False,
    ),
    "icon that reaches the words": (
        AREA + "svg{width:16px;height:16px;overflow:visible}path{transform:scale(9)}",
        ICON_ROW,
        True,
    ),
    "dot before the link words": (
        AREA
        + "a::before{content:'';display:inline-block;width:8px;height:8px;background:#060}",
        ROW,
        False,
    ),
    "tall part before the link words": (
        AREA
        + "a::before{content:'';display:inline-block;width:8px;height:90px;margin-bottom:-60px;background:#060}",
        ROW,
        True,
    ),
    "link words over the text": (
        "a{position:absolute;left:0;right:0;bottom:16px;text-align:center}",
        ROW,
        True,
    ),
}


@pytest.mark.parametrize("case", CASES)
def test_a_layer_covers_words_only_when_it_paints(
    tmp_path: Path, site: str, browser: ModuleType, case: str
) -> None:
    css, row, refused = CASES[case]
    lines, _ = worse(tmp_path, site, browser, WHOLE, STYLE % (css, row))
    assert covered(lines) is refused, lines


def test_a_clear_layer_over_a_button_still_counts(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    css = "button{min-height:48px;min-width:96px}"
    row = f"<li>{LINK}{WORDS}<button>Save</button></li>"
    lines, _ = worse(
        tmp_path, site, browser, STYLE % (css, row), STYLE % (css + AREA, row)
    )
    assert [line for line in lines if line.startswith("Save") and "covered by" in line]


def test_a_record_without_the_new_fact_keeps_its_verdict(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    from ui_regress import worse_lines

    base = measure_page_text(tmp_path, site, browser, WHOLE, name="base")
    clear = measure_page_text(tmp_path, site, browser, STYLE % (AREA, ROW), name="head")
    old = copy.deepcopy(clear)
    view = cast(dict[str, dict[str, list[list[object]]]], old["measured"])["view"]
    view["items"] = [row[:8] for row in view["items"]]
    assert covered(worse_lines(base, old))
    assert not covered(worse_lines(base, clear))
    painted = measure_page_text(
        tmp_path,
        site,
        browser,
        STYLE % (AREA + "a::after{background:#fff}", ROW),
        name="late",
    )
    assert covered(worse_lines(clear, painted))
