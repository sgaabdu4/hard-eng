# Browser cleanup keeps the pinned and newer headless shells

Status: Complete

## Outcome + scope

Browser cleanup removes a headless shell copy only when its version is lower than the version that the running revision pins, so a cleanup or a shell install from a checkout that holds this fix no longer deletes the shell that a newer revision pins. Not in scope: the refusal or warning of #1576, and checkouts older than this fix, which still delete newer shells.
Journeys: N/A — browser cleanup is a step of the browser command and of ship cleanup; no app screen or message changes.

## Sources + coverage

Sources: [#1579](https://github.com/sgaabdu4/hard-eng/issues/1579) read in full; the coordinator's task message in this session read in full; [#1576](https://github.com/sgaabdu4/hard-eng/issues/1576), which that message names, read in full.
Reviewer: A second reader (opus, given only the three sources and the plan) found 14 points. Accepted: end (d) has its own row (1); the review names gpt-6.3-astra and says one review meets both asks (2); the gates (3), `pr-text` (4) and the final report (5) are in Execution; #1576 is a read source (7); Refs and the release are in Execution (8); hook timing is a `hook_work.py` row (9); the test has a copy with the shell name and no number version (10); the version order has a row (11); the install caller has a row (12); the outcome covers only checkouts with this fix (13); the coordinator was told this session that #1576 stopped, and the final report repeats it (14). Declined: dropping the ADR sentence from the #1576 row (6), because the plan check requires a standing authority sentence on a coordinator Later row, and the stop itself rests on the coordinator's own words in that row.
Deliverables: None.

- Shell copies older than the pinned version: In scope — A revision that pins shell version V removes shell copies with a version lower than V, and keeps V and each newer version
- Copies with other names: In scope — A copy whose name is not the shell name plus a number version is removed as today
- Copies in use and the install markers: In scope — A copy in use stays, and the markers go, as today
- Red test with V minus 1, V, V plus 1 and one other copy: In scope — Red test first: a folder with V minus 1, V, V plus 1 and one other browser copy; after cleanup only V and V plus 1 remain
- Version order (from end a, a version lower than V): In scope — Versions compare as numbers, not as text: a newer copy whose last part has more digits than the pinned one stays
- Repeat downloads after a cleanup or a shell install from an older checkout (#1579, tags): In scope — Both callers, the browser command after a shell install and ship cleanup, use the changed function
- Hook timing if a hook path changes: In scope — Hook timing of the stop, pre-push, session and guard hooks stays the same
- #1576 on the same branch: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator decided on 20 Dec 2026: "If #1576 needs a product choice that the code and the issue do not answer, stop that part and tell me; ship the cleanup fix alone." Its choice between a refusal and a warning is open, so it is stopped and the coordinator was told.

## Repository context

Owners: `.hooks/browser_engine.py` (`remove_old_browsers`, `remove_old_copies`, `_version_key`); `.hooks/tool_setup.py` (`SHELL_VERSION`); callers `.hooks/browser.py` (after a shell install) and `.hooks/worktree_cleanup.py` (`old_browser_lines`, ship cleanup); `tests/test_browser_copies.py`, the cleanup tests, moved out of `tests/test_browser_engine.py` because the new test took that file past HE-FILE-LENGTH's 1000 lines.
Same cause: `be8ac35827` (13 Dec 2026) gave the agent-browser cleanup its older-version test (helped for agent-browser) and left the shell cleanup keeping one name. Other places: searched `.hooks/` for `rmtree`, `remove_old_copies` and `_version_key`; no other cleanup keys removal on a pinned version. Both callers go through `remove_old_browsers`, so one change covers both.
Single source: The pinned shell version lives only in `SHELL_VERSION` in `.hooks/tool_setup.py`, and the version order only in `_version_key` in `.hooks/browser_engine.py`, which both cleanup parts use. Searched `.hooks/` for `SHELL_VERSION` and `_version_key`: no copy.

## Decisions + authorization

Blockers: None.
Authority: Autonomous — the coordinator's message in this session: "File it as an issue in sgaabdu4/hard-eng." and "Fix it on one new branch from origin/develop".

## Acceptance + steps

- [x] Regression: A revision that pins shell version V removes shell copies with a version lower than V, and keeps V and each newer version → `tests/test_browser_copies.py::test_cleanup_keeps_the_pinned_and_newer_shells` fails on develop (V plus 1 is removed) and passes after the change to `.hooks/browser_engine.py`.
- [x] Red test first: a folder with V minus 1, V, V plus 1 and one other browser copy; after cleanup only V and V plus 1 remain → `tests/test_browser_copies.py::test_cleanup_keeps_the_pinned_and_newer_shells` builds V minus 1, V and V plus 1 from `SHELL_VERSION`, a `chrome-` copy and a copy with the shell name and no number version; it fails on develop and passes after the fix.
- [x] Versions compare as numbers, not as text: a newer copy whose last part has more digits than the pinned one stays → `tests/test_browser_copies.py::test_cleanup_keeps_the_pinned_and_newer_shells` (its V plus 1 has one more digit in its last part, so text order would put it before V).
- [x] A copy whose name is not the shell name plus a number version is removed as today → the same test (both such copies go), and `tests/test_browser_copies.py::test_old_browser_copies_go_unless_pinned_or_in_use` passes unchanged.
- [x] A copy in use stays, and the markers go, as today → `tests/test_browser_copies.py::test_old_browser_copies_go_unless_pinned_or_in_use` and `tests/test_browser_copies.py::test_a_copy_in_use_under_its_resolved_path_stays` pass unchanged.
- [x] Both callers, the browser command after a shell install and ship cleanup, use the changed function → N/A — read in `.hooks/browser.py` and `.hooks/worktree_cleanup.py`: each calls `remove_old_browsers` with no rule of its own, so the test of that function covers both.
- [x] Hook timing of the stop, pre-push, session and guard hooks stays the same → N/A — a timing, not a test: `hook_work.py --base origin/develop` on the standard case and an installed project must give counts head <= base for each hook with a verdict; the result is in Verification. No hook calls `remove_old_browsers`, and the new code runs only inside it.

## Baseline + execution

Result: Passed
Evidence: develop `2d71740f23` push CI passed (Hard Eng and Canary); `uv run pytest -n 4 tests/test_browser_engine.py` on develop: 35 passed.
Execution: One builder (this session), on branch `fix/browser-shell-cleanup-1579` from develop `2d71740f23`. Order: the plan rows, the move of the cleanup tests into `tests/test_browser_copies.py`, the failing test, the fix. Checks: the focused test files `tests/test_browser_copies.py` and `tests/test_browser_engine.py`; static and quick gates through `check --base origin/develop`; the rest in the CI shards. Review: plain `challenge`, run by a new Codex session on gpt-6.3-astra, the `reasoning` model for Codex in `.agents/models.json`; that one review is the new Codex review the coordinator asked for. Then `pr-text` must PASS before the pull request opens. The pull request says Refs #1579, not Closes; the coordinator's release to main repeats the Closes lines. Ship: rebase merge, then the delivered stage. Cleanup runs from a scratch checkout at the new develop tip, so an older checkout does not delete the current shell. When delivered, the coordinator gets the new develop commit and the issue numbers (#1579, and #1576 as stopped).

## Risks + recovery

- A checkout older than this fix still deletes newer shells when it cleans up or installs a shell. The markers go, so the current revision installs its shell again at its next browser step.
- A newer shell copy, 206 MB for 159.0.8154.112, now stays until a revision that pins a newer version cleans up. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; browser cleanup is a command-line step.

## Verification

Result: Passed
Evidence: Red first: `tests/test_browser_copies.py::test_cleanup_keeps_the_pinned_and_newer_shells` failed on develop code, because cleanup removed the V plus 1 shell copy, and passed with the fix. With versions compared as text, the same test failed. At the fix commit `1f85c4c3a9`: `tests/test_browser_copies.py` and `tests/test_browser_engine.py`, 36 passed; with the other tests that reach the browser engine (`tests/test_parallel_installs.py`, `tests/test_worktree_cleanup.py`, `tests/test_storage_hygiene.py`, `tests/test_tool_pins.py`, `tests/test_browser_sandbox.py`), 148 passed; `tests/test_browser.py` and `tests/test_browser_signin.py`, which import helpers from the engine test file, load without errors. Semgrep performance and Python rules and the hot-path check on `.hooks/browser_engine.py`: 0 findings. `check --base origin/develop` at the Ready plan: every gate passed; tests, performance and security run in the CI shards. `challenge`: plain, run by a new Codex session on gpt-6.3-astra; clean at `b981388e95`, and clean again at `ce1b7b7824` after the CI fix below. CI shard 3 at the first push replayed a moved test as a new regression test; after the commits were rebuilt with that test in its first file, the replay list at the base holds only `tests/test_browser_copies.py::test_cleanup_keeps_the_pinned_and_newer_shells`. `hook_work.py`, standard case at the same hook code: stop and pre-push counts head <= base: yes, CPU inside the control band: yes. An installed project: session, guard and guard-sibling yes; stop and pre-push gave no verdict, as that project has no change to check.
E2E: N/A — no user journey; the tests build browser folders in a temporary home.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: (1) Fault on develop (#1579): a cleanup from an older checkout deleted the shell that develop pins, found when a ship cleanup ran from an older checkout → `tests/test_browser_copies.py::test_cleanup_keeps_the_pinned_and_newer_shells`. (2) `check` refused the first commit set: the new test took `tests/test_browser_engine.py` to 1002 lines (HE-FILE-LENGTH) → None — the gate caught it before push; the cleanup tests moved to their own file in their own commit. (3) `check` then refused an old plan that named a moved test by its old path → None — the gate caught it; two old plans now name the new path. (4) `check` refused two acceptance rows with no test name or N/A reason → None — the plan check caught it at its own stage. (5) The second reader found 14 points, 13 accepted → None — the reader step caught them before build. (6) CI shard 3 replayed `test_remove_old_browsers_finds_version_folder_from_native_binary_path` as a new regression test, because an older plan's Regression row then named its new file → None here — the CI replay caught it; that test stays in `tests/test_browser_engine.py`, and the replay not seeing a moved test went to the coordinator.

Delivery target: Merge
Delivery: Pending — required remote proof.
