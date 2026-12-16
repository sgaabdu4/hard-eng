# Guard trust and update worktrees

Status: Complete

## Outcome + scope

Keep command guard code in the session, verify pinned guide files, and handle an update branch held in a worktree.
Journeys: N/A — repository checks and updater behavior.

## Sources + coverage

Sources: GitHub issue #1359, read in full; GitHub issue #1360, read in full; GitHub issue #1362, read in full.
Reviewer: The second reader found missing guard parity and hook work checks, incomplete guide check coverage, and missing updater exit and preservation details. The rows now name each.
Deliverables: None

- #1359 guard trust: In scope — Use session guard code and pass the sibling command and directory as data.
- #1359 ordinary decisions: In scope — Keep the same decisions for ordinary sibling-worktree commands.
- #1359 and #1360 hook cost: In scope — Keep hook work within the standard case limits.
- #1360 guide checks: In scope — Exempt exact pinned copies from instruction lint, reference checks and the normal file list.
- #1362 clean checkout: In scope — Place the update in the clean linked checkout that holds `hard-eng/update`.
- #1362 work preservation: In scope — Keep worktree changes and report one named step with a nonzero exit when blocked.
- #1362 branch without a checkout: In scope — Preserve the updater path when no checkout holds the branch.

## Repository context

Owners: `.hooks/command_guard.py` and `.hooks/worktree_guard.py` judge commands. `.hooks/project_files.py` and `.hooks/rule_files.py` select checked files. `official_skills.py` builds pinned copies. `.hooks/update_runner.py` prepares the update branch.
Same cause: #992 added the worktree guard handover. The new handover uses the same session code as the other guard entry points. The file list, instruction lint and reference ratchet all verify the same pin. The earlier updater detached a clean checkout only after a merge. Both update placement and publishing now use the same worktree lookup and status check.
Single source: The session owns command guard code. The sync command writes the file records consumed by all three guide checks. The updater reuses the publisher's update worktree lookup.

## Decisions + authorization

Blockers: None
Authority: Authorized local implementation and commits. Delivery remains pending.

Review declined: .hooks/project_files.py:273 .hooks/source_pins.py:174 .hooks/project_files.py:334 .hooks/project_files.py:793 .hooks/rule_files.py:548 require an independent upstream rebuild for the guide exemption :: #1360 defines the local comparison against the recorded copy. The sync writes those records from the rebuilt files, and moving the pin invalidates the inventory until sync succeeds. The local comparison does not attest to simultaneous changes to the copy and its inventory.
Review declined: .hooks/project_files.py:334 .hooks/project_files.py:258 .hooks/gate_config.py:946 require the Stop benchmark limit in the Hard Eng source checkout :: The requested limit applies to the standard hook_work case. In the source checkout, verification reads its vendored files to decide the exemption. Installed projects exclude their installed folders before that lookup.
Review declined: .hooks/update_pr.py:218 replace the second switch with a direct HEAD attachment :: Git switch checks whether another worktree holds the branch and protects local files during attachment. A direct symbolic-ref write omits those checks.
Review declined: .hooks/update_checkout.py:157 capture post-checkout stdout on a nonzero exit :: Git directs the hook's stdout into the command's stderr. Both failing checkout fixtures print their diagnostic to stdout and the existing stderr path includes it in the refusal.
Review declined: .hooks/project_files.py:149 move the shared update ref constants into update_checkout :: The common project file module owns both constants and the sole tip reader. The update runner and the checkout code share that dependency without importing each other. SessionStart already loads it and need not open the checkout module.
Review declined: .hooks/worktree_guard.py:176 .hooks/live_change.py:271 reproduce Git LFS filter output during a protected production read :: Sibling Git settings are data, so the protected read refuses when working bytes differ and the guard cannot establish equivalence. Emulating configured filters is outside the ordinary-command comparison and these three issues.
Review declined: .hooks/update_checkout.py:312 deinitialize a removed submodule when its checkout appears clean :: Git's clean status allows ignored files, and native deinitialization deletes them. A disposable Git case confirmed the deletion. Keeping the initialized checkout on a branch preserves its data and repository and gives the named stop step allowed by #1362.
Review declined: .hooks/update_runner.py:819 .hooks/local_edits.py:233 tests/test_update_race.py:229 remove the ignored-file check for linked placement :: A disposable Git fast-forward pull overwrote the invoking checkout's ignored file when the release started tracking that path. Preparation keeps the existing protection ahead of that later pull.
Review declined: .hooks/update_checkout.py:39 .hooks/stale_updates.py:130 .hooks/stale_updates.py:148 .hooks/update_runner.py:763 automatically prune a missing update checkout :: Git cannot distinguish a deleted checkout from a moved checkout at its old path. In a disposable repo, pruning deleted the index with the staged version. The moved folder still held a different unstaged version, and Git could no longer repair it. The user requires preservation of checkout changes. The updater gives the repair command and a separate removal command for a checkout the maintainer has confirmed was deleted.

## Acceptance + steps

- [x] Regression: Use session guard code and pass the sibling command and directory as data. (#1359 Expected) → `tests/test_worktree_guards.py::test_a_sibling_command_does_not_load_its_hook` and `tests/test_worktree_guards.py::test_a_sibling_pr_is_checked_against_its_own_project_files` cover `.hooks/command_guard.py` and `.hooks/worktree_guard.py`.
- [x] Logic: Keep the same decisions for ordinary sibling-worktree commands. (#1359 Constraints) → N/A — exercised by comparing base and head on the 12 Git worktree inputs in Verification.
- [x] Regression: Keep hook work within the standard case limits. (#1359 and #1360 Constraints) → `tests/test_strict_refusals.py::test_a_guide_inventory_adds_no_link_search_without_a_required_target` covers the Markdown scan in `.hooks/whole_project.py`. The benchmark measures the real hooks against two copies of the base.
- [x] Regression: Exempt exact pinned copies from instruction lint, reference checks and the normal file list. (#1360 Expected) → `tests/test_instruction_text.py::test_official_copy_checks_follow_the_pin[edited]`, `tests/test_instruction_text.py::test_official_copy_checks_follow_the_pin[missing-record]` and `tests/test_instruction_text.py::test_official_copy_checks_follow_the_pin[extra]` cover `.hooks/project_files.py`, `.hooks/gate_config.py`, `.hooks/rule_files.py`, `.hooks/whole_project.py`, `official_skills.py`, `.agents/skills/e2e/references/official/modern-web-guidance/SOURCE.json`, `.agents/skills/supabase-backend/references/official/supabase-postgres-best-practices/SOURCE.json` and `.agents/skills/supabase-backend/references/official/supabase/SOURCE.json`.
- [x] Regression: Place the update in the clean linked checkout that holds `hard-eng/update`. (#1362 Expected) → `tests/test_update_race.py::test_the_updater_honors_the_checkout_that_holds_its_branch` observes a successful exit and a new commit in the existing checkout after the fix in `.hooks/update_runner.py` and `.hooks/update_pr.py`.
- [x] Keep worktree changes and report one named step with a nonzero exit when blocked. (#1362 Expected) → `tests/test_update_race.py::test_the_updater_honors_the_checkout_that_holds_its_branch` checks tracked and untracked edits. `tests/test_update_race.py::test_a_prepared_update_keeps_an_ignored_file_in_its_checkout` checks an ignored file.
- [x] Preserve the updater path when no checkout holds the branch. (#1362 Constraints) → `tests/test_update_runner.py::test_an_update_without_a_shipping_policy_uses_the_remote_default_branch` observes a ready update with the default branch.

## Baseline + execution

Result: Passed
Evidence: `check --base HEAD` passed in a clean checkout. Required [hard-eng](https://github.com/sgaabdu4/hard-eng/actions/runs/49703308023) and [canary](https://github.com/sgaabdu4/hard-eng/actions/runs/49703307933) jobs passed on the original base. The `develop` base before the CI repair passed [Hard Eng](https://github.com/sgaabdu4/hard-eng/actions/runs/49745913358) and [Canary](https://github.com/sgaabdu4/hard-eng/actions/runs/49745913487).
Execution: Implement #1359, then #1360, then #1362. Run focused checks for each fix and review the combined change with `challenge`.

## Risks + recovery

The guard must preserve ordinary decisions on a linked worktree. The updater must preserve edits and commits already in progress.

## ux_reference

N/A — no visual change.

## Verification

Result: Passed
Evidence: The command guard and preview hook suites passed 28 cases. The loader interception test first failed at its load assertion. Base and head agreed on all 12 ordinary commands, including worktree and session cwd, quoted cd, hook-skip refusals and a PR-body refusal.
The guard proof uses loader interception and a Python audit of opens, execution and subprocess launches through the managed entry point. The marker-writing variant remains unverified.
The security review found a PR check that still resolved project files from the session. The sibling PR test failed on that decision first. The trusted guard now reads the sibling's project files and refuses a PR body that omits required screen evidence.
The challenge found differences in PRs that use implicit and explicit heads. The guard checks the command or session checkout that holds the head and reads the body from the command's directory. Sibling comparisons disable external diff, text conversion, working-tree filters and lazy fetching. They ignore uncommitted submodule contents. A comparison that needs an unavailable Git object refuses the PR.
The guard leaves screen checks for an unfetched explicit base to CI. When a local base resolves without a common ancestor, the guard asks for its history before letting the PR proceed.
Commands already in the effective directory use one guard pass. A leading `cd` still lets the session guard judge the resulting command and folder. Malformed policy in the sibling checkout produces a refusal.
The sibling production rule uses the same protected Git diff as the PR guard. Both disable filters, external diffs, text conversion and lazy fetching. Invalid shipping policy and an unreadable UI patch refuse a sibling PR.
The three invalid copy cases first failed at their check-selection assertion. The guide and source checks then passed 142 cases. The pins record 253 rebuilt files across three public copies. The sync changed only their source records.
Moving a source pin invalidates the previous inventory. Each inventory records the pin metadata used to build the files. Inventory entries do not count as references to project documents. Actual references in other source metadata still count. The guide checks accept Git's CRLF checkout conversion. Preflight retains project configuration under the base branch's startup file filter.
The clean and dirty update cases first failed their exit-code assertions. The same cases and the ignored file check passed on the fix. Seven focused cases passed, including the ordinary path that has no update checkout.
The primary checkout keeps its existing branch restriction. Placement protects ignored files, checks initialized submodule pointers before updating the ref, and restores the old tip and attachment after a failed switch when the checkout can move safely. A missing submodule tree is named before placement when ignored files need checking. Preparation and publishing share the checkout and reflog code. The updater records the tip it prepared and recognizes older debt-only amendments to prepared commits. The updater checks for unique unfinished commits before querying the release. Dirty checkout guidance names the stash command that saves tracked and untracked changes.
The updater names the dirty submodule checkout when its edits need saving. An initialized submodule whose update policy skips a moved pointer blocks placement before the ref changes.
The preparation check preserves unmerged project amendments. A published tip in a fresh checkout has no local preparation evidence, so the updater asks the user to preserve it on another branch. Tests cover staged pointer changes, recursive sync of initialized submodules, and ignored paths that alias tracked names on a case-insensitive volume.
The updater names the conflict resolution step when the index has unresolved entries. It accepts already-correct submodule pointers, fetches missing parents when it can protect the files below them, and limits recursive sync to update placement.
Placement defers implicit Git recursion to the managed submodule sync so shallow submodules can fetch missing pins. The dirty-worktree refusal gives a branch-creation step when the staged submodule has no prior pointer.
Update placement uses checkout mode to preserve branches inside submodules and restores attachment when nested policy blocks a new pin. Recovery tests take the printed steps for conflicts, stale worktree registrations, and dirty or staged submodules.
Placement syncs submodules directly, including when the project has no post-checkout hook. A moved checkout keeps its staged index through Git worktree repair. The collision check indexes the files changed by the incoming pin.
If an update drops an initialized submodule, the recovery command releases the update branch and preserves the checkout, including ignored files. The update path bounds submodule fetches so checkout recovery can run.
Six closing review cases first failed their assertions. PR checks measure the checkout that holds the named head. The base check covers both the checkout's policy and the session's policy. The existing no-screen-path test keeps ordinary PR checks from starting Git. The updater names a missing locked checkout. A bounded fetch obtains missing pins for ignored-file checks before moving the checkout. A failed fetch includes Git's diagnostic.
Four further regressions cover a stale checkout path, an unchanged rebase with a base edit in the same file, an explicit submodule setting to ignore untracked files, and a failed fetch before any submodule changes branches. The updater checks the registered checkout's identity and compares the rebased tree with Git's own replay result.
The guard also checks session evidence for numbered and URL PR edits from a sibling. Protected Git reads preserve byte names and honor the submodule policy for ignoring worktree changes. Tests preserve full submodule history during fetch and verify that publishing follows Git's normal status policy.
Placement checks the destination again after fetching. A linked placement leaves an overlapping untracked file in the invoking checkout alone. An already-current tip can be reported without authorization to replace it.
Sibling edits validate the shipping base and screen paths. The updater reports known project commits before querying release freshness. Submodule preflight fetches advertised refs before asking for a pin directly. Publishing can read a committed tip when its registered checkout is unavailable.
Cleanup removes abandoned temporary copies and leaves the update checkout's registration available for repair. The protected submodule check detects staged edits that working-tree bytes can hide. Fetching a missing pin leaves existing shallow history in place.
The case `tests/test_pr_create_check.py::test_a_sibling_screen_create_loads_its_policy_once` counts the sibling policy reads, including branch-point selection. In `tests/test_update_race.py`, three cases cover ordinary worktree pruning, intent-to-add recovery with staged files intact, and one local-history read before a replacement.
The hook-text check caught an inline revision range in a Git argument list. The updater builds that range before invoking Git.
Five more review assertions failed before repair. The guarded PR reads the shared shipping parser without running nightly registration. Git tests cover preserved staged merge resolutions, recovery with ignored files, unrelated pruning with the update checkout offline, and debt refresh after the registered checkout is repaired.
Four further review cases failed before repair. The guard uses the shared policy reader and cache. New submodules remain available to the project checkout hook. The ignored-file check compares symlink entries without following their targets. A manual rebase needs the preservation step before the updater replaces its tip.
The newer base filters installed files before the whole-project check. The reference ratchet verifies copy contents in that filtered list. The copy regression also checks that the ratchet still flags a neighboring project-owned reference. The three invalid-copy cases failed their original assertions again on the new base.
The updater protects ignored files in the invoking checkout when another checkout holds the branch. It can report an already-current tip while the checkout is offline. A squash-merged update compares its tree with the base once.
When both update and project worktrees move, cleanup keeps both registrations for Git repair. The regression preserves the project's distinct staged and unstaged versions.
The guard uses Git's non-recursive submodule summary. An implicit PR edit checks the sibling's current branch. Numbered and URL selectors keep the existing session evidence check. The updater checks ownership before advancing the update ref and before attachment or rollback. Git fixtures cover project branches selected during sync, after the ref write, and during recovery.
The guarded PR compares old plan text at both base points using the shared reader. The updater names the incoming URL if a moved submodule pin cannot be fetched.
The named-head PR check applies both checkout policies to the same head. Recovery keeps the original hook diagnostic and restores the update branch after moving an initialized submodule's files out of the way. The update-policy refusal gives a command for the submodule's parent checkout.
Protected Git reads disable automatic index refresh, optional index writes, and Git hooks. A timestamp-only edit leaves the index unchanged and does not count as a content change. Both PR policies are validated, with one comparison per shared base. The project hook runs after the pins have synced. One audit checks both direct sibling commands and commands that start with a directory change.
The production guard checks initialized gitlinks even without a module declaration. Push cleanup removes only abandoned snapshots and keeps the index of a moved update checkout. A successful checkout hook that leaves edits gives the save step before the updater reports readiness.
Four updater cases failed before repair and passed after it. The updater reuses the preflight pin changes and fetches a required pin directly when a stale fetch refspec misses it. The checkout hook runs once on the attached update branch with its old tip, new tip and checkout flag. Its one invocation agreed with native Git on the same switch. The recovery command keeps intent-to-add and staged edits on a separate branch.
Four later regressions failed before repair and passed after it. Session PR edits and production runs leave the sibling module unloaded. The base override travels with the protected Git environment, and the plan-order regression intercepts the shared hotfix reader. A failed checkout hook leaves the update tip available for retry, preserves the hook's edits and reattaches submodules that were on local branches before rollback.
The rollback reflog identifies a checkout that stayed detached after a hook edit blocked reattachment. The next update asks for repair, and the recovery command saves the edit and restores the checkout before retry. Three inventory cases with matching hashes and a missing source field now enter the normal checks.
A named PR edit checks the body when either the command checkout or the session identifies that repository. A generated update in the primary checkout gives the branch-switch step. The guide tests run the source pin command on a valid inventory and retain a chart inside an inventoried folder during startup.
An older session reads the shipping keys it knows from a newer sibling. The local guard still refuses invalid values for those keys. A patch that would replace the updater's own working files asks the caller to run from the main checkout. The normal sweep may remove a clean, merged and idle update checkout. It still keeps one that has edits. Git's targeted removal command clears a deleted checkout's registration and preserves a separate moved worktree's registration.
The first CI run exposed two tests the earlier focused run missed. The debt test still requires a single diff and environment scan, with its spy accepting the Git read options. The publish test still requires skipping the push within its existing Git command budget. The updater reuses the worktree list and reads the rollback reflog only if a detached worktree could need reattachment. The history check replayed the three guide cases and the clean linked checkout case. All four now reach assertions on the pre-fix code.
Stop, SessionStart, pre-push and both guard entries passed the default benchmark during development against the initial `develop` base. Pre-push used 2,020 fewer calls and less CPU in both runs. Imports, file opens, process starts and regex compiles matched the base. The handover records the benchmark for the final commit.
E2E: N/A — command line and filesystem behavior exercised with real Git worktree fixtures.
Real service: Passed — GitHub: The update fetched a missing submodule commit from a public Git remote. The linked checkout stayed clean and attached to the update branch, with the same Git exit status and pointer change as in the local-remote test. The ignored-file and failed-hook refusals use local Git and are exercised in the regression suite.
AI calls: N/A — no change to model calls.
Retro: All three faults escaped the test gate. The acceptance rows name the red-first regressions at that gate. The focused lint and type checks caught a broad exception handler and an invariant dict parameter. Both passed after repair. The clean baseline replay passed after the scratch checkout initialized its submodules. The benchmark caught eager pin reads during startup. The preflight leaves guide prose and licenses for verification. Gitleaks identified eight raw checksums as credentials. The algorithm-qualified records passed the same scan. The counted pre-push runs and a focused profile found extra Markdown indexing calls from the inventory. The Markdown check uses listed Git names and looks up only documents that need a reference. The public Git run exposed a linked hook's inherited Git directory. `tests/test_submodule_sync.py::test_a_clean_update_checkout_syncs_a_moved_submodule` covers it. `tests/test_submodule_sync.py::test_removing_a_submodule_preserves_its_checkout_before_advancing_the_ref` covers Git's deletion of ignored files during deinitialization. The PR's test matrix exposed dependencies outside the selected tests. The CI repair runs the direct callers and replays the acceptance tests on their pre-fix trees.

Delivery target: Merge
Delivery: Pending — required remote proof on the integrated change.
