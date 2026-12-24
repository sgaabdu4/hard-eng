"""`touching-blocks` on table sections and form fields: a finding only where drawn ink meets."""

from pathlib import Path
from types import ModuleType

import pytest
from test_browser import site
from test_ui_faults_browser import TOUCH_CSS, hits
from ui_touching_rows import PLAIN, ROWS

__all__ = ["site"]


@pytest.mark.parametrize("case", ROWS)
def test_table_sections_and_undrawn_fields_touch_only_where_ink_meets(
    tmp_path: Path, site: str, browser: ModuleType, case: str
) -> None:
    body, css, count = ROWS[case]
    style = TOUCH_CSS + PLAIN + css
    assert len(hits(tmp_path, site, browser, "touching-blocks", body, style)) == count
