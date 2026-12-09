"""A finding names an element by its first 30 characters, cut by code point so it never splits a surrogate pair."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from ui_capture import capture

ITALIC = "\U0001d44e" * 31
EMOJI_AT_THE_CUT = "a" * 29 + "\U0001f600" + "tail"
EMOJI_BEFORE_THE_CUT = "\U0001f600" + "a" * 40
ASCII = "plain ascii text that is long enough to be cut at thirty"
TEXTS = {
    "math-italic-letters-only": (ITALIC, ITALIC[:30]),
    "an-emoji-at-the-cut": (EMOJI_AT_THE_CUT, "a" * 29 + "\U0001f600"),
    "an-emoji-before-the-cut": (EMOJI_BEFORE_THE_CUT, EMOJI_BEFORE_THE_CUT[:30]),
    "plain-ascii-keeps-the-same-cut": (ASCII, ASCII[:30]),
}


@pytest.mark.parametrize(("text", "cut"), TEXTS.values(), ids=TEXTS)
def test_a_finding_cuts_the_element_name_by_code_point(
    tmp_path: Path, site: str, browser: ModuleType, text: str, cut: str
) -> None:
    (tmp_path / "pages/cut.html").write_text(
        "<!doctype html><html lang=en><meta charset=utf-8><title>Cut</title>"
        f"<body style='margin:0'><p style='font-size:8px'>{text}</p></body>",
        encoding="utf-8",
    )
    capture(browser, tmp_path, site, "cut")
    record = json.loads(
        (tmp_path / ".hard-eng/browser/cut-1280.json").read_text(encoding="utf-8")
    )
    names = [item["at"] for item in record["findings"] if item["rule"] == "text-size"]
    assert names == [cut]
