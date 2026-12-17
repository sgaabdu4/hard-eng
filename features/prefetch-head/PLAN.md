# A framework's link target check counts as a prefetch

Status: Draft
Hotfix: "Live users of an installed project wait on it, so it is FIRST in the queue and ships alone." — the coordinator's brief for #1476, 17 Dec
Follow-up: None — the same-cause search found no other place; the R9 wave-timing fault is a separate cause, filed as a Later row

## Outcome + scope

`fetch-waterfall` no longer counts the HEAD request that Next.js 16 sends in `output: "export"` mode to check each prefetched link target. The recorder marks that HEAD as a prefetch when it is sent, so the mark never depends on reply time. A chain of the page's own GET calls, or of HEAD calls to addresses that no link on the page names, still fails. Non-goals: the wave count of independent fast requests (R9), and any change to the two readers.
Journeys: N/A — no product user journey; this is the request log of the capture command.

## Sources + coverage

Sources: hard-eng issue #1476, read in full; closed #1030, read in full; the coordinator's brief, read in full; Next.js 16.4.6 client code, these parts each read in full: `fetchRouteOnCacheMiss` and `addSegmentPathToUrlInOutputExportMode` in `dist/client/components/segment-cache/cache.js`, `segment-cache/fetch.js`, `addBasePath` in `dist/client/add-base-path.js`, `normalizePathTrailingSlash` in `dist/client/normalize-trailing-slash.js`, `createPrefetchURL` in `dist/client/components/app-router-utils.js`, the href lines 197-198 and 344-349 of `dist/client/app-dir/link.js`, and `checkConnectivity` in `dist/client/components/offline.js`.
Reviewer: Pending — the coordinator starts the second reader; the brief says "Start no subagents".
Deliverables: None.

- #1476, "The recorder marks the framework's HEAD target check as a prefetch, in the one place that owns the prefetch signs": In scope — Regression: a framework's HEAD check of each link target added one wave per link
- #1476, "A chain of the page's own HEAD or GET calls must still fail": In scope — A chain of the page's own GET calls to link targets, of HEAD calls to other addresses, of HEAD calls with a header, or of HEAD calls to another origin still fails
- #1476, "The proof is equal results over several takes on a fast static server": In scope — Real proof on a Next.js export fixture
- #1476, "Separate fault to file: a wave count that depends on reply time": Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); brief R9: "File as a Later row, not in this fix"
- Brief R1, R2: In scope — Regression: a framework's HEAD check of each link target added one wave per link
- Brief R3, the follow-up design: Proposal — replaced by the send-time link rule under Repository context; the follow-up design cannot give a stable answer, because in a hold open the HEAD is never sent and under the failed-data open it is aborted, so no marked request ever follows; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Brief R4, R6, R7: In scope — The mark is set when the request is sent and never changes
- Brief R5, "A page's own HEAD call that no marked request follows still counts": Proposal — met for every HEAD except one with no header and no body to the exact address of a link on the page; that call is not counted, a stated limit; the brief's own design had the same gap for a HEAD that a marked request follows; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Brief R8, unit proof with no clock: In scope — The mark is set when the request is sent and never changes
- Brief R8, real proof: In scope — Real proof on a Next.js export fixture

## Repository context

Owners: `.hooks/ui_requests.py` owns `PREFETCH_SIGNS` and the page script that logs each fetch and XHR with its `prefetch` flag. `.hooks/ui_measure.py` (wave count, read once at measure time) and `.hooks/ui_load_frames.py` `TEXT_AND_REQUESTS` (live count in `still_held`) only read the flag. Neither reader changes.
Rule (R3): a fetch or XHR is a prefetch when its method is HEAD, it has no request header and no body, and its address, without the part after `#`, equals the address of an `a` or `area` link in the document when it is sent, on the page's own origin.
Why it matches Next.js: `fetchRouteOnCacheMiss` sends `fetch(new URL(pathname + search, location.origin), { method: 'HEAD' })`, with no header and no body, through `fetch.js`, which calls `window.fetch`. The pathname and search come from the `Link` href, which is also the rendered `a` href, base path included. A viewport or hover prefetch has its link in the document at send time.
Trailing slash: `Link` renders `href = addBasePath(formattedHref)` (`dist/client/app-dir/link.js:348`), and the prefetch URL is `new URL(addBasePath(href), window.location.href)` (`dist/client/components/app-router-utils.js:35`). Both pass through `normalizePathTrailingSlash` (`dist/client/normalize-trailing-slash.js:13-29`), so with or without `trailingSlash: true` the two addresses are equal. A hash-only href is left as it is on both sides, so its HEAD goes to the current address with its query, which is the link's address without the hash.
Other HEAD senders: Next.js 16.4.6's App Router has two. The export target check (`segment-cache/cache.js:1188`) is this fix. The offline check (`offline.js:126`) sends a HEAD to `location.href` with the RSC header, only after a failed request, so it still counts. A HEAD to the current page with no query is the target check of a link whose href is the current path, so the rule marks it.
R4 answers: a HEAD with no follow-up (a link to a missing page): a prefetch, so R7's dead links add nothing. A late follow-up: no effect; the HEAD is marked at send and the follow-up by its header. A redirect to another path: no effect, for the same reason. Two links to one target: Next sends one HEAD; each HEAD to a link target is marked either way.
R6: the flag is set once, in the same statement that logs the entry, and nothing writes it later. So the live count in `still_held` cannot change mid-load because of a re-mark. One result changes: a static export page whose only requests are these HEADs now counts 0 in `still_held`, so `past_held` no longer waits 8 times on it and returns `None`; it is judged at once, as a static page already is.
Limits: (1) a page's own HEAD call with no header and no body to the exact address of one of its links is not counted (Proposal row above). (2) A prefetch started from code with no link in the document, such as `router.prefetch(url)`, still counts. (3) A framework other than Next.js that sends a bare HEAD to a link target is treated the same way.
Cost: each logged request gains one string-prefix test; only a HEAD with no header reads the document's links. Hook code gains no import, file open, process or regex: `hold_script()` does the same replacements on a longer string.
Same cause: searched `.hooks` for `prefetch` and `__heRequests`: the flag is set only in `ui_requests.py` and read only by the two readers above. No earlier fix of this cause.
Single source: `PREFETCH_SIGNS` and the new link rule both live in the page script of `ui_requests.py`; the fetch and XHR entries call one helper.

## Decisions + authorization

Blockers: the second reader, which the coordinator starts (brief: "Start no subagents"); the baseline run of the caller test files on `origin/develop`, which waits on the coordinator's run permission
Handoff: Clarification
Authority: Autonomous — the coordinator's brief for #1476, rulings R1 to R9 (docs/adr/0003-the-codebase-is-the-agents-own.md).

## Acceptance + steps

- [ ] Regression: a framework's HEAD check of each link target added one wave per link; the test opens the page with a query and chains four HEADs, each followed by a marked request, as Next.js does, to the four link forms of the real log: a plain path with a query, a trailing-slash path, a hash link (the current address with its query) and the current path with no query → `tests/test_ui_request_keys.py::test_a_head_check_of_a_link_target_and_chains_of_the_pages_own_calls`, fixed in `.hooks/ui_requests.py`
- [ ] A chain of the page's own GET calls to link targets, of HEAD calls to other addresses, of HEAD calls with a header, or of HEAD calls to another origin still fails → `tests/test_ui_request_keys.py::test_a_head_check_of_a_link_target_and_chains_of_the_pages_own_calls`
- [ ] The mark is set when the request is sent and never changes: in a hold open, where no request gets a reply, each HEAD to a link target is already a prefetch and each HEAD to another address is not; so every order of reply times gives the same marks → `tests/test_ui_request_keys.py::test_a_head_to_a_link_target_is_a_prefetch_before_any_reply`
- [ ] Real proof on a Next.js export fixture: an `output: "export"`, `trailingSlash: true` app with a shared menu and footer of several links and one hash link, on a static server; first one take on unfixed develop fails with `fetch-waterfall`, then several takes on the fix give equal counts and no finding; held for the coordinator's word

## Baseline + execution

Result: Not run
Evidence: Waiting on the coordinator's word.
Execution: one builder in this worktree, branch `fix/prefetch-head-1217` from `origin/develop`; plan, then the failing test, then the fix; one test process at a time.

## Risks + recovery

A page's own HEAD calls to its own link targets are no longer counted (Limit 1). Recovery: revert the fix commit; no stored state changes.

## Later

- R9: the wave count of independent fast requests changes with reply time, so a page with fast independent requests can get a different result on each take. Needs its own issue.

## ux_reference

N/A — this change has no screen or interaction design.

## Verification

Result: Not run
Evidence: Not run.
E2E: N/A — no user journey; the browser tests above drive the real capture.
Real service: N/A — no service call.
