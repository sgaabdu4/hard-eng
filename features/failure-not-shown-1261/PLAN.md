# A failed or empty state that keeps the loading view

Status: Draft

## Outcome + scope

In `browser capture`, a state open that still shows the held page's text, with no data request pending and none started in the last 5 s, stops waiting. A failed open then records `failure-not-shown`. An empty open records `empty-not-shown` when its layout still equals the held page's layout, and is otherwise measured as the reached empty state. Neither is named under `states_not_reached`. Non-goals: the held page's own checks, the loaded capture, and the retry upper bound `RETRY_WAITS`.
Journeys: N/A — Hard Eng is a command-line gate with no screens; the change is inside `browser capture`.

## Sources + coverage

Sources: issue #1261 read in full; coordinator task message of 14 Dec 2026 (#1261 build brief) read in full; coordinator ruling of 14 Dec 2026 (choice 3, the 5 s quiet window, the 4 s retry case and the empty state) read in full; `features/loading-shell/PLAN.md` rows and declines that name #1261 read in full.
Reviewer: Pending
Deliverables: None

- #1261 a failed open that keeps the held loading view records "the failure is not shown" in place of not reached: In scope — a failed open that keeps the held text and goes quiet records `failure-not-shown`
- #1261 stop retrying, so the long wait goes: In scope — capture time of the quiet failed page and the quiet empty page drops
- Coordinator ruling: fault only when no data request is pending and none started in the last 5 s; `RETRY_WAITS` stays the upper bound: In scope — an app that retries with React Query's default backoff still reaches its error state
- Coordinator ruling: error-after-retries keeps passing, and a case with retries 4 s apart passes: In scope — an app that retries with React Query's default backoff still reaches its error state
- Coordinator ruling: an empty reply followed by a quiet page that still shows the held loading view is not accepted silently: In scope — an empty open that keeps the held layout records `empty-not-shown`
- Coordinator ruling: an empty state with the held text but no loading view is a final page, measured as reached: In scope — an empty open with the held text and a changed layout is measured
- Coordinator brief: same cause, check the empty-state path for the same wait: In scope — capture time of the quiet failed page and the quiet empty page drops
- `features/loading-shell/PLAN.md` decline, a failed open that reaches its wait step: In scope — the wait-step path judges a held failure too
- `features/loading-shell/PLAN.md` decline, an empty state whose text never changes, such as an icon-only button: In scope — an empty open with the held text and a changed layout is measured

## Repository context

Owners: `.hooks/ui_load_frames.py` owns the state opens (`state_pages`, `past_held`, `still_held`, `add_states`); `.hooks/browser.py` (`capture_page`) passes each width's held page to them; `.hooks/ui_measure.py` `FINDING_RULES` owns rule names and their owner; `.agents/skills/e2e/references/browser.md` describes the state rules. `ui_load_frames` is imported only by `.hooks/browser.py`.
Same cause: the empty open runs the same `past_held` wait. A probe of the untouched code showed a quiet empty page looked 30 times with one finished request and the held text, then was named not reached, the same as the quiet failed page; both go through the one quiet stop here. The `wait` step path (`_wait_ready`) feeds the same `past_held`, so it gets the same stop. No other state wait reads the held text.
Single source: the 5 s window is one constant, `QUIET_MS`, in `.hooks/ui_load_frames.py`, next to `RETRY_WAITS`; the two rule names live once in `FINDING_RULES` under States; the request log stays in `.hooks/ui_requests.py`, which already records each request's `start` and `end`.

## Decisions + authorization

Blockers: Reviewer: Pending — a second reader of the sources and this plan; the coordinator starts it at this plan's first commit.
Handoff: Clarification
Authority: Coordinator task message of 14 Dec 2026 (build #1261 on `fix/failure-not-shown-1261` from develop) and its ruling of 14 Dec 2026: "build 3".
Decision: 5 s is the quiet window because React Query, a common data library, retries a failed query by default 3 times, 1 s, 2 s and 4 s apart; a gap up to 4 s must not look like a quiet page.
Decision: the empty fault uses a layout signature of the held page (each drawn element's tag and offset box, which a spinning or pulsing transform does not move), so an empty page that keeps the skeleton fails and one that replaced it is measured.

## Acceptance + steps

- [ ] Regression: a failed open that keeps the held text and goes quiet records `failure-not-shown`, and an empty open with the held text and a changed layout is measured, neither named not reached (`.hooks/ui_load_frames.py`) → `tests/test_ui_load_waits_browser.py::test_a_state_that_keeps_the_held_text_is_judged_not_left_unreached`
- [ ] Logic: an empty open that keeps the held layout records `empty-not-shown` → `tests/test_ui_load_waits_browser.py::test_a_state_that_keeps_the_held_text_is_judged_not_left_unreached` (empty-keeps-the-skeleton case)
- [ ] Logic: an app that retries with React Query's default backoff still reaches its error state, and error-after-retries keeps passing → `tests/test_ui_load_waits_browser.py::test_an_app_that_retries_with_backoff_reaches_its_error_state` + `tests/test_ui_loading_browser.py::test_empty_and_error_states_pass_the_same_measure_rules`
- [ ] Logic: the wait-step path judges a held failure too → `tests/test_ui_load_waits_browser.py::test_wait_only_states_leave_no_first_visit_mark_and_judge_a_held_failure`
- [ ] Logic: the two rule names belong to the States owner → `tests/test_ui_load_waits_browser.py::test_the_held_state_faults_belong_to_the_states_owner`
- [ ] The capture time of the quiet failed page and the quiet empty page drops → N/A — a timing, not a test; two runs each side of the Regression test's cases, in Verification
- [ ] No hook loads the changed code → N/A — not a test; the import list in Verification

## Baseline + execution

Result: Passed
Evidence: Base develop `a0e6c4317`. The new and changed tests in `tests/test_ui_load_waits_browser.py` on the untouched hook code, `pytest -n 4`: 6 failed, each by `AssertionError` (the held failure and empty cases found no state finding, and `FINDING_RULES` has neither name), and 2 passed (the backoff guard and the numeric wait). A probe of the untouched retry wait: a retrying page's data request count grows at each look, while a quiet failed page and a quiet empty page keep one finished request and the held text for all 30 looks.
Execution: one builder; the plan, then the failing tests, then the fix; review through `challenge`.

## Risks + recovery

Risk: an app whose retry gap is longer than 5 s gets `failure-not-shown`. Recovery: the fault names the state; the window is one constant.
Risk: a loading view whose drawn elements change size while loading (a growing progress bar) reads as a changed layout, so its empty state is measured rather than faulted. Recovery: the measure still runs on it.

## ux_reference

N/A — no screen change; Hard Eng is a command-line gate.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the browser tests drive real captures of local test pages.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: Pending

Delivery target: PR
Delivery: Pending — required remote proof.
