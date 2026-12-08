# Captures keep the query and hash of a page, and empty boxes are not parts

Status: Ready

## Outcome + scope

`browser capture` recorded only the page path, so a Surface route with a query (`/reports?view=a`) or a hash (`/#/users`) never matched a capture, and the shared UI library rule could not pass on query or hash screens (#1061). Now the capture records the path, query and hash, with each query or hash pair whose key or value is a secret dropped first. The route matcher stays strict: a capture of `/reports` does not count for `/reports?view=a`. The cross-page same-part check paired any two empty repeated boxes in one region as one part (#1064). Now a repeated element with no text, no child element and no control is not a measured part, unless it is a control or a picture itself. Non-goals: a looser route matcher; the in-page `part-drift` rule; new secret word lists.
Journeys: N/A — no product user journey; these are agent tool commands.

## Sources + coverage

Sources: hard-eng issue #1061, read in full; hard-eng issue #1064, read in full; the task owner's brief for both, read in full
Reviewer: Pending
Deliverables: None

- #1061 problem, a Surface route with a query never matches a capture, because the capture records the path only: In scope — Two query views of one page each meet the shared library rule
- #1061 problem, a hash-routed app records `/` for every screen: In scope — Two hash routes of one page each meet the shared library rule
- #1061 suggestion, record path, query and hash: In scope — Two query views of one page each meet the shared library rule
- #1061 suggestion, do not loosen the matcher to the path part: In scope — One capture of a page with no query meets neither query route
- #1061 open point, the record must not keep a sign-in token: In scope — A secret query or hash value never reaches the record
- Brief #1061 fix 2, drop the values of keys that `ALWAYS_SECRET_WORDS` names, reuse that list, add no new one: Proposal — changed: that list has no `token`, and the brief's own near miss needs `token=x` dropped; the fix calls `env_config_values.is_secret_key`, which reads that list and also names token and API key keys, and `is_secret_value`, which names known secret value forms; the whole pair goes, so `?view=a&token=x` still meets `/reports?view=a`; no new list; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Brief #1061 fix 4, every reader of a record route passes with a query in it: In scope — Every reader of a record route passes its tests
- Brief #1061 fix 4, `look prepare` takes a page for a route with a `[name]` part: In scope — A look prepare route with a name part and a query takes its page
- Brief #1061 fix 5, `ui_flash.py` keys a visit on the page path; decide from evidence: In scope — A query view switch back to a loading state is still found
- Brief #1061 proof, the eval change adds no tool call: In scope — Logic: the capture makes the same page calls
- #1064 problem, empty repeated boxes on two routes count as one part with different padding: In scope — Empty repeated boxes with different padding on two routes are not one part
- #1064 suggestion, a filled cell keeps its key and is still compared: In scope — Filled cells with different padding on two routes still fail
- #1064 suggestion, the hook takes no extra page call: In scope — Logic: the measure script stays one pass and no slower
- Brief #1064 fix 3, the measure script stays one pass: In scope — Logic: the measure script stays one pass and no slower

## Repository context

Owners: `.hooks/browser.py` (`shoot_page`, the one eval that reads the page location after the screenshot); `.hooks/ui_measure.py` (`write_record` and its route helper, the one place a capture record gets its route); `.hooks/env_config_values.py` (`is_secret_key`, `is_secret_value`; read only); `.hooks/ui_proof.py` (`on_route`; read only, unchanged); `.hooks/ui_spacing.py` (the loop that builds `screenParts`); `.hooks/look_prepare.py` (`_parse`, the `--route ROUTE=PAGE` reader).
Same cause: the readers of a record route are `ui_proof.off_surface` and the shipped-capture check, `ui_drift.library_problem`, `look_records._recorded_routes` and `_decisions_for`, `look_records` stale copies (same route), `look_pictures.Pictures` and `look_prepare`. `ui_flash.py` keys its in-page visits on the page path; the row above decides it from a test.
Single source: secret keys and values come from `env_config_values`; the route match stays `ui_proof.on_route`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [ ] Two query views of one page each meet the shared library rule → `tests/test_ui_drift.py::test_two_views_of_one_page_each_meet_the_library_rule[query]`
- [ ] Two hash routes of one page each meet the shared library rule → `tests/test_ui_drift.py::test_two_views_of_one_page_each_meet_the_library_rule[hash]`
- [ ] One capture of a page with no query meets neither query route → `tests/test_ui_drift.py::test_one_capture_of_a_page_with_no_query_meets_neither_query_route`
- [ ] A secret query or hash value never reaches the record → `tests/test_ui_drift.py::test_a_secret_query_or_hash_value_never_reaches_the_record` and `tests/test_ui_capture_match.py::test_the_recorded_route_drops_secret_pairs_and_keeps_the_rest`
- [ ] A look prepare route with a name part and a query takes its page → `tests/test_look_prepare.py::test_look_prepare_takes_a_page_for_a_name_route_with_a_query`
- [ ] A query view switch back to a loading state is still found → `tests/test_ui_flash_guards.py::test_a_query_view_switch_back_to_a_loading_state_is_found`
- [ ] Empty repeated boxes with different padding on two routes are not one part → `tests/test_ui_drift.py::test_empty_repeated_boxes_with_different_padding_on_two_routes_pass`
- [ ] Filled cells with different padding on two routes still fail → `tests/test_ui_drift.py::test_filled_cells_and_inputs_with_different_padding_on_two_routes_fail[filled-cell]`
- [ ] Repeated inputs with different padding on two routes still fail → `tests/test_ui_drift.py::test_filled_cells_and_inputs_with_different_padding_on_two_routes_fail[input]`
- [ ] Every reader of a record route passes its tests → the test files that name `browser`, `ui_measure`, `ui_spacing`, `ui_proof`, `ui_drift`, `look_records`, `look_pictures` or `look_prepare`
- [ ] Logic: the capture makes the same page calls → N/A — counted, not a test
- [ ] Logic: the measure script stays one pass and no slower → N/A — timed, not a test

## Baseline + execution

Result: Pending
Evidence: Base develop `38e253f67`.
Execution: one builder; plan, then the failing tests, then each fix.

## Risks + recovery

A capture below a route still counts for that route, as before: a capture of `/reports?view=a` counts for `/reports`, and a capture of `/#/orders` counts for the home route `/`. A Surface that names a page and one of its own query or hash views can then pass on one capture. Old look records hold path-only routes, so a query or hash page gets a new look once. Keys that name no secret word, such as `code` or `sig`, keep their values. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; the checks change only what they record and report.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool command with no user journey; the tests measure real pages in a real browser.
Real service: N/A — no outside service.
AI calls: N/A — no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
