"""A label that holds an email never reaches a record: not in a duplicate-buttons finding, not in a reach fact."""

from pathlib import Path
from types import ModuleType

import pytest
from test_ui_button_links import BORDERED, LINK, bar, button, link, record_text, visit
from ui_capture import WIDTHS

EMAIL = "ada@example.test"
CHIP = f"{LINK};height:44px;min-width:44px;{BORDERED}"


@pytest.mark.parametrize(
    "body",
    [
        bar(link(EMAIL, CHIP), link(EMAIL, CHIP), button("Save")),
        bar(button(EMAIL), button(EMAIL)),
    ],
    ids=["links", "buttons"],
)
def test_a_duplicate_label_that_holds_an_email_is_masked_in_the_record(
    tmp_path: Path, site: str, browser: ModuleType, body: str
) -> None:
    found = visit(tmp_path, site, browser, body)
    for width in WIDTHS:
        assert found[width]["duplicate-buttons"] == 1
        assert "example.test" not in record_text(tmp_path, width)
