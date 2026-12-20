# Backlog batch 1: one small fault

Status: Complete

## Outcome + scope

One open issue gets a test that fails on develop and a fix at the owner of the fault: #1491 faults 1 and 2. Non-goals: #1422, #1466, #1427, #1472 and #1450, which left this batch by the coordinator rulings of 20 Dec 2026; #1491 faults 3 and 4 (a line for a red verdict in `check`, the offline download of the Dart reader); a reader that tells a crashed gate from findings by its text; any new check, option or dependency.
Journeys: N/A — no person uses a screen or a message here; each fix changes a check, a printed line or a test.

## Sources + coverage

Sources: the coordinator's builder brief of 20 Dec 2026 for this batch, read in full; issue #1491 (body), read in full; issue #1472 (body), read in full; issue #1427 (body and its acceptance list), read in full; issue #1450 (body), read in full; the coordinator's two messages of 20 Dec 2026 after the first report (four points and rulings 1 to 10), read in full; the coordinator's review round 1 message of 20 Dec 2026 and its review of `0f55d1ad1`, read in full; the coordinator's rulings of 20 Dec 2026 on the report at `3610e6462`, read in full; the coordinator's review round 2 of `447427b37` and its rulings of 20 Dec 2026, read in full; the coordinator's review round 3 of `155bc6498` and its rulings of 20 Dec 2026, read in full; the coordinator's review round 4 of `ad9faaf3b` and its ruling of 20 Dec 2026, read in full.
Reviewer: a second reader, started by the coordinator, read the sources and this plan at `6563e6117`; it found six missing items (#1466 Blockers case, #1450 no input, #1450 trace, #1422 other launchers, the new-module rule, the other brief rules), six doubtful statuses (#1450 crash, #1450 print, the hook row, #1427 acceptance 2, #1491 fault 1) and four lines with added rules (#1472 `Sources:` lines and double quotes, #1466 Stop only, #1450 wording); each is a row or a repair below, per the coordinator's rulings of 20 Dec 2026; the #1422 and #1466 items left the batch with those issues. Review round 1 of `0f55d1ad1` found 10 must fix and 2 worth fixing: 6 in #1422 and 2 in #1466, which left the batch, one in #1472, one in #1427, whose repair needs room in `.hooks/gate_config.py` (1,000 lines), so #1427 left the batch, and the 2 worth-fixing points in `.hooks/debt_unrecorded.py`, which the coordinator files as a follow-up. Review round 2 of `447427b37` found 4 must fix and 3 worth fixing: 2 in #1472, which left the batch, one in #1491 (`tests/test_storage_hygiene.py`) and one in #1450 (a Ruff diagnostic split across two lines), repaired then; the 3 worth-fixing points in `.hooks/debt_unrecorded.py` and `tests/test_debt_unrecorded.py` go to follow-ups. Review round 3 of `155bc6498` found 5 must fix and 1 worth fixing: 3 in #1450, which left the batch, the worth-fixing point with it, and 2 in #1491 (`tests/test_dart_pubspec.py` and `tests/test_performance_xcode_shell.py`), repaired here at the root: each fake stores only the named values that its test reads. Review round 4 of `ad9faaf3b` found 1 must fix in #1491: the uv spy in `tests/test_dart_pubspec.py` kept one list of names for two tests, so each test now passes its own names (coordinator ruling, 20 Dec 2026). Review round 5 of `669b23d77` was clean.
Deliverables: None

- #1491 fault 1, a failing assertion prints no mapping built from the process environment: In scope — every present assertion in `tests/` that could print a mapping built from the process environment checks one value
- #1491 fault 2, the tests read their own value of `UV_PROJECT_ENVIRONMENT`: In scope — pass with the caller's `UV_PROJECT_ENVIRONMENT` set and unset
- #1491 faults 3 and 4: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1491 review, a fake stores named values only: In scope — no fake, spy or capture in a test file that this branch changes stores a copy of the process environment, alone or inside a tuple, list, dict or keyword arguments; a capture stores only the named values that its test reads
- #1491 review round 4, names per test: In scope — a spy keeps no shared list of names: each test passes its own names to the spy, and the spy saves only those; a name that a test checks only for presence or absence is saved without its value
- Brief, no hook gets slower: In scope — this branch changes no hook file
- Brief, no check becomes weaker: In scope — no check becomes weaker
- #1422: out of scope by the coordinator ruling of 20 Dec 2026; own pull request with a closed design: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1466: out of scope by the coordinator ruling of 20 Dec 2026; it moves to the plan-stage batch with its four known paths: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1427: out of scope by the coordinator ruling of 20 Dec 2026; own pull request that first makes room in gate_config.py: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1472: out of scope by the coordinator ruling of 20 Dec 2026; own pull request with a new design: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1450: out of scope by the coordinator ruling of 20 Dec 2026; this branch holds none of its commits, and its design note is on the issue: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Owners: `tests/test_regression_red_round8.py`, `tests/test_regression_red_cases.py` and the other test files that assert on a run environment or capture one (#1491).
Same cause: N/A — #1491 changes only test files and no hook file, so no fix has a red test; a scratch scan of every assertion and a scratch scan of every assignment and store call in the changed test files list each place with this cause, and each is repaired here.
Single source: the names a capture keeps → the tuples that each test passes to its spy or holds beside it (`blocked`; `absent` and `UV_CACHE_DIR`; `kept` and `stripped`), read only by that test.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 20 Dec 2026 authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

## Acceptance + steps

- [x] Logic: the two tests that build a run environment pass with the caller's `UV_PROJECT_ENVIRONMENT` set and unset; they pass on develop with it unset, so their red proof is the run with it set → `tests/test_regression_red_round8.py::test_r8_python_shell_set_a_pwd_cd_addopts_ds_uv_project_and_env_u` and `tests/test_regression_red_cases.py::test_python_shell_bare_cov_uv_frozen_poetry_workspace_and_bun_cwd`
- [x] Logic: every present assertion in `tests/` that could print a mapping built from the process environment checks one value → N/A — no test of test files exists and the brief rules out a new check; a scratch scan of every assert listed none after the fix; review round 2 found one more, the CI cache test in `tests/test_storage_hygiene.py`, which now saves the membership in a boolean, and a second scan of every assertion in the 20 test files that this branch changes listed no other; the scans are not kept, so the issue stays open (coordinator ruling, 20 Dec 2026)
- [x] Logic: this branch changes no hook file, so no hook gets slower → N/A — `git diff` of `.hooks/` against the branch base is empty
- [x] Logic: no check becomes weaker: each changed capture keeps the values that its assertions read, so they prove the same outcomes → `tests/test_dart_pubspec.py::test_dart_pubspec_isolates_parent_yaml_and_sanitizes_uv_config_env`, `tests/test_performance_xcode_shell.py::test_prepare_preserves_git_config_safe_directory_while_stripping_overrides` and `tests/test_mise_cache.py::test_tool_setup_redirects_native_dir_and_skips_double_offline_in_quick_mode`
- [x] Logic: no fake, spy or capture in a test file that this branch changes stores a copy of the process environment, alone or inside a tuple, list, dict or keyword arguments; a capture stores only the named values that its test reads → N/A — no test of test files exists and the brief rules out a new check; a scratch scan of every assignment and store call in the 20 changed test files found three captures that stored a copy, now changed to keep named values; every other hit is no fake or capture, holds a literal or a given dict, or is read one value at a time; the scan is not kept (coordinator ruling, 20 Dec 2026)
- [x] Logic: a spy keeps no shared list of names: each test passes its own names to the spy, and the spy saves only those; a name that a test checks only for presence or absence is saved without its value; only the uv spy is shared by two tests, and the git and mise spies sit inside one test each → `tests/test_dart_pubspec.py::test_dart_pubspec_isolates_parent_yaml_and_sanitizes_uv_config_env`, `tests/test_dart_pubspec.py::test_dart_pubspec_avoids_probing_checkout_tmpdir_and_fails_closed` and `tests/test_performance_xcode_shell.py::test_prepare_preserves_git_config_safe_directory_while_stripping_overrides`

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --quick` on the clean branch at develop `8458e1c52` passed with exit 0 (no package reads the change; the secret scan found no leak). With `UV_PROJECT_ENVIRONMENT` set, the two #1491 tests fail on develop (2 failed, 16 passed). The builder rebuilt the branch on develop `75e1a83f4` without the #1422, #1466 and #1427 commits, then on develop `b34b8bc68` without the #1472 commits (coordinator rulings, 20 Dec 2026). The coordinator rebased it onto develop `6bb333da0`; after the clean review it rebuilt the history without the #1450 commits and their revert, and the new head holds the same tree as the reviewed commit (coordinator ruling, 20 Dec 2026).
Execution: One builder, issues in the order above. For each issue a test commit that fails on the unchanged code, then a fix commit; #1491 changes only tests, so its red proof is the run with the variable set. Focused tests after each fix; static and quick once at the end; the commit order check. The coordinator runs the second reader, `hook_work.py`, the rest shard, `challenge`, the Complete check, push and delivery.

## Risks + recovery

Only test files change; a capture that keeps named values cannot show a value that its test does not list, and each test lists every value it reads. Recovery: revert the commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Builder runs: with `UV_PROJECT_ENVIRONMENT` set, the two #1491 tests fail on develop and pass on the branch (18 passed); the 20 changed test files pass (530 passed). Coordinator runs at the reviewed commit 669b23d77 on develop 6bb333da0: the static, quick and rest checks passed 5, 7 and 22 gates; the commit order check found no problem; the independent review by another model family found points in rounds 1 to 4 and was clean in round 5. The clean history ends at 1e64d5969 with the same tree as 669b23d77, so the clean review carries; there the static and quick checks passed 5 and 7 gates, the commit order check found no problem, and the local run of the CI red-test proof listed no Regression test, as this plan has none. `git diff` of `.hooks/` against develop is empty, so no hook timing run applies. Not checked: macOS.
E2E: N/A — no user journey; each fix is proved by its unit test.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: Escaped bugs: both faults are in test files on develop; the tests gate passed them, because CI sets no `UV_PROJECT_ENVIRONMENT` and no such assertion failed there; the run with the variable set is the case that fails before the fix. A new case of fault 1 has no gate, because the brief rules out a new check, so #1491 stays open with that part and faults 3 and 4. Five review rounds for a change of test files came from four other issues in one batch; each left for its own pull request → None — the one-group batch rule already exists.

Delivery target: Merge
Delivery: Pending — required remote proof.
