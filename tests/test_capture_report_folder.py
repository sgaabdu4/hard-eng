"""A client report that waits for approval is never a screen change, so it never marks a capture dirty."""

from pathlib import Path

import pytest
import ui_measure
from test_capture_freshness import ui_repo

PATTERNS = ["src/**", "**/*.html"]
REPORTS = {
    "the-saved-template": "docs/client-report/template.html",
    "a-dated-report": "docs/client-report/2026-12-09/report.html",
    "a-report-picture": "docs/client-report/2026-12-09/home.png",
}
SCREENS = {
    "a-page-under-ui-paths": "src/pages/report.html",
    "an-html-file-in-another-folder": "docs/guide/template.html",
    "a-folder-that-only-looks-like-the-report-folder": "docs/client-reports/template.html",
}


@pytest.mark.parametrize("name", REPORTS.values(), ids=REPORTS)
def test_an_unapproved_report_does_not_mark_a_capture_dirty(
    tmp_path: Path, name: str
) -> None:
    root = ui_repo(tmp_path, PATTERNS)
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text("<p>report</p>\n")
    assert ui_measure.checkout_state(root)["dirty"] is False


@pytest.mark.parametrize("name", SCREENS.values(), ids=SCREENS)
def test_an_untracked_file_that_can_change_a_screen_still_marks_a_capture_dirty(
    tmp_path: Path, name: str
) -> None:
    root = ui_repo(tmp_path, PATTERNS)
    (root / name).parent.mkdir(parents=True, exist_ok=True)
    (root / name).write_text("<p>page</p>\n")
    assert ui_measure.checkout_state(root)["dirty"] is True
