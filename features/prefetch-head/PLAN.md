# A framework's link target check counts as a prefetch

Status: Ready
Hotfix: "Live users of an installed project wait on it, so it is FIRST in the queue and ships alone." — the coordinator's brief for #1476, 17 Dec
Follow-up: None — the same-cause search found no other place; the R9 wave-timing fault is a separate cause, filed as a Later row

## Outcome + scope

`fetch-waterfall` no longer counts the HEAD request that Next.js 16 sends in `output: "export"` mode to check each prefetched link target. The recorder marks that HEAD as a prefetch when it is sent, so the mark never depends on reply time. A chain of the page's own GET calls, or of HEAD calls to addresses that no link on the page names, still fails, except a bare HEAD with no query to the path of a link whose address has a query: like the framework's second HEAD, it is not counted (Limit 1). Non-goals: the wave count of independent fast requests (R9), and any change to the two readers.
Journeys: N/A — no product user journey; this is the request log of the capture command.

## Sources + coverage

Sources: hard-eng issue #1476, read in full; closed #1030, read in full; the coordinator's brief and its later messages, read in full; the second reader's round 1 list, read in full; Next.js 16.4.6 and 16.5.2 client code, these parts each read in full: `fetchRouteOnCacheMiss` and `addSegmentPathToUrlInOutputExportMode` in `dist/client/components/segment-cache/cache.js`, `segment-cache/fetch.js`, `addBasePath` in `dist/client/add-base-path.js`, `normalizePathTrailingSlash` in `dist/client/normalize-trailing-slash.js`, `createPrefetchURL` in `dist/client/components/app-router-utils.js`, the href lines 197-198 and 344-349 of `dist/client/app-dir/link.js`, `checkConnectivity` in `dist/client/components/offline.js`, `pingRoute` in `segment-cache/scheduler.js` of 16.4.6, read in full; `pingRoute` in `segment-cache/scheduler.js` of 16.5.2, read in full; `fetchRouteOnCacheMiss` in `segment-cache/cache.js` of 16.5.2, read in full.
Reviewer: a second reader started by the coordinator saw the sources and this plan at 0c5c403666 and found 12 items; all repaired here: the searchless HEAD (item 1), the authority form (2), the R6 wording and its row (3), the caller test files (4), XHR kept on the header rule (5), more slash forms (6), the cost (7), more limits (8), 16.5.2 and the R4 rows (10, 11); item 9 needed no change and item 12 the coordinator confirmed.
Deliverables: None.

- #1476, "The recorder marks the framework's HEAD target check as a prefetch, in the one place that owns the prefetch signs": In scope — Regression: a framework's HEAD check of each link target added one wave per link
- #1476, "A chain of the page's own HEAD or GET calls must still fail": In scope — A chain of the page's own GET calls to link targets, of HEAD calls to other addresses, of HEAD calls with a header
- #1476, "The proof is equal results over several takes on a fast static server": In scope — Real proof on a Next.js export fixture
- #1476, "Separate fault to file: a wave count that depends on reply time": Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); brief R9: "File as a Later row, not in this fix"
- Brief R1, R2: In scope — Regression: a framework's HEAD check of each link target added one wave per link
- Brief R3, the follow-up design: Proposal — replaced by the send-time link rule under Repository context; the follow-up design cannot give a stable answer, because in a hold open the HEAD is never sent and under the failed-data open it is aborted, so no marked request ever follows; yes — client (coordinator), the coordinator's rulings on plan 66f03bfc5a and on the second reader's round 1, under docs/adr/0003-the-codebase-is-the-agents-own.md
- Brief R4, R6, R7: In scope — The mark is set when the request is sent and never changes
- Coordinator ruling on item 1, "a bare HEAD with no query is also a prefetch when its origin plus path equals the origin plus path of a link in the document whose address HAS a query string": In scope — Regression: the framework's second HEAD, to the path of a link whose address has a query, added a wave
- Coordinator ruling on item 3, "a static page whose only requests are link HEADs is judged in the error state and is not in `states_not_reached`": In scope — A static page whose only requests are link HEADs is judged in its error and empty states
- Coordinator ruling on item 5, "XHR stays on the header-only rule": In scope — A chain of the page's own GET calls to link targets
- Brief R5, "A page's own HEAD call that no marked request follows still counts": Proposal — met for every HEAD except one with no header and no body to the exact address of a link on the page, or with no query to the path of a link whose address has a query; that call is not counted, a stated limit; the brief's own design had the same gap for a HEAD that a marked request follows; yes — client (coordinator), the coordinator's rulings on plan 66f03bfc5a and on the second reader's round 1, under docs/adr/0003-the-codebase-is-the-agents-own.md
- Brief R8, unit proof with no clock: In scope — The mark is set when the request is sent and never changes
- Brief R8, real proof: In scope — Real proof on a Next.js export fixture

## Repository context

Owners: `.hooks/ui_requests.py` owns `PREFETCH_SIGNS` and the page script that logs each fetch and XHR with its `prefetch` flag. `.hooks/ui_measure.py` (wave count, read once at measure time) and `.hooks/ui_load_frames.py` `TEXT_AND_REQUESTS` (live count in `still_held`) only read the flag. Neither reader changes.
Rule (R3): a `fetch` with method HEAD, no request header and no body, to the page's own origin, is a prefetch when, as it is sent, its address without the part after `#` equals that of an `a` or `area` link in the document, or it has no query and its origin plus path equals that of a link whose address has a query. XHR keeps the header-only rule, because Next.js sends this HEAD only through `fetch`.
Why it matches Next.js: `fetchRouteOnCacheMiss` sends `fetch(new URL(pathname + search, location.origin), { method: 'HEAD' })`, with no header and no body, through `fetch.js`, which calls `window.fetch`. The pathname and search come from the `Link` href, which is also the rendered `a` href, base path included. A viewport or hover prefetch has its link in the document at send time.
Trailing slash: `Link` renders `href = addBasePath(formattedHref)` (`dist/client/app-dir/link.js:348`), and the prefetch URL is `new URL(addBasePath(href), window.location.href)` (`dist/client/components/app-router-utils.js:35`). Both pass through `normalizePathTrailingSlash` (`dist/client/normalize-trailing-slash.js:13-29`), so with or without `trailingSlash: true` the two addresses are equal. A hash-only href is left as it is on both sides, so its HEAD goes to the current address with its query, which is the link's address without the hash.
Second HEAD: when a link's address has a query, `pingRoute` (`scheduler.js:409-433` in 16.4.6, `405-429` in 16.5.2) also runs `fetchRouteOnCacheMiss` for `new URL(key.pathname, location.origin)`, the same path with no query, at background priority. That sends a second bare HEAD that no link needs to name. It is the HEAD to the current page with no query in the installed project's log: the target check of a hash link, whose address is the current address with its query.
Other HEAD senders: the offline check (`offline.js:126`) sends a HEAD to `location.href` with the RSC header, only after a failed request, so it still counts.
R4 answers: a HEAD with no follow-up (a link to a missing page): a prefetch, so R7's dead links add nothing. A late follow-up, a redirect to another path and two links to one target all follow from the send-time mark: the HEAD's mark is fixed before any reply and never read again, and the follow-up carries its own header. The hold-open row proves the mark is set at send: there no request gets a reply.
R6: the flag is set once, in the same statement that logs the entry, and nothing writes it later. So the live count in `still_held` cannot change mid-load because of a re-mark. One result changes: before this fix, a static export page whose only requests were these HEADs counted them in `still_held`, so `past_held` waited 8 s at each width and state, returned `None`, and the state went into `states_not_reached`. Now the count is 0, so `past_held` returns at once and the error and empty states are judged, and can show state findings. A GET still counts, so no loading view is taken as final; the one exception is a page whose only data request is a bare HEAD to one of its own link addresses (Limit 1).
Limits: (1) a page's own HEAD call with no header and no body is not counted when it goes to the exact address of one of its links, or has no query and goes to the path of a link whose address has a query, such as a bare HEAD to `/rows.json` beside a link `/rows.json?bed=north` (Proposal row above). A HEAD reply has no body, so no data chain hides behind it. (2) These prefetch HEADs still count: one started from code with no link in the document, such as `router.prefetch(url)`; a `<Form>` prefetch, whose `action` is not in `document.links`; a link inside a shadow root; and a relative link on a page with a `<base>` element, where `a.href` uses the base address but `createPrefetchURL` uses `window.location.href`. (3) A framework other than Next.js that sends a bare HEAD to a link target is treated the same way.
Cost: each logged fetch gains one string-prefix test. A bare HEAD builds one set of link addresses, kept until the next microtask checkpoint and reused by every bare HEAD sent before it, so the framework's HEADs of one scheduler pass read each link once; then each HEAD is one set lookup. Hook code gains no import, file open, process or regex: `hold_script()` does the same replacements on a longer string.
Same cause: searched `.hooks` for `prefetch` and `__heRequests`: the flag is set only in `ui_requests.py` and read only by the two readers above. No earlier fix of this cause. Plan check repeats: two Stop failures came from plan rows whose quoted acceptance words or source names no longer matched after edits; every row was rechecked against its acceptance line and every source part named as read in full.
Single source: `PREFETCH_SIGNS` and the new link rule both live in the page script of `ui_requests.py`.
Caller tests: `tests/test_ui_request_keys.py`, `tests/test_ui_audit_guards.py`, `tests/test_ui_flash_guards.py`, `tests/test_ui_gap_and_init_script.py`, `tests/test_ui_loading_browser.py` and `tests/test_ui_load_waits_browser.py` read the changed code (helper `tests/ui_capture.py`).

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief for #1476, rulings R1 to R9, its acceptance of this plan and its baseline ruling of 17 Dec (choice 1, the branch point's passed CI), under docs/adr/0003-the-codebase-is-the-agents-own.md.

## Acceptance + steps

- [x] Regression: a framework's HEAD check of each link target added one wave per link; the test opens the page with a query and chains, as Next.js does, one bare HEAD per link, each followed by a marked request, over these link forms: a file path with a query, a slash path, a slash path with a query, another slash path with a query, a file path with a query and a hash link (the current address with its query) → `tests/test_ui_request_keys.py::test_a_head_check_of_a_link_target_and_chains_of_the_pages_own_calls`, fixed in `.hooks/ui_requests.py`
- [x] Regression: the framework's second HEAD, to the path of a link whose address has a query, added a wave; in the test no link names those bare paths, so only the rule for a link with a query can mark them → `tests/test_ui_request_keys.py::test_a_head_check_of_a_link_target_and_chains_of_the_pages_own_calls`, fixed in `.hooks/ui_requests.py`
- [x] A chain of the page's own GET calls to link targets, of HEAD calls to other addresses, of HEAD calls with a header, of bare XHR HEAD calls to link targets, or of HEAD calls to another origin still fails → `tests/test_ui_request_keys.py::test_a_head_check_of_a_link_target_and_chains_of_the_pages_own_calls`
- [x] The mark is set when the request is sent and never changes: in a hold open, where no request gets a reply, each HEAD to a link target is already a prefetch and each HEAD to another address is not; so every order of reply times gives the same marks → `tests/test_ui_request_keys.py::test_a_head_to_a_link_target_is_a_prefetch_before_any_reply`
- [x] A static page whose only requests are link HEADs is judged in its error and empty states, and neither is in `states_not_reached` → `tests/test_ui_load_waits_browser.py::test_a_static_page_whose_only_requests_are_link_checks_is_judged_in_every_state`, fixed in `.hooks/ui_requests.py`
- [ ] Real proof on a Next.js export fixture: an `output: "export"`, `trailingSlash: true` app with a shared menu and footer of several links, one hash link and one link with a query, opened at an address with a query, on a static server; first one take on unfixed develop fails with `fetch-waterfall`, then several takes on the fix give equal counts and no finding; held for the coordinator's word → N/A — reason: a manual proof on a built Next.js app, not a repository test; its takes go under Verification

## Baseline + execution

Result: Passed
Evidence: The branch point d5d898f6e57f8101f7c2bc565879faeb114088c8, the tip of origin/develop, passed CI: Hard Eng run https://github.com/sgaabdu4/hard-eng/actions/runs/50060296978 ("Commit 0e9fb77e148af0c695e1ede048c638c2e9781896 passed the required checks and covers this change; not repeating them."), whose full suite ran in https://github.com/sgaabdu4/hard-eng/actions/runs/50058573601: every gate passed and every test shard reported only passes, no skips. `check --plan-stage Draft` reuses the branch point's passed CI for unchanged packages, so no local baseline run was needed. Red runs, on the base code plus only the test commits: 1b35354936 gave 2 failed, 4 passed (the framework row and the hold test failed); 0c3c39a411 gave 4 failed, 6 passed (the searchless row, the XHR row, the hold test and the state test failed), each for the reason the row names.
Execution: one builder in this worktree, branch `fix/prefetch-head-1217` from `origin/develop`; plan, then the failing test, then the fix; one test process at a time.

## Risks + recovery

A page's own bare HEAD calls to its own link targets, and to the path with no query of a link that has a query, are no longer counted (Limit 1). Recovery: revert the fix commit; no stored state changes.

## Later

- R9: the wave count of independent fast requests changes with reply time, so a page with fast independent requests can get a different result on each take. Needs its own issue.

## ux_reference

N/A — this change has no screen or interaction design.

## Verification

Result: Pending
Evidence: On head 30081eb6c1, each run alone under `taskpolicy -b`, its own `--basetemp`, one process at a time: the new rows (the 8 link-check rows, the hold test, the state test) 10 passed after failing on the base code for the right reasons; `tests/test_ui_request_keys.py` 18 passed, 196 s; `tests/test_ui_flash_guards.py` 31 passed, 275 s; `tests/test_ui_gap_and_init_script.py` 7 passed, 178 s; `tests/test_ui_loading_browser.py` 43 passed, 739 s; `tests/test_ui_load_waits_browser.py` 4 passed, 103 s; `tests/test_ui_audit_guards.py` 84 passed, 485 s. Two earlier failures are not proven to have a cause, because the run stopped before pytest's summary: `test_each_runtime_audit_guard_finds_one_fault[wrapped-block-label-button]` in a take that ran beside a gate run and another project's capture, and `test_page_before_its_code_shows_the_frame[header-from-code]` in a take that hit the 900 s alarm at 30 of 43 tests; each case then passed three times alone and once in its whole-file run, and the second sends no HEAD and holds no link, so the rule cannot reach it. `pyrefly check` on the three changed Python files: 0 errors. Pending: `hook_work.py --base origin/develop` and the real Next.js proof, both held for the coordinator.
E2E: N/A — no user journey; the browser tests above drive the real capture.
Real service: N/A — no service call.
