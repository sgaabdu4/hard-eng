# Paired measure and drift finding names and skipped-element reporting

Status: Complete

## Outcome + scope

Finish issue #1041 (`Closes #1041`) so every remaining paired measure and drift finding names both elements, both selectors (computed only when a finding is reported), both compared values, and the tolerance or limit, and so elements skipped by the measure pass or comparison rules (such as zero-height boxes) are reported once per capture with why they were skipped, with no extra per-element work on clean shown elements. Non-goals: changing which layouts pass or fail existing alignment, spacing, or drift rules; editing `browser_states.py` or `look_facts.py` summary lines; re-implementing `near-edge`, `same-style-facts`, or `accent-colours` already shipped on `origin/develop`.
Journeys: N/A — no product user journey; this is a browser measure and drift check.

## Sources + coverage

Sources: hard-eng issue #1041, read in full
Reviewer: N/A — one small source
Deliverables: None

- Issue #1041 suggestion 1, paired alignment findings name both elements, both selectors, both values and the limit: In scope — Alignment findings (`cell-baseline`, `column-edge`, `list-header-edge`, `leading-align`, `stacked-card-edges`) name both elements, both selectors computed only on finding, both values, and the limit
- Issue #1041 suggestion 1, paired spacing findings name both elements, both selectors, both values and the limit: In scope — Spacing findings (`uneven-gap`, `part-drift`) name both elements, both selectors computed only on finding, both values, and the limit
- Issue #1041 suggestion 1, drift findings name both elements, both selectors, both values and the tolerance: In scope — Cross-screen drift findings (`drift_problem`) name both screens' elements, both selectors, both compared values, and the 1 px limit in one line
- Issue #1041 problem 3 and suggestion 2, report skipped elements (such as zero-height boxes) once per capture with why they were skipped: In scope — Skipped elements (zero-height/zero-size/1px boxes, display: contents, clipped, off-screen, and rule-skipped comparison candidates) are recorded once per capture in `measured.skipped` with short text, selector, and reason
- Issue #1041 suggestion 3, no extra work per element in the page script and time it before and after: In scope — Clean pages compute no finding selectors and page-script timing stays inside the control band

## Repository context

Owners: `.hooks/ui_alignment.py` (`cell-baseline`, `column-edge`, `list-header-edge`, `leading-align`, `stacked-card-edges`), `.hooks/ui_spacing.py` (`uneven-gap`, `part-drift`, `screenParts`), `.hooks/ui_drift.py` (`drift_problem`, `part_at`), `.hooks/ui_shape.py` (`BASE_JS`, `els`, `gist`, `selectorOf`, `skipped`), `.hooks/ui_measure.py` (minimal 1-line wiring exposing `skipped` in `measured` on line 835, keeping 1,000 lines).
Same cause: the first half of #1041 updated `near-edge`, `same-style-facts`, and `accent-colours`, leaving the remaining paired rules in `ui_alignment.py`, `ui_spacing.py`, and `ui_drift.py` without the second element, selectors, or limits, and leaving skipped-element recording deferred in `ui_shape.py` and `ui_measure.py`. Searched `.hooks/ui_alignment.py`, `.hooks/ui_spacing.py`, `.hooks/ui_drift.py`, and `.hooks/ui_shape.py` for all `report({` calls and `drift_problem` formatting; all 8 remaining paired sites and the shared `els`/rule skip paths are in scope.
Single source: `selectorOf`, `skipSelector`, `noteSkip`, `skipReason`, and `skipped` live in `.hooks/ui_shape.py` (`MEMO_JS` and `BASE_JS`) and are reused by `.hooks/ui_alignment.py` and `.hooks/ui_spacing.py`, then exposed through `measured.skipped` in `.hooks/ui_measure.py`. Cross-screen part labels live in `.hooks/ui_drift.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator brief for issue #1041 on branch `fix/ui-finding-names-1041` from `origin/develop` (`b2a40d454`).

## Acceptance + steps

- [x] Regression: paired alignment findings (`cell-baseline`, `column-edge`, `list-header-edge`, `leading-align`, `stacked-card-edges`) omitted the second element, selectors, values, or limit → `tests/test_ui_finding_names.py::test_paired_alignment_findings_name_both_elements_selectors_values_and_limit`, fixed in `.hooks/ui_alignment.py`
- [x] Regression: paired spacing findings (`uneven-gap`, `part-drift`) omitted the second element, selectors, values, or limit → `tests/test_ui_finding_names.py::test_paired_spacing_findings_name_both_elements_selectors_values_and_limit`, fixed in `.hooks/ui_spacing.py`
- [x] Regression: cross-screen drift findings (`drift_problem`) omitted the second screen's element, selectors, or 1 px limit → `tests/test_ui_finding_names.py::test_drift_problem_names_both_elements_selectors_values_and_limit`, fixed in `.hooks/ui_drift.py` and `.hooks/ui_shape.py`
- [x] Regression: skipped elements (zero-height boxes and rule-skipped comparison candidates) went unreported per capture → `tests/test_ui_finding_names.py::test_skipped_elements_are_reported_once_per_capture_with_reason`, fixed in `.hooks/ui_measure.py`
- [x] Alignment findings (`cell-baseline`, `column-edge`, `list-header-edge`, `leading-align`, `stacked-card-edges`) name both elements, both selectors computed only on finding, both values, and the limit → `tests/test_ui_finding_names.py::test_paired_alignment_findings_name_both_elements_selectors_values_and_limit` and `tests/test_ui_finding_names.py::test_clean_aligned_and_spaced_pages_compute_no_selector`
- [x] Spacing findings (`uneven-gap`, `part-drift`) name both elements, both selectors computed only on finding, both values, and the limit → `tests/test_ui_finding_names.py::test_paired_spacing_findings_name_both_elements_selectors_values_and_limit` and `tests/test_ui_finding_names.py::test_clean_aligned_and_spaced_pages_compute_no_selector`
- [x] Cross-screen drift findings (`drift_problem`) name both screens' elements, both selectors, both compared values, and the 1 px limit in one line → `tests/test_ui_finding_names.py::test_drift_problem_names_both_elements_selectors_values_and_limit` and `tests/test_ui_drift.py`
- [x] Skipped elements (zero-height/zero-size/1px boxes, display: contents, clipped, off-screen, and rule-skipped comparison candidates) are recorded once per capture in `measured.skipped` with short text, selector, and reason → `tests/test_ui_finding_names.py::test_skipped_elements_are_reported_once_per_capture_with_reason`
- [x] Clean pages compute no finding selectors and page-script timing stays inside the control band → `tests/test_ui_finding_names.py::test_clean_aligned_and_spaced_pages_compute_no_selector` plus before/after capture timing and `hook_work.py --base origin/develop` under Verification

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`b2a40d454`), `tests/test_ui_finding_names.py` and `tests/test_ui_drift.py` passed (`60 passed in 125.95s`).
Execution: One builder in this worktree, branch `fix/ui-finding-names-1041` from `origin/develop` (`b2a40d454`). Commit the Ready plan first and pass `check --base origin/develop --plan-stage Ready`; then add red-first tests before each implementation commit (paired alignment findings, paired spacing findings, cross-screen drift findings, and skipped-element reporting); keep `.hooks/ui_measure.py` at 1,000 lines (at most a 1-line `skipped` export in `measured`) and every touched file at 1,000 lines or less; verify with focused pytest, `check --base origin/develop --plan-stage Complete`, `hook_work.py --base origin/develop` on an installed project, before/after page-script timing, and `challenge --local` until clean; hold locally without pushing or opening a PR.

## Risks + recovery

Adding fields to paired findings could break tests that assert exact dicts or exact `drift_problem` strings; preserve existing finding keys (`at`, `off`, `column`, `edges`, `header`, `row`, `lead`, `top`, `above`, `left`, `right`, `axis`, `gaps`, `what`, `side`, `values`) and update exact-string assertions in `tests/test_ui_drift.py` and `tests/test_look_prepare.py`. Recording skipped elements in `BASE_JS` could add per-element work if called on shown or hidden elements; guard with `shownOf(el)` first, skip non-box tags and hidden/inert/framed/outside-modal subtrees, cap at 40 unique entries, and avoid `getAttribute("name")` unless `hasAttribute("name")` is true. Note `capture_fresh.TAKING_FILES` lists `.hooks/ui_alignment.py`, `.hooks/ui_spacing.py`, `.hooks/ui_shape.py`, and `.hooks/ui_measure.py`, so changing them invalidates stale captures as intended. Recovery: revert the commits on this branch; no stored state.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Every fix started with a failing red test commit: paired alignment (`6 failed, 1 passed` before `add265fdf`, `13 passed` after), paired spacing (`2 failed` before `2da0ca86d`, `3 passed` after), cross-screen `drift_problem` (`1 failed` before `94ad64102`, `3 passed` + `55 passed` across `test_ui_drift.py` and `test_look_prepare.py` after), and `measured.skipped` (`1 failed` before `42647f827`, `1 passed` after). Focused 10-file pytest at `42647f827` (`tests/test_ui_finding_names.py`, `tests/test_ui_drift.py`, `tests/test_ui_alignment_browser.py`, `tests/test_ui_alignment_pairs_browser.py`, `tests/test_ui_spacing_browser.py` -> `249 passed`; `tests/test_ui_shape_browser.py`, `tests/test_ui_frames_browser.py`, `tests/test_look_prepare.py`, `tests/test_look_drift_first.py`, `tests/test_browser.py` -> `76 passed`): `325 passed`, `0 failed`. Static checks: `ruff format`, `ruff check`, Semgrep (`performance.yaml` + `python.yaml` on `.hooks/ui_alignment.py`, `.hooks/ui_spacing.py`, `.hooks/ui_drift.py`, `.hooks/ui_shape.py`, `.hooks/ui_measure.py`: `0 findings`), `check --quick` (`dependencies-locked`, `format`, `lint`, `annotations`, `types` 0 diagnostics, `shipped-format`, `shipped-focused-tests`, `secrets-files`, `secrets-history`), and `check --static` (`complexity`, `duplicates`, `declarations`, `dead-code`; `security` 0 findings on all scanned files) passed; Complete check runs at the plan-complete commit. Page-script timing (3-side interleaved `origin/develop` vs `42647f827` vs control, `n=45`, 2 runs on a 603-element page in headless Chrome): Run 1 best `base=52.40ms head=50.50ms ctrl=51.40ms` (`head-base=-1.90ms`, `ctrl-base=-1.00ms`), median `55.00ms` vs `54.80ms` vs `54.90ms`; Run 2 best `base=54.50ms head=54.50ms ctrl=53.30ms` (`head-base=+0.00ms`, `ctrl-base=-1.20ms`). `hook_work.py --base origin/develop` at `42647f827` against an installed project case: `pre-push`, `session`, and `guard` all reported `counts head <= base: yes; CPU difference inside the control band: yes`; `stop` had identical counts (no verdict). File line counts: `.hooks/ui_measure.py` 1,000 lines (1 line edited, 0 added), `.hooks/ui_shape.py` 293, `.hooks/ui_alignment.py` 470, `.hooks/ui_spacing.py` 313, `.hooks/ui_drift.py` 194, `tests/test_ui_finding_names.py` 464. Changed files in `capture_fresh.TAKING_FILES`: `.hooks/ui_alignment.py`, `.hooks/ui_spacing.py`, `.hooks/ui_shape.py`, `.hooks/ui_measure.py`.
E2E: N/A — browser measure and drift check with no product user journey.
Real service: N/A — tests run against local fixture pages in headless Chrome with no outside service.
AI calls: N/A — no AI or paid-media call.
Retro: (1) Escaped bug (HE Learn): the first #1041 change only covered `near-edge`, `same-style-facts`, and `accent-colours`, leaving 8 paired measure/drift findings without second elements, selectors, or limits, and leaving skipped elements unrecorded; guarded by `tests/test_ui_finding_names.py::test_paired_alignment_findings_name_both_elements_selectors_values_and_limit`, `::test_paired_spacing_findings_name_both_elements_selectors_values_and_limit`, `::test_drift_problem_names_both_elements_selectors_values_and_limit`, `::test_skipped_elements_are_reported_once_per_capture_with_reason`, and `::test_clean_aligned_and_spaced_pages_compute_no_selector`. (2) Mechanical: `ruff` (`ISC004`) caught unparenthesized multiline strings in a dict, and `check --plan-stage Ready` caught the missing `Regression:` row and uninitialized worktree submodules before any code commit — existing gates worked as intended. (3) Initial `uneven-gap: auto margin` test fixture centred the middle box horizontally so `lineOf` did not pair it in a column; switched to a flex column with `margin-top: auto` on the third item.

Delivery target: Merge
Delivery: Pending — required remote proof.
