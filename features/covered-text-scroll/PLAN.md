# Text under a bottom bar

Status: Complete

## Outcome + scope

Report text under a fixed or sticky bottom bar when scrolling cannot clear it. Use the same result for the comparison with the base capture.
Journeys: N/A — the change is to existing command results.

## Sources + coverage

Sources: [Issue #1345](https://github.com/sgaabdu4/hard-eng/issues/1345), read in full.
Reviewer: N/A — one short issue.
Deliverables: None

- Page measurement: In scope — Omit a bottom-bar cover that scrolling clears.
- Last band: In scope — Report a bottom-bar cover that scrolling cannot clear.
- Top bar: In scope — Report a fixed top bar covering the first text.
- Base comparison: In scope — Pass when extra rows move visible text beneath a bottom bar that scrolling clears.

## Repository context

Owners: [ui_view.py](../../.hooks/ui_view.py) records covers. [ui_regress.py](../../.hooks/ui_regress.py) compares the records.
Same cause: #1184 added centre hits for comparison. #1188 reused them for covered text and required a painted layer. Both treated a hit in the current view as a cover without checking the available scroll. Searched the other hit tests in ui_fold.py and ui_drag_probe.py. They need the hit at the current position to decide whether a tap or drag can land.
Single source: ui_view.py owns cover detection. Searched ui_regress.py and ui_shape.py. Both use the view script's result.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous, within the issue implementation brief and its local branch and verification steps.

## Acceptance + steps

- [x] Regression: Omit a bottom-bar cover that scrolling clears. Use `tests/test_ui_view_browser.py::test_scrolling_can_clear_text_under_a_bottom_bar` and fix `.hooks/ui_view.py`.
- [x] Report a bottom-bar cover that scrolling cannot clear. Use `tests/test_ui_view_browser.py::test_bottom_bar_still_covers_text_in_the_last_band`.
- [x] Report a fixed top bar covering the first text. Use `tests/test_ui_view_browser.py::test_top_bar_still_covers_the_first_text`.
- [x] Regression: Pass when extra rows move visible text beneath a bottom bar that scrolling clears. Use `tests/test_ui_view_browser.py::test_rows_moved_under_a_scroll_clearable_bottom_bar_pass` and fix `.hooks/ui_view.py`.
- [x] Report a cover when an inner scroll box cannot move the text. Use `tests/test_ui_view_browser.py::test_inner_bottom_bar_still_covers_text_anchored_outside_the_scroll_box`.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --plan-stage Draft --base origin/develop` passed. `uv run --locked pytest -q tests/test_ui_view_browser.py tests/test_ui_faults_browser.py tests/test_ui_regress.py` passed 110 tests on origin/develop.
Execution: One builder. Reproduce with the existing browser test runner before editing the shared view script. Review through challenge.

## Risks + recovery

The check examines covers hit in the measured view. An inner sticky bar uses the scroll box if it moves the text. Fixed bars with a local containing block keep the existing result.

## ux_reference

N/A — the existing pages and controls stay the same.

## Verification

Result: Passed
Evidence: Four real-browser cases failed on the original code and passed with the fix. The top bar and last-band cases passed both times. A further case failed before the inner-box fix and passed after it. The five affected test files passed 196 tests, including the existing cover cases. The static Ready check and hot-path check passed.
E2E: N/A — the existing real-browser command tests exercise the changed measurement and comparison contract.
Real service: N/A — the browser fixtures are served locally and no outside app service is called.
AI calls: N/A — the measurement and comparison are deterministic.
Retro: The original browser cases missed transient covers. `tests/test_ui_view_browser.py` now checks fixed, sticky and nested sticky bars and compares captures with an added row. Its inner-box case checks that scrolling moves the text. The plan and format checks caught field and test formatting, including the required delivery target.

Delivery target: PR
Delivery: Pending — push and CI proof belong to the PR handoff.
