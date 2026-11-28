"""The page measure records, for a control, the gap to the nearest text before it in the same row and the width of that row."""

import json
from pathlib import Path
from types import ModuleType

from look_facts import reach_facts
from test_browser import plain_step, session

BUTTON = "min-height:44px;min-width:100px;font-size:16px"
PAGE = (
    "<!doctype html><html lang=en><title>Reach</title>"
    "<style>body{margin:0;font:16px sans-serif}.row{display:flex;justify-content:space-between;align-items:center}</style>"
    "<body><main>"
    "<h1>Units</h1>"
    f"<div class=row style='width:340px'><span>412 3rd Ave</span><button style='{BUTTON}'>Call tenant</button></div>"
    f"<div class=row style='width:1200px'><span>Unit 4</span><button style='{BUTTON}'>Call landlord</button></div>"
    f"<div style='width:1200px'><span>Unit 5</span> <button style='{BUTTON}'>Open unit</button></div>"
    "<table style='width:1200px'><tr><td><a href='#'>Unit 6</a></td><td style='width:900px'></td>"
    f"<td><button style='{BUTTON}'>Pay rent</button></td></tr></table>"
    f"<div class=row style='width:1200px'><button style='{BUTTON}'>Edit first</button><span>Unit 7</span></div>"
    "<div style='display:grid;grid-template-columns:1fr 120px;width:1200px'>"
    f"<div style='display:contents'><span>Unit 8</span><button style='{BUTTON}'>Reopen</button></div></div>"
    "<p style='width:1200px'>Terms apply, "
    "<a href='#' style='display:inline-block;min-height:44px;min-width:44px'>read the terms</a></p>"
    "</main></body>"
)


def test_the_measure_records_the_gap_and_row_of_a_control_and_its_text(
    tmp_path: Path, site: str, browser: ModuleType
) -> None:
    (tmp_path / "pages/reach.html").write_text(PAGE)
    name = session()
    plain_step(tmp_path, name, "set", "viewport", "1280", "900")
    plain_step(tmp_path, name, "open", f"{site}/reach.html")
    try:
        code = browser.browser_command(
            tmp_path, ["measure", "--session", name, "--name", "state"]
        )
        assert code == 0
    finally:
        plain_step(tmp_path, name, "close")
    record = json.loads((tmp_path / ".hard-eng/browser/state-1280.json").read_text())
    rows = {item["at"]: item for item in record["measured"]["reach"]}
    assert rows["Call tenant"]["row"] == 340
    assert rows["Call tenant"]["to"] == "412 3rd Ave"
    assert 150 < rows["Call tenant"]["gap"] < 250
    assert rows["Call landlord"]["row"] == 1200
    assert rows["Call landlord"]["gap"] > 1000
    assert rows["Open unit"]["gap"] < 20
    assert rows["Pay rent"]["to"] == "Unit 6"
    assert 1180 < rows["Pay rent"]["row"] <= 1200
    assert rows["Pay rent"]["gap"] > 900
    assert rows["Reopen"]["to"] == "Unit 8"
    assert rows["Reopen"]["row"] == 1200
    assert rows["Reopen"]["gap"] > 900
    assert rows["read the terms"]["gap"] < 20
    assert "Edit first" not in rows
    far = {fact.key: fact.ok for fact in reach_facts(record["measured"])}
    assert far["Call tenant"] is True
    assert far["Call landlord"] is False
    assert far["Open unit"] is True
    assert far["Pay rent"] is False
    assert far["Reopen"] is False
    assert far["read the terms"] is True
