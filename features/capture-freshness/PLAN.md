# A capture stays current across commits that do not change the screen

Status: Complete

## Outcome + scope

A browser capture taken at commit C counts at head H when no file that can change the screen changed between the two trees, so a test, plan or Hard Eng update commit needs no new capture. The clean `look` record then carries with the same PR block. `look` starts a reviewer again only when its own image key changes, for example when a release changes a rule line. Non-goals: any change to how an image is taken or measured, the look image key, the measure limits, a tool version pin, an age limit, or a native-screen rule.

## Sources + coverage

Sources: N/A — the maintainer's brief of 2026-11-28 is the only source, read in full.
Deliverables: None

## Repository context

Owners: the After check is `ui_proof.capture_set_problem` (it refuses a record unless `commit == head` and the tree was clean); the set choice is `ui_proof._capture_stems`; the unchanged pair is `ui_proof._unchanged_width_problem` (Before at the merge base, After at the head); the local Complete check is `local_ui_proof._local_browser_proof`; `look` refuses a stale copy in `look_records.stale_problem`. A record gets `commit` and `dirty` from `ui_measure.checkout_state`, written by `ui_measure.write_record`. `look` already carries a clean record across heads by an image key (`look_records.image_keys`: image bytes, ring boxes, measured values, the prompt with the rule lines, `look.design_hash`, the plan scope).
What decides the screen, and what guards it today:
- Files under `ui_paths`: only the commit match guards them. No record holds a hash of them.
- DESIGN.md and UI-LIBRARY.md: `look.design_hash` guards the look verdict. Only the commit match guards the capture.
- `.hooks/browser.py` and `.hooks/ui_measure.py` take the image and compute its findings and measured values inside the live page (`MEASURE_SCRIPT`, axe, `PAGE_SCRIPT`, the hold script and the frame checks). These values cannot be computed again from the image. Only the commit match guards them.
- `.hooks/tool_setup.py` chooses the browser tool that takes the image. `browser.ensure_tool` calls its `provision_batch` with `PACKAGES["agent-browser"]` and `@latest`. `provision_batch` adds the release age rule (`RELEASE_AGE_SECONDS`, two days) through `bun_age`. So `PACKAGES`, `RELEASE_AGE_SECONDS` and the install code together are the tool pin. Hard Eng pins no fixed version. Only the commit match guards this file.
- The capture path at run time: `capture`, `measure`, `capture_page`, `shoot_page` and `measure_page` call code in `browser.py`, `ui_measure.py` (`measure_script`, `axe_findings`, `behind_script`, `decoration_script`, `hold_script`, `write_record`, `checkout_state`) and `tool_setup.py` (`provision_batch`, `shared_tool_folder` and the 19 functions they reach on develop 9d3d31c3, found by reading the source, so an install-only path counts too). Those reached functions use no name from another hook module. Importing these three modules also loads 10 more: `gate_config`, `command_words`, `coverage_sources`, `dependency_graph`, `fallow_flags`, `fallow_report`, `generated_marks`, `hook_chain`, `project_files` and `project_setup`. No function of those 10 runs in a capture. `gate_config.parse_config` runs only in `browser signin`.
- Develop moved after the plan was written (the pointer note, the step notes, `reach` facts, the installed-file filter in `ui_proof.matches`). Capture inputs that these changes added: the pointer note file `pointer-<session>.txt` and the step log `actions-<session>.log` are written and read only by `browser.py`; the steps go into the record as `steps`. The `reach` facts come from `MEASURE_SCRIPT` in `ui_measure.py` and are stored as `measured`. All are in taking files, so a change to how they work refuses. The record also holds `image_height` and `viewport_height`, written by `browser.py`. The look files only read `steps`, `measured` and the heights back from the stored record. `ui_proof.matches` now returns False for a path that `update.maybe_installed` names, so it cannot say that a Hard Eng path is under `ui_paths`. `capture_current` uses a plain pattern match for that test.
- The look and ship files (`look*.py`, `ui_proof.py`, `local_ui_proof.py`, `plans.py`) only judge. The judging inputs that `look` reads are in its image key. The checks read the records again at each run.
- Build inputs (lock files, package files, bundler and app config) and app source outside `ui_paths`: only the commit match guards them.
- Data and stubs in the repository: only the commit match guards them. A route script outside the repository, backend data and ignored files (`.env`, a local database): nothing guards them today.
- Capture arguments: the record holds `route`, `width` and `ring_boxes`. It does not hold the state file, the steps before `browser measure` or the URL query. A carried image is the same image, so its arguments cannot change.
- The browser tool version: `@latest` with a daily check, so the tool can change with no commit. No record holds its version. Nothing guards this today.
- What an update writes: `setup.py --plan` (through `update.update_plan`) writes the paths of `update.maybe_installed`. It can also write `hard-eng.gates.json`, `.gitignore`, `.mcp.json`, `.codex/config.toml`, `biome.json`, a `.semgrepignore`, the `.github/workflows/` files, `tsconfig.json` (`untrusted_input.typescript_config`), `package.json` (`project_setup.retire_boundary_gate`) and the Python and Dart settings files.
- The look PR block (`look.block_text`) holds no head, so a carried record keeps the same block.
- The pre-push snapshot is a `git worktree add` of the same repository (`ship_actions.snapshot`). It shares the object store, so it knows commit C.
- Update evidence (coordinator, 2026-11-28): in the last 10 Hard Eng update commits of each of the two installed web projects, the only file outside the Hard Eng paths was one `analysis_options.yaml`, once, in one project. That file is neutral under the rule.
Speed facts, last 60 days, 85 releases to main (merges from develop): 15 changed `browser.py`, `ui_measure.py` or `tool_setup.py`. 29 changed one of the 13 modules that a capture loads. Every release changes some module that the full static import closure of `browser.py` reaches (114 modules, through the lazy imports in `gate_config`).
Same cause: earlier fixes of the head rule: `features/ship-method-and-capture-match` (every set taken at the head counts; helped) and `features/look-settle` (look records carry by image key; helped, and it is the model for this change). The cause has five readers: `_capture_stems`, `capture_set_problem`, `_unchanged_width_problem`, `_local_browser_proof` and `stale_problem` (two `commit == head` tests). This change fixes all five.
Single source: (1) "Is this capture record current at H?" gets one owner, `ui_proof.capture_current`. All five readers call it, so `ship ready`, `ship delivered`, `check`, the pre-push check and `look` give one answer. (2) "Which path cannot change the screen?" gets one owner, `ui_proof.screen_neutral`. It reuses `plans.is_plan_path`, `plans.is_plan_capture` and `update.maybe_installed` (the owner of "a path a Hard Eng update can write"). The test name rule moves out of `plans._is_test` into `plans.is_test_name`, which `_is_test` then calls, so the rule has one copy. (3) The taking files are one constant, `ui_proof.TAKING_FILES` (`.hooks/browser.py`, `.hooks/ui_measure.py`, `.hooks/tool_setup.py`). A test derives the same set from a real capture and fails when they differ, so the list cannot drift. The neutral tool files are a second constant beside it. Searched on develop 9d3d31c3: `git grep -n '"commit"' -- .hooks` and `checkout_state` and `"dirty"`. Five readers test a record's commit against the head or the base: `local_ui_proof._local_browser_proof`, `look_records.stale_problem` (two tests), `ui_proof._capture_stems`, `ui_proof._unchanged_width_problem` and `ui_proof.capture_set_problem`. The other hits are the writer `ui_measure.checkout_state` and code that does not read a capture record. No copy is left.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous mode. The maintainer's build brief of 2026-11-28 approves the build of this plan on a task branch into `develop`. It gives no authority to run `ship` or to merge.
Rule:
1. A record with `commit == head` is judged as today, with no new git call.
2. A record of another commit counts only when it was clean (`dirty` false) and git knows both commits.
3. `git diff --name-only --no-renames -z C H` must list only neutral paths. It compares trees, not ancestry, so a rebase that brings in app commits from the base refuses. The diff runs in the checkout that holds the head; a pre-push snapshot shares its objects.
4. Neutral paths are: test-named files (`is_test_name`); plan files and plan captures; the paths a Hard Eng update can write (`maybe_installed`), except the taking files; and the tool files that an update also writes and no build reads: `hard-eng.gates.json`, `.gitignore`, `.mcp.json`, `.codex/config.toml`, `biome.json`, `biome.jsonc`, any `.semgrepignore`, any `analysis_options.yaml` and `.github/workflows/*`. A plan, Hard Eng or tool path that matches `ui_paths` is not neutral. Every other path refuses: DESIGN.md, UI-LIBRARY.md, lock files, `package.json`, `tsconfig.json`, `pyproject.toml`, bundler and app config, files in a test folder without a test name, other Markdown, and app source.
5. The Before of the unchanged pair uses the same owner against the merge base, so a moved base also carries.
Choices made, with reasons:
- Refuse by default. A list of files that decide the screen would miss some, so only a short neutral class carries.
- A test-named file is neutral even under `ui_paths`, because `is_visible` already says a test file never changes the screen. A fixture or stub file in a test folder is not neutral, because a dev server or a route script can read it.
- Taking files are the hook modules whose code runs during a capture: `browser.py`, `ui_measure.py` and `tool_setup.py`. A module that mixes taking and judging is taking as a whole. `ui_measure.py` holds judging tables (`FINDING_RULES`, `PROOF_KINDS`, `ITEM_KINDS`). `tool_setup.py` also installs every scanner. A split rule would need a hash of part of a file. The cost is a recapture after 15 of 85 releases.
- The test that guards the list traces a real `browser capture` and a real `browser measure` with `sys.setprofile`. It collects each `.hooks` file whose functions are called, leaving out module bodies, and asserts that set equals `TAKING_FILES`. A new hook function call in the capture path then fails the test until the list names its file. It does not use the import closure. The 13 loaded modules would cost 29 of 85 releases, and the static closure would cost every release. The 10 modules that are only loaded run no code in a capture, so they cannot change the image.
- Two existing tests had a fixture whose head commit changed no UI file in git, so a capture at the base was stale only by the old commit rule. Their head commit now holds a real change under `ui_paths` (`tests/test_ui_quality.py::test_unchanged_pair_needs_equal_captures`, `tests/test_ui_capture_match.py::test_unchanged_pair_uses_pr_base_sha_after_merge`). The refuse checks they make are unchanged.
- The readers take two roots. `root` is the checkout that holds the head, where the git diff runs and `hard-eng.gates.json` is read. `evidence` holds the records and is another folder only inside a pre-push snapshot (`measured_digest_problem` and `unchanged_problem`).
- Judging files (the image is reused, and `look` or the checks run again on it): `look.py`, `look_records.py`, `look_facts.py`, `look_answer.py`, `look_dispute.py`, `look_reviewer.py`, `ui_proof.py`, `local_ui_proof.py` and `plans.py`.
- `gate_config.py` is neither. In a capture it is only loaded. It parses `browser.roles` in `browser signin`, which writes a session file that `capture --state` reads. No record holds that file. Today a new commit does not sign in again either, because the capture reuses the saved session file. So this rule loosens nothing there.
- `hard-eng.gates.json` is neutral. The capture does not read it. Its `shipping.ui_paths` decides which files need evidence, and the plan's check reads it again at H. Its `browser.roles` serves only `browser signin`.
- An update that writes `tsconfig.json`, `package.json` or a language settings file refuses. These files can change the build, and no cheap check proves that one edit does not. This is a chosen cost.
- An update PR that also changes app code refuses. This is correct.
- Other Markdown (README, DECISION.md, notes in a plan folder) refuses. A docs site can serve Markdown, and the gain is small. This is a chosen cost.
- A judging change reuses the image. `look` re-runs only when its image key changes, and the checks read the stored records again. Code facts (`look_facts`) re-run on the stored measured values in the next `look` run.
- Dirty captures never carry. The local check still accepts a dirty capture at the head, as today.
- No new record field. The init scripts, the state file and the steps are not stored. They are in the repository diff when they are tracked files, and nothing guards them when they are not.
Uncertainty: None. The update evidence above answers how often updates write files outside the Hard Eng paths: once in 20 update commits, and that file is neutral.
- Test-named files stay neutral, as settled. An app file whose name starts with `test_` reads as a test. That hole exists today in `is_visible`; this change does not add it.

## Acceptance + steps

- [x] A capture of an earlier clean commit counts when only plan files, plan captures and test-named files changed since → `tests/test_capture_freshness.py::test_a_capture_carries_across_a_commit_that_changes_only_plan_and_test_files` passes.
- [x] A capture counts after a Hard Eng update that changes no taking file, with `hard-eng.gates.json`, `.gitignore` and `biome.json` also changed → `tests/test_capture_freshness.py::test_a_capture_carries_across_a_hard_eng_update_that_changes_no_taking_file` passes.
- [x] A capture counts after a change to a test-named file beside a component under `ui_paths` (`src/components/Button.test.tsx`) → `tests/test_capture_freshness.py::test_a_capture_carries_across_a_test_file_beside_a_component` passes.
- [x] After a rebase onto a base that moved only by neutral files, the After and the unchanged-pair Before both count → `tests/test_capture_freshness.py::test_a_rebase_onto_a_base_with_only_neutral_changes_keeps_both_captures` passes.
- [x] A changed file under `ui_paths`, including a rename out of it, refuses → `tests/test_capture_freshness.py::test_a_ui_file_change_refuses_the_carried_capture` refuses with "not taken at the head" and names the file.
- [x] A changed DESIGN.md or UI-LIBRARY.md refuses → `tests/test_capture_freshness.py::test_a_design_file_change_refuses_the_carried_capture` refuses for each file.
- [x] A changed build input or app source file outside `ui_paths` refuses (`package.json`, `tsconfig.json`, `bun.lock`, `vite.config.ts`, `src/api.ts`, `README.md`) → `tests/test_capture_freshness.py::test_a_build_input_change_refuses_the_carried_capture` refuses for each path.
- [x] A capture from a dirty tree never carries → `tests/test_capture_freshness.py::test_a_dirty_capture_never_carries` refuses.
- [x] A changed `browser.py`, `ui_measure.py` or `tool_setup.py` refuses → `tests/test_capture_freshness.py::test_a_taking_hook_change_refuses_the_carried_capture` refuses for each file.
- [x] A change to the browser tool pin refuses: `PACKAGES["agent-browser"]` or `RELEASE_AGE_SECONDS` in `tool_setup.py` → `tests/test_capture_freshness.py::test_a_browser_tool_pin_change_refuses_the_carried_capture` refuses for each value.
- [x] `TAKING_FILES` is exactly the set of hook files whose functions run in a real `browser capture` → `tests/test_capture_freshness.py::test_the_taking_files_are_the_hook_files_that_run_in_a_capture` passes, and fails when a hook function from an unlisted file is called during the capture. The same test reads `tool_setup.py` by its source, so a call that only an install makes cannot differ between a cold and a warm tool folder.
- [x] A fixture without a test name in a test folder refuses → `tests/test_capture_freshness.py::test_a_fixture_in_a_test_folder_refuses_the_carried_capture` refuses.
- [x] A plan or Hard Eng path that matches `ui_paths` refuses → `tests/test_capture_freshness.py::test_a_neutral_path_under_ui_paths_refuses_the_carried_capture` refuses.
- [x] A commit that git does not know, or a record commit that is not a full commit id, refuses with no `git diff` → `tests/test_capture_freshness.py::test_an_unknown_capture_commit_refuses` and `tests/test_capture_freshness.py::test_a_capture_commit_that_is_not_a_full_id_makes_no_git_diff` refuse; `tests/test_ui_capture_match.py::test_a_capture_of_an_older_commit_alone_is_still_refused` still refuses, unchanged.
- [x] A carried set with a finding still refuses beside a clean head set with the same image → `tests/test_capture_freshness.py::test_a_carried_set_with_a_finding_refuses_beside_a_clean_head_set` refuses with the finding.
- [x] `look` accepts a carried capture and its clean record carries with no reviewer run → `tests/test_capture_freshness.py::test_look_keeps_a_carried_capture_and_starts_no_reviewer` passes; `tests/test_look_stale.py::test_a_stale_copy_is_refused_and_the_newer_capture_is_named` still refuses, because its new head commits a file at the root.
- [x] `ship ready` and the local Complete check pass with a carried capture and refuse after a UI commit → `tests/test_capture_freshness.py::test_ship_and_the_local_check_give_the_same_answer_for_a_carried_capture` passes for both readers.
- [x] The pre-push check inside the snapshot carries a capture of an earlier commit, as `check` does → `tests/test_capture_freshness.py::test_the_pre_push_snapshot_carries_a_capture_of_an_earlier_commit` passes, beside `tests/test_local_ui_proof.py::test_local_complete_check_reads_owner_evidence_inside_pre_push_snapshot`.
- [x] A record at the head makes no git call → `tests/test_capture_freshness.py::test_a_capture_of_the_head_makes_no_git_call` passes. The check with no visible change keeps its fast path, which `tests/test_local_ui_proof.py::test_local_complete_check_fast_path_and_quick_import_isolation` already proves.
- [x] The rule text says the same as the code → `.agents/skills/he-ship/references/checks.md` (the After bullet and the `look` bullet) and the refusal message names the earlier-commit rule → `tests/test_capture_freshness.py::test_the_rule_text_and_the_refusal_message_name_the_earlier_commit_rule` passes, and `tests/test_skill_links.py` passes.
- [x] Real journey: a real `browser capture` of a served page, then a test-only commit, then the local check passes; then a UI file commit, and the local check refuses → `tests/test_capture_freshness.py::test_a_real_capture_carries_across_a_test_commit_and_not_across_a_ui_commit` passes.
Steps (one commit each): (1) the failing tests, with the trace test for `TAKING_FILES`; (2) `plans.is_test_name` split out of `_is_test`; (3) `TAKING_FILES`, `screen_neutral` and `capture_current` in `ui_proof.py`; (4) the five readers call the owner; (5) the rule text and the messages.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --plan-stage Draft --base origin/develop` on develop 9d3d31c3 with this plan committed exited 0. The change is Markdown only, so no package ran and the secret scan alone ran (both its scans passed).
Execution: one builder, steps 1 to 5 in one task branch, one commit each, with a plan commit before and two repair commits after. Then a fresh review subagent and `challenge` on the candidate commit, before the Complete gate. The first slice is step 1 with step 3: the owner and the refuse tests. This tests the main uncertainty, the neutral class, before any reader changes.

## Risks + recovery

- A neutral path feeds the screen. A test-named file that app code imports, or a Hard Eng path that a build reads, would let a stale image through. No such case is known. The class keeps only test-named files, so fixtures still refuse. An app file whose name starts with `test_` reads as a test. That hole exists today in `is_visible`; this change does not add it. Recovery: remove that class from `screen_neutral`.
- The release case stays slow when a release changes a taking file (15 of 85 releases), or when an update writes a build file.
- A hook module that has side effects in its module body could change a capture without being in the trace. None of the 10 loaded-only modules is known to do this. This is correct, not a fault.
- Not loosened, unguarded today and after: the browser tool version, the served build (an old dev server), ignored files, route scripts outside the repository, backend data and the state file. A carried image can be older in wall time than today, but today has no age limit either.
- Judging code that changes no look key keeps an old clean verdict. This is the existing look-carry design and this change does not alter it.
- Hook speed: the head path adds no call. A record of another commit used to refuse. It now costs one cached diff for each pair of commits.
Recovery for all of these: revert the change commits. The records need no migration.

## ux_reference

N/A — nonvisual: the change alters when an existing capture record counts, not any screen.

## Verification

Result: Passed
Evidence: Before the owner existed, the new refuse and carry tests failed (28 of 35 unit tests; the trace test failed on a missing `TAKING_FILES`). After it, `tests/test_capture_freshness.py` passes with 37 tests, including the real browser capture journey and the trace of a real capture. The trace test also failed when `tool_setup.py` was left out of the list. The existing `tests/test_ui_capture_match.py`, `tests/test_local_ui_proof.py`, `tests/test_look_stale.py`, `tests/test_look_carry.py`, `tests/test_ui_quality.py` and `tests/test_skill_links.py` pass. The Ready check on this branch ran the full suite (8454 passed) and every gate except one duplicate-code finding, which is fixed. Static gates pass: format, lint, complexity, annotations, types, dead-code; `hot-paths` reports 0 findings. The Complete gate ran once on the final head against `origin/develop`; its result is in the PR text.
E2E: Passed — `tests/test_capture_freshness.py::test_a_real_capture_carries_across_a_test_commit_and_not_across_a_ui_commit`: a real browser capture in a real git repository counted after a test commit and was refused after a UI commit, by `ship`'s reader and by the local check.
Real service: N/A — the change calls no outside service. The GitHub attachment download in `ship` does not change.
Retro: (1) the first plan counted a capture at the base as stale in two existing tests only because their fixtures changed no file in git; the fixtures now hold a real UI change, so the refuse check proves the new rule → `tests/test_ui_quality.py::test_unchanged_pair_needs_equal_captures` and `tests/test_ui_capture_match.py::test_unchanged_pair_uses_pr_base_sha_after_merge`.
