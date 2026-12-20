# Sign-in refuses a saved state that holds nothing to restore

Status: Complete

## Outcome + scope

`browser signin` exits 1 with its did-not-complete message, and publishes no state, when the state it would save holds no cookie, no storage and no IndexedDB copy; the message says in one sentence that the app saved nothing that a later run can restore. An encrypted state gets the same check before it is published: the tool reads the saved file back for cookies and storage, and the open page gives its IndexedDB record count; a plain state gets no added tool call. Not in scope: a state that holds something unrelated to the sign-in; and moving the delete of the earlier state, which stays at the start.
Journeys: N/A — `browser signin` is a command-line step; no app screen changes, and the refusal message gains one sentence.

## Sources + coverage

Sources: [#1576](https://github.com/sgaabdu4/hard-eng/issues/1576) read in full; the coordinator's decision message, its correction and its encrypted-state decision in this session read in full.
Reviewer: A second reader (opus, given only the two sources and the plan) found 10 points. Accepted: the review line says why one review meets both asks (2); #1579 is named with its pull request (3); the red test row says how its timer differs from the issue's and why (4); the earlier-file row names the plain and the encrypted file (5); the risk says the count covers only this Mac and that the project fixes its sign-in (6); the gap of an unrelated saved item is a risk (7); the hook row says not slower (8); the count row points at the pull request text (9); the journeys line names the new sentence (10). Asked: the encrypted state limit (1) went to the coordinator in this session; the answer is recorded under Decisions. The encrypted rows came after that reading; the branch review covers them.
Deliverables: None.

- The timer reproduction of #1576 (end 4): In scope — Regression: A sign-in whose page after login waits on a timer before it writes its sign-in exits 1 and publishes no state, for a cookie app and an IndexedDB app
- Refusal of a state that holds nothing (end 1): In scope — A sign-in whose saved state holds no cookie, no storage and no IndexedDB copy exits 1 with the did-not-complete message, and no state file exists for the role, plain or encrypted
- The refusal sentence (end 2): In scope — The refusal message says in one sentence that the app saved nothing that a later run can restore
- The four named cases with a fixture that saves something (end 3): In scope — Each of the four named cases, with a fixture that saves something, keeps today's result, the cannot-tell warning included
- The empty form of each named case (end 3): In scope — The empty form of each of the four named cases exits 1
- An earlier state file and a refused sign-in (corrected end 1): In scope — An earlier state file exists, the new sign-in saves nothing, the command exits 1 and the earlier file is gone
- The delete of the earlier state at the start (correction): In scope — The delete of the earlier state at the start of signin stays where it is
- Count of empty saved states before the build: In scope — The count of empty saved states on this Mac goes in the pull request text as numbers only
- Hook timing if a hook path changes: In scope — Hook timing of the stop, pre-push, session and guard hooks is not slower
- An encrypted state with nothing (encrypted ends 2 and 5): In scope — Regression: An encrypted state with no cookie, no storage and no IndexedDB record exits 1 and leaves no state file
- An encrypted state with one item (encrypted end 5): In scope — An encrypted state with one cookie, one storage entry or one IndexedDB record exits 0 and keeps its encrypted file
- An encrypted read that fails (encrypted end 3): In scope — When the encrypted state or the IndexedDB count cannot be read, the command keeps today's result and prints one line that the encrypted state was not checked for content
- No values in the output (encrypted end 4): In scope — No cookie value, storage value or key is printed; counts only
- A plain state (encrypted ends 1 and 5): In scope — A plain state runs no added tool call
- Added calls in the pull request text (encrypted decision): In scope — The pull request text gives the number of added calls on the encrypted path

## Repository context

Owners: `.hooks/browser_signin.py` (`signin`, `save_page_state`, `verify_page_state`, `holds_nothing`, `encrypted_holds_nothing`, `COUNT_JS`); `.hooks/browser_indexed_db.py` (`_state_json`, `COPY_KEY`); `tests/test_browser_signin.py` and `tests/test_browser_indexed_db.py` (the four named cases); `tests/test_browser_signin_transit.py` (`SETTLE_STARTS`, the settle-timed hold).
Same cause: #1558 made the settle step see IndexedDB work in flight (helped for that case); it cannot see a plain timer, so a page that waits before it writes still gives an empty state. Other places: searched `.hooks/` for state saves; only `save_page_state` in `signin` saves a sign-in state, so one check after the save covers every path.
Single source: The rule for "holds nothing" lives in one function in `.hooks/browser_signin.py`, `holds_nothing`, which checks the copy key `COPY_KEY` from `.hooks/browser_indexed_db.py`; the plain path gives it the file through `_state_json`, and the encrypted path gives it the state that `agent-browser state show --json` reads back. The IndexedDB count script reuses the open-and-abort pattern and `REQUEST_JS` of `CHECK_JS`. The settle-timed hold of the new test reuses `SETTLE_STARTS` from `tests/test_browser_signin_transit.py`. Searched `.hooks/` and `tests/` for other emptiness checks of a saved state: none.

## Decisions + authorization

Blockers: None.
Authority: Autonomous — the coordinator's message in this session: "Decision on #1576 (Hard Eng design is the coordinator's call): option 1, refuse." and its correction: "Corrected end 1". Encrypted states, the coordinator's later decision: "Encrypted state: before the save, read from the live session the same three facts the plain check reads from the file: cookies, storage and IndexedDB records. Refuse (exit 1, no state left, same message) only when all three are empty." Route change, told to the coordinator in this session with the ends unchanged: the live `cookies get` returns only the current page's cookies (a cookie for another path: 1 in the saved file, 0 live), so cookies and storage come from the saved encrypted file through `state show --json`, which decrypts with the key the tool already has. Both reads run after `state save` writes to the temporary folder, while the sign-in session is open, and before the state is published.

## Acceptance + steps

- [x] Regression: A sign-in whose page after login waits on a timer before it writes its sign-in exits 1 and publishes no state, for a cookie app and an IndexedDB app → `tests/test_browser_signin_empty.py::test_signin_refuses_a_sign_in_that_waits_on_a_timer` fails on develop (exit 0 with a 36-byte state) and passes after the change to `.hooks/browser_signin.py`. The test page uses the issue's `setTimeout` with the usual write, but starts the timer when the settle step starts and runs it 6 s, not 1.5 s from page load: a timer from page load races the start of the settle step, as #1558 showed (11 of 40 runs).
- [x] A sign-in whose saved state holds no cookie, no storage and no IndexedDB copy exits 1 with the did-not-complete message, and no state file exists for the role, plain or encrypted → `tests/test_browser_signin_empty.py::test_signin_refuses_each_named_case_that_saves_nothing`.
- [x] The refusal message says in one sentence that the app saved nothing that a later run can restore → `tests/test_browser_signin_empty.py::test_signin_refuses_each_named_case_that_saves_nothing` and `tests/test_browser_signin_empty.py::test_signin_refuses_a_sign_in_that_waits_on_a_timer`.
- [x] Each of the four named cases, with a fixture that saves something, keeps today's result, the cannot-tell warning included → `tests/test_browser_signin.py::test_signin_waits_and_distinguishes_the_login_result` (same-url and wrong), `tests/test_browser_signin.py::test_signin_uses_only_the_landing_path_and_replaces_state` and `tests/test_browser_indexed_db.py::test_signin_names_the_http_error_and_role_url` pass with their new fixtures.
- [x] The empty form of each of the four named cases exits 1 → `tests/test_browser_signin_empty.py::test_signin_refuses_each_named_case_that_saves_nothing`.
- [x] An earlier state file exists, the new sign-in saves nothing, the command exits 1 and the earlier file is gone → `tests/test_browser_signin_empty.py::test_a_refused_sign_in_leaves_no_earlier_state` (an earlier plain file and an earlier encrypted file; both are gone).
- [x] The delete of the earlier state at the start of signin stays where it is → N/A — read in the whole branch diff.
- [x] The count of empty saved states on this Mac goes in the pull request text as numbers only → N/A — a text step: the pull request text holds 45 files, 2 installed project checkouts with a state, 0 empty, with no folder names, read before it opens.
- [x] Hook timing of the stop, pre-push, session and guard hooks is not slower → N/A — a timing, not a test: `hook_work.py --base origin/develop` on the standard case and an installed project must give counts head <= base for each hook with a verdict; the result is in Verification.
- [x] Regression: An encrypted state with no cookie, no storage and no IndexedDB record exits 1 and leaves no state file → `tests/test_browser_signin_empty.py::test_an_encrypted_state_that_holds_nothing_is_refused` fails on develop (exit 0) and passes after the change to `.hooks/browser_signin.py`.
- [x] An encrypted state with one cookie, one storage entry or one IndexedDB record exits 0 and keeps its encrypted file → `tests/test_browser_signin_empty.py::test_an_encrypted_state_with_one_item_is_kept` (a cookie, a cookie for another path, a localStorage entry and an IndexedDB record).
- [x] When the encrypted state or the IndexedDB count cannot be read, the command keeps today's result and prints one line that the encrypted state was not checked for content → `tests/test_browser_signin_empty.py::test_an_encrypted_state_that_cannot_be_read_keeps_todays_result` (the read of the state fails, or the count fails).
- [x] No cookie value, storage value or key is printed; counts only → `tests/test_browser_signin_empty.py::test_an_encrypted_state_with_one_item_is_kept` (the cookie value, the storage value, the IndexedDB token and the encryption key are not in the output).
- [x] A plain state runs no added tool call → `tests/test_browser_signin_empty.py::test_a_plain_state_adds_no_tool_call` (neither `state show` nor the count script runs).
- [x] The pull request text gives the number of added calls on the encrypted path → N/A — a text step: the pull request text says at most 2 added calls, `state show` each time and the count script only when the file holds no cookie and no storage, read before it opens.

## Baseline + execution

Result: Passed
Evidence: develop `2d71740f23` push CI passed (Hard Eng and Canary).
Execution: One builder (this session), on branch `fix/signin-refuse-empty-1576` from develop `2d71740f23`, after the #1579 branch (its pull request #1581), which changes different files; #1581 merged as develop `5f606dcf06` during this build, and this branch was rebased onto it before the review. Order: the plan rows, the failing tests (plain and encrypted), the fix with the new fixtures of the four cases and the encrypted check. Checks: the focused sign-in test files; static and quick gates through `check --base origin/develop`; the rest in the CI shards. Review: plain `challenge`, run by a new Codex session on gpt-6.3-astra; gpt-6.3-astra is the Codex `reasoning` model in `.agents/models.json`, so that one review is also the new Codex review. Then `pr-text` must PASS before the pull request opens; it says Refs #1576, not Closes, and the coordinator's release repeats the Closes lines. Ship: rebase merge, then the delivered stage; cleanup from a scratch checkout at the new develop tip. When delivered, the coordinator gets the new develop commit and the issue numbers.

## Risks + recovery

- A project whose sign-in saves nothing today now fails at its next sign-in, as the decision intends. The count covers only this Mac: no installed project checkout here has an empty state; other machines and CI were not counted. Recovery: the project fixes its sign-in; revert the fix commit only if the refusal itself is wrong.
- A page that saves something unrelated to the sign-in, such as one other cookie, before its timer still exits 0 with a state that restores no sign-in.
- An encrypted state with only IndexedDB records exits 0, as the coordinator's end says, but its IndexedDB copy is still skipped, so a later run may restore no sign-in from it.
- A later agent-browser that changes the `state show --json` reply makes the encrypted read fail. The command then keeps today's result and prints its one line, so nothing is refused by mistake. Recovery: match the new reply shape.

## ux_reference

N/A — no screen changes; `browser signin` is a command-line step.

## Verification

Result: Passed
Evidence: Red first: on develop `2d71740f23` code, the new test file failed 11 of 15 cases. The timer cases (cookie and IndexedDB), the four empty named cases, the earlier-state case and the encrypted empty case each exited 0. The plain call test and the two unreadable cases failed, as the count script and the limit line did not exist. The four encrypted cases with one item passed, as they exit 0 today. After the fix: 15 passed. The four sign-in test files (`tests/test_browser_signin_empty.py`, `tests/test_browser_signin.py`, `tests/test_browser_indexed_db.py`, `tests/test_browser_signin_transit.py`), six workers: 119 passed. After the type fix and the rebase onto `5f606dcf06`: the empty-state file and the three encrypted tests in `tests/test_browser_indexed_db.py`, 36 passed. The CI replay list at the base holds only the two Regression tests, both red at the parent of the fix commit. Route probe, plain and encrypted sign-ins, counts only: a cookie for another path was 1 in the saved file and 0 in the live `cookies get`; `state show --json` gave the saved file's cookies and storage in all four encrypted cases. Semgrep performance and Python rules and the hot-path check on `.hooks/browser_signin.py`: 0 findings. `check --base origin/develop`: format and types failed on the first fix (a `_reply` result unpacked as a pair), fixed in the fix commit; then format, types and lint passed. `challenge`: plain, run by a new Codex session on gpt-6.3-astra; clean at `15e2ac64db`. `hook_work.py` from a checkout at `15e2ac64db`, standard case: stop and pre-push counts head <= base: yes, CPU inside the control band: yes. An installed project: session, guard and guard-sibling yes; stop and pre-push gave no verdict, as that project has no change to check.
E2E: N/A — no user journey; the browser tests drive a real browser against fixture pages.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: (1) Fault on develop (#1576): `signin` published a state that held nothing and exited 0 → `tests/test_browser_signin_empty.py::test_signin_refuses_a_sign_in_that_waits_on_a_timer` and `tests/test_browser_signin_empty.py::test_an_encrypted_state_that_holds_nothing_is_refused`. (2) The planned live cookie read would have refused a good sign-in, as `cookies get` returns only the current page's cookies → `tests/test_browser_signin_empty.py::test_an_encrypted_state_with_one_item_is_kept` (its cookie for another path). (3) `check` refused format and types on the first fix → None — the gate caught it before push. (4) The first hook timing from a scratch checkout failed, as its submodules were not set up → None — a known builder-checkout step; the rerun set them up first. (5) The pull request tool put the new pull request in a stack on the open release pull request into main, 3 s before that release merged; main's rules then applied, the main-only release-source check ran and failed, and the merge was blocked → None for Hard Eng — the stack was dissolved with the stacks API, and this commit gives a head without that run; later pull requests into develop are opened outside a stack.

Delivery target: Merge
Delivery: Pending — required remote proof.
