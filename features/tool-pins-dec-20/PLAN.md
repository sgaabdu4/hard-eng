# Tool pins: move nine tools, merge the 22 copies that jscpd 5.4.4 finds, and hold Semgrep 1.190.0

Status: Complete

## Outcome + scope

The daily `tool-pins` check passes again on the day of this change: chrome-headless-shell moves to 159.0.8154.112, fallow to 3.59.0, jscpd to 5.4.4, lhci to 0.18.0, mise to 2026.12.11, ruff to 0.17.8, supabase to 3.7.0, tsc to 7.1.2 and uv to 0.14.0. jscpd 5.4.4 finds 22 copied 5-line blocks in Hard Eng's own code that 5.4.3 missed; each copy is merged into one owner before the pin moves. Semgrep stays at 1.187.0: its hold moves from 1.189.0 to 1.190.0, because 1.190.0 misses the same 22 findings. The env-config reference names the new supabase version that setup writes. Non-goals: a rule-side fix for the Semgrep parser fault; the `mcp-server-appwrite` hold, which is unchanged.
Journeys: N/A — no user-facing journey; tool versions in a check, code merges with the same behavior, one hold and one reference line.

## Sources + coverage

Sources: N/A — the failing scheduled `tool-pins` job on `main` is the only source (run 50585293606 of 20 Dec, read in full; ten rows); no issue and no brief.
Deliverables: None

## Repository context

Owners: `.hooks/tool_setup.py` (`TOOL_VERSIONS`, `SHELL_VERSION`, `SHELL_SHA256`); `.hooks/tool_pins.py` (`TOOL_HOLDS`, `move_pins`); `.hooks/dependency_bump.py` (the local bump command); `.github/hard-eng.yml`, `.github/workflows/hard-eng.yml`, `.github/workflows/canary.yml` (the mise and uv lines that `move_pins` moves); `.agents/skills/he/references/env-config.md` (the supabase version that setup writes); `tests/test_tool_pins.py` (the Semgrep hold test). The 22 copies sit in seven hook files and 15 test files; each merge names its owner in its commit.
Same cause: N/A — a pin move fixes no code bug in Hard Eng. The new findings come from jscpd 5.4.4, which now counts a clone of exactly 5 lines; 5.4.3 dropped it. The same `duplicates` gate arguments give 0 clones on 5.4.3 and 22 on 5.4.4, all 5 lines long, none on changed lines. Each is a real copy, so each is merged; none is held, raised or skipped.
Single source: each version has one owner, `TOOL_VERSIONS`; `move_pins` writes the table and every workflow line in one step. The env-config line is prose that names the version; it moves by hand, as in the supabase 3.6.0 move.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); a failed scheduled job on `main` is repaired on the day it is seen.
Decision: the nine pins move with the local bump command (`uv run --no-project --with pyyaml python .hooks/dependency_bump.py bump <steps file>`), so the table, the four shell hashes and the 14 workflow lines move together.
Decision: the 22 copies are merged in 20 commits that come before the pin move, so each commit passes on jscpd 5.4.3 and the pin commit passes on 5.4.4. Hook merges: one Rust use-path reader (`bloat_audit.rust_chain_targets`), one Fallow proof bundle (`fallow_table.Proofs`), shared launcher parts with one `husky_form`, one grouped-title split (`test_boundaries.grouped_name`), one MCP file reader (`mcp_setup.read_mcp_servers`), one flag loop (`workflow_shell.skip_flags`) and one page-script text walker (`firstText` in `ui_shape.BASE_JS`). The other merges are test helpers.
Decision: Semgrep stays at 1.187.0 and its hold moves to 1.190.0 until 26 Dec. `semgrep --dump-ast` on the repro of semgrep/semgrep#12131 still parses `await (x)()` as a call to a function named `await` on 1.190.0. A scan of the reviewer inputs misses the same 22 `await-in-loop-javascript` lines on 1.189.0 and 1.190.0, and finds all 2,909 lines on 1.187.0. The hold names one release, so the 1.189.0 entry no longer matched the newest release.
Decision: uv 0.14.0 moves with no caller change. Its notes list breaking changes; a search of `.hooks` and the workflows found no use of the removed global `--isolated` flag (the hit is a ruff flag), of `native-tls`, or of `UV_LOCKED` and `UV_FROZEN` with scripts. The new content-addressed cache adds a `files-v0` folder; the sandbox seed (`seed_yaml_cache`) already links `files-` folders.
Decision: the other moves need no caller change. lhci 0.18.0 moves to Lighthouse 13.9.0; fallow 3.59.0 keeps its reports and exit codes and adds notices for flags that change in v4; tsc 7.1.2 is the stable release after the 7.1 release candidate.

## Acceptance + steps

- [x] Logic: no pinned tool trails its newest stable release without a hold → N/A — the result depends on the live release lists, so no test can hold it; `python3 .hooks/hard-eng.py tool-pins` prints `No pinned tool trails its newest stable release without a hold (31 checked)` and exits 0.
- [x] Logic: the `duplicates` gate passes on jscpd 5.4.4 → N/A — the gate itself is the proof; with the gate's own arguments, jscpd 5.4.4 reports 0 clones on the tree before the pin move.
- [x] Logic: each merged hook helper gives the results of the code it replaces → N/A — the merges keep behavior, so no new test names it; the proof is the old-against-new comparisons and the whole test files of each owner, named in Verification.
- [x] Logic: the pin check holds Semgrep at 1.187.0 while 1.190.0 is the newest release → `tests/test_tool_pins.py::test_the_semgrep_pin_waits_on_a_dated_hold_for_the_parser_bug` passes with the hold at 1.190.0.
- [x] Logic: Semgrep 1.187.0 keeps every expected reviewer-input finding → `tests/test_hot_paths_reviewer_inputs.py::test_exact_reported_inputs_keep_all_expected_findings` passes at 1.187.0 and fails at 1.190.0.

## Baseline + execution

Result: Passed
Evidence: develop 8ad3dee115 passed CI (Hard Eng run 50577144717, Canary run 50577144519). On that commit `python3 .hooks/hard-eng.py tool-pins` exits 1 with the ten rows; the scheduled job on `main` failed the same way (run 50585293606).
Execution: one session, branch `fix/tool-pins-20261220` from `origin/develop`; the 20 merge commits, then the pin move, then the Semgrep hold, then this plan; each as its own commit.

## Risks + recovery

- A moved tool may change results in installed projects. jscpd 5.4.4 reports 5-line clones that 5.4.3 dropped, so a project can get new `duplicates` findings, as Hard Eng did; fallow 3.59.0 reports unreferenced star-only barrel files as unused; uv 0.14.0 and lhci 0.18.0 are minor releases. Recovery: the project merges its copies; for a broken release, a dated hold in `TOOL_HOLDS`, or a revert of the pin commit.
- The page-script walker change runs in every `browser measure`. The browser measure and UI test files pass on it; a fault would show as a changed finding label or a missed alignment item. Recovery: revert its commit.
- The Semgrep hold ends on 26 Dec. If upstream has no fix then, the check fails again and names the pin; the hold is renewed with a new scan of the reviewer inputs, or the rule gets a fix that the new release passes.

## ux_reference

N/A — no screen; the change is tool versions, code merges, one hold and one reference line.

## Verification

Result: Passed
Evidence: macOS, Python 3.15. `tool-pins` on the branch exits 0 (31 checked, Semgrep and `mcp-server-appwrite` held). Cause: with the gate's own arguments, jscpd 5.4.3 reports 0 clones and 5.4.4 reports 22 on develop 8ad3dee115; after the merges, 5.4.4 reports 0. Direct comparisons, old code against new: the Rust use-path reader gave the same result on 3,072 inputs; the flag skippers on 4,823,581 inputs; the ten launcher constants and the workspace report text are byte-equal. Focused tests for each merge: Rust import tests 23 passed; Fallow table files 112; launcher files 456; title matcher files 400; MCP setup files 369; workflow shell files 426; debt, Dart and workflow test files 306; freshness 59; Trello, storage and MCP target files 138; look and UI drift files 287; the 115 browser measure and UI test files 3,501. Three helpers first went into files at the 1,000-line limit; they now sit with their owners (`tests/test_debt.py`, `tests/trello_fixtures.py`, and `decision_look` in `tests/test_look_ends.py`), and the debt, Trello and look decision test files gave 405 passed. Each shared helper only sets up and returns, and each caller keeps its own `assert` line; after that change the Trello and look decision files gave 184 passed. `hot-paths` on the ten changed hook files: 0 findings. Hook measure (`hook_work.py` against develop 8ad3dee115, with the hook code of e8e589a28f; later commits change only tests and this plan): on an installed project, session, guard and guard-sibling read counts head <= base: yes, and stop and pre-push gave no verdict, because that project's head equals its base branch, so no run reaches the gates; on the standard case, stop and pre-push read counts head <= base: yes. The page script with the walker passes `node --check`. After the bump, one run of the 31 test files that read the pin table, with `tests/test_skill_links.py` and `tests/test_gate_cache.py`, gave 1,054 passed and 1 failed: the Semgrep hold test, with Semgrep at 1.190.0. With Semgrep back at 1.187.0 and the hold at 1.190.0, `tests/test_tool_pins.py`, `tests/test_tool_setup.py`, `tests/test_hot_paths_reviewer_inputs.py`, `tests/test_agent_doc_cases.py`, `tests/test_agent_results.py` and `tests/test_skill_links.py` gave 291 passed. Real uv runs: for uv 0.13.17 and 0.14.0, a warm cache with pyyaml was seeded by `seed_yaml_cache`, and an offline `uv run --with pyyaml` from the seeded cache imported yaml 6.0.5 on both.
E2E: N/A — no user journey; the real tool runs of the full check cover the change.
Real service: N/A — no outside service called but the public release lists that the pin check reads.
AI calls: N/A — no AI call.
Retro: (1) A held tool release fell out of its hold when a newer release with the same fault came out → None — the hold names one release on purpose, so each new release is tested before it is held; the reviewer-input test told the releases apart. (2) A tool fix found 22 old copies at once → None — the pin move is the step that shows them, and the `duplicates` gate failed before any push.

Delivery target: Merge
Delivery: Pending — required remote proof.
