"""The page measure records each critique tell that computed styles show, and none on a page of near misses."""

import json
from pathlib import Path
from types import ModuleType

from test_look_reach_browser import measured_page

CARD = "border:1px solid #ddd;padding:16px"
TOLD = (
    "<!doctype html><html lang=en><title>Told</title>"
    "<style>body{margin:0;font:16px Inter,sans-serif}</style><body><main>"
    "<section style='background:linear-gradient(135deg,#6d28d9,#a855f7);padding:40px'>"
    "<h1 style='font:600 40px Georgia,serif'>Ship parcels <em>faster</em></h1>"
    "<button style='min-height:44px;box-shadow:0 0 24px rgba(168,85,247,.8)'>Start free</button></section>"
    "<div style='display:grid;grid-template-columns:repeat(4,1fr);gap:16px;width:1000px'>"
    + f"<div style='{CARD}'>12k</div>" * 4
    + "</div></main></body>"
)
NEAR = (
    "<!doctype html><html lang=en><title>Near</title>"
    "<style>body{margin:0;font:16px system-ui,sans-serif}</style><body><main>"
    "<section style='background:linear-gradient(135deg,#0b57d0,#4f8ef7);padding:40px'>"
    "<h1 style='font:600 40px Georgia,serif'>Ship parcels faster</h1>"
    "<h2 style='font:600 24px system-ui'>Every <em>parcel</em></h2>"
    "<button style='min-height:44px;box-shadow:0 1px 2px rgba(0,0,0,.2)'>Start free</button></section>"
    "<div style='display:grid;grid-template-columns:repeat(2,1fr);gap:16px;width:1000px'>"
    + f"<div style='{CARD}'>12k</div>" * 4
    + "</div><div style='display:flex;gap:16px'>"
    + f"<div style='{CARD};flex:1'>3 s</div>" * 3
    + "</div></main></body>"
)


def tells(tmp_path: Path, site: str, browser: ModuleType, html: str) -> set[str]:
    record = json.loads(measured_page(tmp_path, site, browser, "tells", html))
    return {item["tell"] for item in record["measured"]["tells"]}


def test_the_measure_records_each_tell_and_none_on_near_misses(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    assert tells(tmp_path, site, browser, TOLD) == {
        "named-font",
        "purple-gradient",
        "button-glow",
        "italic-serif-headline",
        "four-card-row",
    }
    assert tells(tmp_path, site, browser, NEAR) == set()
