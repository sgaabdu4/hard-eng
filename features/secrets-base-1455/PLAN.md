# The secret history scan and its base (#1455)

Status: Complete

## Outcome + scope

`adopt` passes the update base it knows to the history scan. Gate loading starts no Git process for this and prints nothing. The history scan resolves its base and prints its range when it runs. This closes these parts of #1455: an `adopt` that judges an update with a base, the history range printed by a quick check that runs no history scan, the missing range line on a wide scan, and the three faults of the first attempt. These parts stay open, by the coordinator ruling of 20 Dec 2026: a plain `adopt`, a whole check and a run with no plan stage, each with no `--base`, keep the wide scan of every remote branch, tag and HEAD, now with a line that names the `check --base` step. Non-goals: any new check, mode, option, fallback, stored state or dependency.
Journeys: N/A — no person uses a screen here; the fix changes a check and the line it prints.

## Sources + coverage

Sources: issue #1455 (body and its three comments), read in full; the coordinator's builder brief of 20 Dec 2026 for this task, with the sections of the batch 5 brief that it names, read in full; the coordinator's review round 1 message of 20 Dec 2026 for this task, read in full.
Reviewer: A second reader read only the sources folder and the first version of this plan. It found 15 missing items: the brief's load-time rule for test files, "never end your turn", the ban on the branch-point lookup, the `red_proof.py` lines and the rest of the report form, the plan check and the plan-alone first commit, the escaped-bug limit, the failing output in the log, the focused tests with an empty-list guard, repairs in their own commits, `Status: Ready`, "never rewrite a whole file", the Commands section, the 679-commit quick check sighting, and the brief copy. It found 5 status points: the rebase ban and "No hook becomes slower" are builder ends, not `Later`; the plain `adopt` row cited words that do not put it off; the `.gitleaksignore` row with a base had no acceptance words; and the `Later` rows cite AGENTS.md. It found 6 acceptance lines with no source: the plain `adopt` claim, "gate loading does less", "mode, fallback, stored state", "no old code removed", the 1,000-line rule, and rewritten acceptance words. Each now has a row or a line with source words; the rebase ban, the hook timing and the base-history secret are `In scope`; the plain `adopt` row cites design point 2. The `Later` rows keep the AGENTS.md authority, as the plan check accepts an authority only from AGENTS.md, AGENTS.override.md or `docs/adr`, and name the coordinator ruling and the brief's words in the item.
Deliverables: None

- #1455, "`adopt` passes the base it already knows to the gate load.": In scope — `adopt` loads its gates with the update base it knows
- #1455, "With no base, scan the commits from the default branch point to HEAD, as CI does." (coordinator ruling, 20 Dec 2026, brief: "With no base from the caller, the scan is the wide scan of today, unchanged. No lookup of a branch point inside the scan or inside the gate loader."): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1455, "An old hit in the base history goes to its `.gitleaksignore` line. It never turns every run red.", for a scan with a base: In scope — an old secret in the base history is outside its range and does not fail it
- #1455, "An old hit in the base history goes to its `.gitleaksignore` line. It never turns every run red.", for a scan with no base (coordinator ruling, 20 Dec 2026, brief: "With no base from the caller, the scan is the wide scan of today, unchanged."): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1455 form, `adopt` that judges an update in a check with a base ("`adopt` could not finish locally after an update"): In scope — `adopt` loads its gates with the update base it knows
- #1455 form, a plain `adopt` (`python3 .hooks/hard-eng.py adopt`, the issue's reproduction step 2), whose caller knows no base (coordinator ruling, 20 Dec 2026, brief: "With no base from the caller, the scan is the wide scan of today, unchanged."): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1455 form, a whole check, a run with no plan stage, and `check --plan-stage Complete --full`, each with no `--base` (comments 1 and 2) (coordinator ruling, 20 Dec 2026, brief: "With no base from the caller, the scan is the wide scan of today, unchanged."): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1455 form, a quick check with a plan stage and no `--base` (comment 1, "is narrowed"): In scope — a quick check prints no history range
- #1455, "In a Flutter project, a local quick check scanned all 679 commits, not the branch.": In scope — on develop a plain `--quick` check runs no history scan
- Builder brief, "Do not cherry-pick the part that looked up a branch point.": In scope — no lookup of a branch point at load or in the scan
- #1455, "The reports also name other sessions' local backup branches.": In scope — a local-only branch stays outside the range
- #1455 comment 2, "print one line that names the scanned range and the step": In scope — it prints one line that names the wide range and the `check --base` step
- #1455 comment 3, "A first push of `main` to an empty remote got `HEAD..HEAD`": In scope — a first push of `main` to an empty remote
- #1455 comment 3, "a first push of a task branch still got a narrow range through the local `main` ref": In scope — a first push of a task branch to an empty remote
- #1455 comment 3, "The lookup ran when the gates were loaded, before a history scan was selected. It started Git and printed a line.": In scope — gate loading starts no Git process for this and prints nothing
- Brief design 1, "Only a caller that knows its base passes it to the history scan: `adopt` passes its update base, and a run with `--base` passes that base.": In scope — with a base, a history scan reads only the commits that base lacks
- Brief design 2, "With no base from the caller, the scan is the wide scan of today, unchanged. No lookup of a branch point inside the scan or inside the gate loader.": In scope — each have no remote base, so the scan is the wide scan of today
- Brief design 3, "Gate loading starts no Git process for this and prints nothing.": In scope — gate loading starts no Git process for this and prints nothing
- Brief design 4, "The scanned range is printed by the scan itself, when it runs, in one line. A test asserts the words.": In scope — the scan prints one line that names its range when it runs
- Brief test, "`adopt` scans only its range: an old secret on another remote branch does not fail `adopt`; a secret in the adopted range still fails it.": In scope — a secret in the adopted range still fails it
- Brief test, "A first push of `main` to an empty remote, and a first push of a task branch to an empty remote, each still find a secret that was committed and then removed (the wide scan).": In scope — finds a secret that was committed and then removed
- Brief test, "The session start output of a project with a shared history gate parses as JSON, with no added line.": In scope — the session start output of a project with a shared history gate parses as JSON, with no added line
- Brief test, "A quick check prints no history range, because it runs no history scan.": In scope — a quick check prints no history range, because it runs no history scan
- Brief, "Say in the plan which parts of the issue this closes and which stay open.": In scope — which parts of #1455 this closes and which stay open
- Brief, "At most 12 commits.": In scope — at most 12 commits
- Brief, "Use `--plan-stage Ready` on the static and quick runs.": In scope — the static and quick checks run with `--plan-stage Ready`
- Brief, "The test must run and fail on an assertion (pytest exit 1)." and the `red_proof.py` proof: In scope — `red_proof.py` prints `RED` for each and `bad: 0`
- Brief, "A test file that holds a `Regression:` test must load on the code before its fix: read a name that the fix adds at call time, not at load time.": In scope — each test file loads on the code before its fix
- Brief, "Say which hook paths run the changed code (session start, pre-push, Stop, guard).": In scope — hooks that run the changed code
- Brief, "Do not rebase.": In scope — no rebase
- Review round 1, "every history scan that runs prints exactly one range line": In scope — every history scan that runs prints exactly one range line
- Review round 1, "each regression loads its gates through the loader that its named command uses": In scope — the test loads its gates through `gate_config.load_groups`
- Brief, "Never end your turn while one of your runs is going.": In scope — no run is left going at the end of a turn
- Brief, "Do not push. Do not start a review." and batch 5 brief, "Do not run the rest shard" (coordinator ruling, 20 Dec 2026, brief: "A coordinator reviews, pushes and opens the pull request."): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- Brief, "Copy this brief there as `builder-brief.md` before the second reader.": In scope — the brief is in the sources folder as `builder-brief.md`
- Batch 5 brief, "The smallest change at the owner of the fault. No new module unless a file would pass 1,000 lines": In scope — no new module, check, option or dependency
- Batch 5 brief, "No check becomes weaker. Name the tests that prove the old stops still stop.": In scope — a base that does not resolve, a zero commit or `--all` still gives the wide scan
- Batch 5 brief, "No suppression, no skip marker, no ignore comment, no allowlist entry, no baseline.": In scope — no suppression, skip marker, ignore comment, allowlist entry or baseline
- Batch 5 brief, "No hook becomes slower." and "Say in your report which fixes touch code that a hook runs": In scope — the coordinator times the hooks
- Batch 5 brief, "Added work is allowed only when it is the fix itself and runs only in the fixed case": In scope — the base is resolved once, when a history scan with a base runs
- Batch 5 brief, "Every line that a fix prints has a test of its words.": In scope — each printed line is asserted word for word
- Batch 5 brief, "Where an issue names more than one form": In scope — a plain `adopt`, whose caller knows no base, keeps the wide scan
- Batch 5 brief, "No code comment unless one terse line of "why" is needed.": In scope — no code comment
- Batch 5 brief, "Never rewrite a whole file: small exact edits.": In scope — small exact edits, no whole-file rewrite
- Batch 5 brief, "No project, client or person name and no local path": In scope — no project, client or person name and no local path
- Batch 5 brief, "Remove dead old code only in the functions you touch": In scope — dead old code is removed only in the functions that the fix touches
- Batch 5 brief, "A failing assertion must not print a mapping built from the process environment": In scope — no assertion prints a mapping built from the process environment
- Batch 5 brief, the escaped-bug step of `he-learn` at the smallest scope, and "If the skill asks for more than a test, name what it asks in your report and do not build it.": In scope — each regression test failed on the unchanged code
- Batch 5 brief, "run it, keep the failing output in your log": In scope — its failing output is in the builder's log
- Batch 5 brief, "One issue, one test commit, one fix commit.": In scope — each fix commit follows its own test commit
- Batch 5 brief, "Run the plan check, then commit the plan alone as the first commit.": In scope — the plan check passes and the plan is the first commit, alone
- Batch 5 brief, focused tests after each fix and "Guard an empty list: never run `pytest` with no file argument.": In scope — focused tests after each fix, never with an empty file list
- Batch 5 brief, "Repair every finding in its own commit, also one that is not from your change.": In scope — each finding of static or quick is repaired in its own commit
- Batch 5 brief, "Do not set the plan to Complete: leave `Status: Ready`.": In scope — the plan stays `Status: Ready`
- Batch 5 brief, the Commands section (the `PATH` prefix, `python3`, `command grep`, the time limit, no foreground `sleep` loop, stop only your own processes by PID, the Git bans, one ref for each `git rev-parse`, ask nothing and call no secret tool): In scope — the builder follows the brief's commands
- Batch 5 brief, "check the size of each file you change, and move a test to a file with room before you squeeze one": In scope — the size of each changed file is checked
- Batch 5 brief, the Report section: In scope — the report gives the head and commit count

## Repository context

Owners: `.hooks/gate_runner.py` (`adopt`); `.hooks/gitleaks_scan.py` (`new_commits_command`, the history range at run time in `run_gate_command`, `secret_history_groups`, `_validated_history_group`); `.hooks/gate_config.py` (`checked_groups`, one call line). The new tests sit in `tests/test_secrets_history_range.py`, with the old range test, because `tests/test_current_files_gitleaks.py` would pass 1,000 lines; `tests/test_check_controls.py::test_check_gate_preserves_base_for_secrets_history` now reads the loaded range as text and the range that the scan resolves.
Same cause: #1455 → the three callers of `new_commits_command` (`checked_groups`, `_validated_history_group`, `secret_history_groups`) get the same text-only rewrite at load; the base resolves and the range prints in `run_gate_command` when the history scan runs, as the Semgrep cache line already does; #297 kept local-only refs out (helped) and stays; the first attempt looked up a branch point at load, failed two review rounds (`HEAD..HEAD` on a first push, a narrow range through the local `main` ref, Git and a printed line at session start), and is not used.
Single source: the wide range → one `gitleaks_scan` constant, used by the load rewrite and the run-time fallback; the base resolution → the `rev-parse --verify --quiet --end-of-options` call of today, moved to run time.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief of 20 Dec 2026 authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.
Review declined: tests/test_secrets_history_range.py:69 the adoption regression does not run a judged update that selects the history gate and prove that a new secret blocks adoption :: this branch changes only the base that `adopt` gives to the loader (one line of `gate_runner.adopt`) and the moment when the scan resolves its range; which gates a judged update runs and the refusal of a failed secrets gate are unchanged and keep their own tests (`tests/test_debt_update.py::test_adopt_update_runs_only_a_gate_that_its_own_marked_update_commit_changed`, `tests/test_debt.py::test_tests_lockfiles_and_secrets_never_become_debt`); the stub test proves the arguments of the one changed call, and the scan test runs the real scan through the same loader with those arguments, so the two tests join at that call

## Acceptance + steps

- [x] Regression: `adopt` loads its gates with the update base it knows, and with every group as before; a plain `adopt`, whose caller knows no base, keeps the wide scan (brief: "With no base from the caller, the scan is the wide scan of today, unchanged.") → `tests/test_check_controls.py::test_adopt_loads_its_gates_with_the_base_it_knows`; fixed files `.hooks/gate_runner.py`, `tests/test_update_biome.py` (its stub of `load_groups` takes the base)
- [x] Regression: `adopt` scans only its range: with a base, a history scan reads only the commits that base lacks, so an old secret on another remote branch does not fail `adopt`, and an old secret in the base history is outside its range and does not fail it; a secret in the adopted range still fails it; gate loading starts no Git process for this and prints nothing, with no lookup of a branch point at load or in the scan; the scan prints one line that names its range when it runs; the test loads its gates through `gate_config.load_groups` with the base and `all_groups=True`, as `adopt` does, and runs the real scan → `tests/test_secrets_history_range.py::test_a_based_history_scan_names_its_range_as_it_runs_and_skips_an_old_secret_on_another_branch`; fixed files `.hooks/gitleaks_scan.py`, `.hooks/gate_config.py`
- [x] Regression: a first push of `main` to an empty remote, and a first push of a task branch to an empty remote, each have no remote base, so the scan is the wide scan of today and finds a secret that was committed and then removed; it prints one line that names the wide range and the `check --base` step; with no remote tip the push runs the ordinary check, so the test loads its gates through `gate_config.load_groups` with that check's arguments (the base from `plans.plan_base`, `dependents=True`, `workflow_checked` from `ci_jobs.merging_in_workflow(None)`, `all_groups=False`) → `tests/test_secrets_history_range.py::test_a_first_push_to_an_empty_remote_scans_the_whole_history`; fixed files `.hooks/gitleaks_scan.py`, `.hooks/gate_config.py`
- [x] Regression: a quick check prints no history range, because it runs no history scan; on develop a plain `--quick` check runs no history scan, and the 679-commit sighting is from an installed revision that was not checked; `--static --quick` runs the history scan and prints its range when it runs → `tests/test_secrets_history_range.py::test_a_quick_check_with_a_base_prints_no_history_range`; fixed files `.hooks/gitleaks_scan.py`, `.hooks/gate_config.py`
- [x] Logic: every history scan that runs prints exactly one range line: a resolved base prints "Secret history scan covers commits since <commit>."; the pushable scope prints the wide line; every other form of the `secrets-history` role prints "Secret history scan covers every commit of every ref.", so a package scan, which keeps every commit of every ref, names its range beside the shared scan, each line once, on the commit-only push path through `secret_history_groups` (coordinator review round 1) → `tests/test_secrets_history_range.py::test_a_package_history_scan_names_every_ref_beside_the_shared_scan_range`
- [x] Logic: the session start output of a project with a shared history gate parses as JSON, with no added line → `tests/test_secrets_history_range.py::test_the_session_start_output_with_a_shared_history_gate_is_json`
- [x] Logic: a base that does not resolve, a zero commit or `--all` still gives the wide scan when the scan runs, and a local-only branch stays outside the range (batch 5 brief: "No check becomes weaker") → `tests/test_secrets_history_range.py::test_history_scan_covers_only_commits_a_known_base_lacks`, `tests/test_current_files_gitleaks.py::test_full_history_scan_skips_private_refs_and_keeps_detached_head` and `tests/test_current_files_gitleaks.py::test_the_history_scan_covers_remote_branches_and_tags`
- [x] Logic: the base is resolved once, when a history scan with a base runs, as it was resolved at load before; hooks that run the changed code: pre-push through its commit secret scan, which resolves the base and prints the range; session start through gate loading, which now starts no Git process for this and prints nothing; Stop through `check --quick --base`, which loads the gates and runs no history scan, with its output in a log file; the guard loads no gates (batch 5 brief: "Added work is allowed only when it is the fix itself"; "No hook becomes slower.") → N/A — the coordinator times the hooks
- [x] Logic: each printed line is asserted word for word: the range of a scan with a base, and the wide range with its `check --base` step → `tests/test_secrets_history_range.py::test_a_based_history_scan_names_its_range_as_it_runs_and_skips_an_old_secret_on_another_branch` and `tests/test_secrets_history_range.py::test_a_first_push_to_an_empty_remote_scans_the_whole_history`
- [x] Logic: no new module, check, option or dependency; no suppression, skip marker, ignore comment, allowlist entry or baseline; no code comment; small exact edits, no whole-file rewrite; no project, client or person name and no local path; dead old code is removed only in the functions that the fix touches, with proof that nothing calls it; no assertion prints a mapping built from the process environment → N/A — the static and quick checks and the coordinator's review of the diff
- [x] Logic: the plan check passes and the plan is the first commit, alone; each fix commit follows its own test commit; each regression test failed on the unchanged code on an assertion, and its failing output is in the builder's log; each test file loads on the code before its fix, and `red_proof.py` prints `RED` for each and `bad: 0`; focused tests after each fix, never with an empty file list; the static and quick checks run with `--plan-stage Ready`, and each finding of static or quick is repaired in its own commit; at most 12 commits; the size of each changed file is checked, and a test moves to a file with room before one is squeezed; the plan stays `Status: Ready`; no rebase; no run is left going at the end of a turn; the builder follows the brief's commands; the brief is in the sources folder as `builder-brief.md`; if the escaped-bug step asks for more than a test, the report names it and nothing more is built → N/A — the builder runs `plan_order.order_problem`, which must print `order: None`, and `red_proof.py`
- [x] Logic: the report gives the head and commit count; each red test with one line of its failing output, its fix commit, the changed files and the focused tests with pass counts; which parts of #1455 this closes and which stay open, in words for the issue, with "partly fixed" where a part stays open; the hooks that run the changed code; what the second reader found and what changed; the static and quick exit codes and log paths; the commit order line; the `red_proof.py` lines; anything dropped, with the reason, and what was not checked → N/A — the builder's final report to the coordinator

## Baseline + execution

Result: Passed
Evidence: the focused tests `tests/test_check_controls.py`, `tests/test_current_files_gitleaks.py`, `tests/test_update_biome.py` and `tests/test_quick_check.py` on the clean branch at develop `6bb333da0`: 142 passed, exit 0.
Execution: One builder. The plan, then a test commit and a fix commit for `adopt`, then a test commit and a fix commit for the history range. Focused tests after each fix; static and quick once at the end; the commit order check and `red_proof.py`. The coordinator runs the hook timing, the rest shard, the review, the Complete check, push and delivery.

## Risks + recovery

A plain `adopt`, a whole check and a run with no plan stage, each with no `--base`, still scan every remote branch, tag and HEAD; they now print the `check --base` step, which `adopt` cannot take, and the coordinator ruling keeps them open. A base whose name holds `..HEAD` resolves as text before the scan; one that does not resolve gives the wide scan, as today. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Builder runs: each of the four Regression tests failed on its assertion on the code before its fix; after the range fix 488 tests of 12 files passed; after the test repair the 7 tests of `tests/test_secrets_history_range.py` passed; the complexity gate alone passed after each fix commit. Coordinator runs at the reviewed commit 53e214da2 on develop 161c5461b: the static, quick and rest checks passed 5, 7 and 22 gates with exit 0; the commit order check printed `order: None`; the red proof printed 4 `RED` and `bad: 0`; `hook_work.py` against develop gave equal counts and CPU inside the control band for stop, pre-push, session, guard and guard-sibling. Independent review (Codex, host sessions): round 1 found 2 must fix, both repaired; round 2 confirmed both and left 1 must fix, which the `Review declined:` line answers; `challenge` then settled the review in code. Not checked: a full real `adopt` run, macOS.
E2E: N/A — no user journey; each fix is proved by its unit or fixture test.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: Pending — at task end. The escaped-bug step of HE Learn, at its smallest scope: the fault passed every gate on develop, and its regression tests at the test gate are the prevention, red on the unchanged code; no new rule text and no new check.

Delivery target: Merge
Delivery: Pending — required remote proof.
