# Backlog batch 37: a regression proof runs one time for its inputs (#1634 item 5, #1649)

Status: Ready

## Outcome + scope

A regression proof that passed is not run again by a later check while its inputs are the same, and each gate is ranked one time for a candidate. Non-goals: any new option, module, dependency or blocking rule, and any proof in a hook run.
Journeys: N/A — no person uses a screen here; a check prints one count line.

## Sources + coverage

Sources: Issue #1634 and its comments, read in full; Issue #1649, read in full; builder brief for batch 37 with its coordinator notes, read in full; coordinator ruling of 21 Dec 2026 with rule K, read in full; coordinator repair 1 of 21 Dec 2026 after review round 1, with rule K for packages, read in full; coordinator rule K3 of 22 Dec 2026 for SDK entries and rule K4 of the same day for the started program, both read in full.
Reviewer: A second reader read only the three sources and the draft plan and gave 20 points. Repaired: a plan-only amend keeps the head result too; the key list and the Dart and Flutter rows are in the table line; the measurement is a table; Python is in the `prepare_deps` decision; a closed result table; own rows for the landed items, item 6, the first open gap and the pre-push read; the module sentence; the CI fallback; the source of the 14 days; lines for the head key, the group rule and an input that changes during the run. The ruling came after that read and settled the last three points: the environment rule of `gate_cache`, the ignored data file as a limit, and the group rule.
Deliverables: None

- #1634, item 5, "A proof result is stored by its real inputs and used again when none changed.": In scope — Two equal checks in a row: the second starts no proof tree and no test, and reports the same proofs as proved.
- #1634, "No new option turns any of this off.": In scope — No new option turns the store off or on.
- #1634, "A real red proof stays required.": In scope — A planted wrong row (its test passes before the fix) fails in the first and in each later check.
- #1634, "No hook gets slower.": In scope — The Stop hook and the push hook start no proof
- #1649, "Add a test that counts the reads of `package.json` for two owed candidates of one Bun gate.": In scope — Rank one time for each candidate.
- Brief, part 1, "Measure first.": In scope — the time of one proof, split into tree, setup and test
- Brief, part 2, "The key.": In scope — for each key part, change only that part between two checks, and the proof runs again
- Brief, part 2, "An input with no part means that the language keeps no result.": In scope — An input with no part means that the language keeps no result.
- Brief, part 3, "Only a proved result is kept.": In scope — A failed, owed or unfinished proof is never kept and always runs again.
- Brief, part 4, "The recap says it.": In scope — It says how many of the proved ones come from an earlier check. A run with no kept result prints the base text.
- Brief, part 5, "#1649. Rank one time for each candidate.": In scope — Rank one time for each candidate.
- Brief, acceptance, "Two equal checks in a row": In scope — Two equal checks in a row: the second starts no proof tree and no test, and reports the same proofs as proved.
- Brief, acceptance, "One generated table": In scope — for each key part, change only that part between two checks, and the proof runs again
- Brief, acceptance, "a commit that changes no input keeps the result; an amend that changes only the plan text keeps it; a corrupt or foreign entry runs the proof.": In scope — a commit that changes no input keeps the result; an amend that changes only the plan text keeps it; a corrupt or foreign entry runs the proof.
- Brief, acceptance, "A planted wrong row": In scope — A planted wrong row (its test passes before the fix) fails in the first and in each later check.
- Brief, acceptance, "Both paths of `check_regressions` use the store. Every printed verdict for a first run is as on the base.": In scope — Both paths of `check_regressions` use the store. Every printed verdict for a first run is as on the base.
- Brief, limits, "The Stop hook and the push hook start no proof": In scope — The Stop hook and the push hook start no proof
- Brief, limits, "Say in the plan who can write the stored folder in CI": In scope — a kept proof in CI is no weaker than a kept gate result
- Brief, limits, "No new option turns the store off or on.": In scope — No new option turns the store off or on.
- Brief, limits, "No file passes 1,000. No new module unless `proof_owner.py` cannot hold it.": In scope — No file passes 1,000. No new module unless `proof_owner.py` cannot hold it.
- Brief, not in this batch, "the push hook names a missing proof" (#1634, item 4, and its comment "The pre-push step reads the stored proof result."): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "the push hook names a missing proof"
- Brief, not in this batch, "proofs in a quick, static or single-gate run": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "proofs in a quick, static or single-gate run"
- Brief, not in this batch, "a finer rule for a failed lockfile gate under CI ownership" (#1634, last comment): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "a finer rule for a failed lockfile gate under CI ownership"
- Brief, not in this batch, "a narrower key from an import graph": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "a narrower key from an import graph"
- #1634, items 1, 2 and 3, landed on develop with #1645 and #1674: In scope — Every printed verdict for a first run is as on the base.
- #1634, item 6, "Row faults that need no test run are reported at the first run after the row or its fix commit exists": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "You build one slice of issue #1634"
- #1634, open gap, "A quick, static, single-gate or push-hook run does not yet name each outstanding proof and where it runs.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "You build one slice of issue #1634"
- #1634, item 7, "A duplicate-code finding does not wait for CI", and "The default local command does not yet produce fresh coverage by itself.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "You build one slice of issue #1634"
- #1634, item 8, "One run reports every failure that does not depend on another.", and "The combined fixture does not exist yet.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "You build one slice of issue #1634"
- #1634, "The rebuild branch has no regression proof yet; its plan needs a row for it.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026, brief: "You build one slice of issue #1634"

- Ruling, rule K, "the key of a proof, with no added process start": In scope — a first run and a run with a changed input start exactly as many processes as on the base
- Ruling, counts, "Second run, inputs unchanged, proof kept: lower than the old counts; give the numbers.": In scope — a kept proof starts 3 processes
- Ruling, rule K, point 4, "no second environment rule may exist beside the one of `gate_cache`": In scope — `environment_values` of `.hooks/gate_cache.py` is the one environment rule
- Ruling, "test rows that prove a hit is refused when each key part changes": In scope — for each key part, change only that part between two checks, and the proof runs again
- Ruling, "one row where a changed variable outside the rule keeps the hit": In scope — a changed variable outside the rule keeps the result
- Ruling, "Swift keeps no result; say so in the plan.": In scope — A Swift proof keeps no result
- Repair 1, rule K for packages, "A kept proof or head result may be reused for a package only when ALL of these hold": In scope — a proof is kept only when each lock entry is a pinned registry entry or a covered path entry
- Repair 1, "a workspace with path packages inside the checkout must keep reuse when the key covers them": In scope — a covered path package keeps the result
- Repair 1, "the reader adds no process start on the path with no kept proof": In scope — a first run and a run with a changed input start exactly as many processes as on the base
- Rule K3, "An entry with `source: sdk` keeps reuse only when all of these hold": In scope — a Flutter SDK package keeps the result for the version and revision of its SDK
- Rule K3, "If the root, a file or a field is missing, unreadable or empty, the answer is no reuse.": In scope — an SDK that the key cannot name keeps no result
- Rule K3, "At most the few small files of point 2 are read, once in a check.": In scope — a check reads the SDK's two files once
- Rule K4, "The run then starts exactly that absolute path. The key decision reads the same value.": In scope — the run starts the path that the key read
- Rule K4, "Reuse is kept only when that program is proved to be the SDK of the record, in one of two forms": In scope — a project with SDK packages keeps the result only when the started program is the SDK of the record
- Rule K4, "Every other program gives no reuse": In scope — a project with SDK packages keeps the result only when the started program is the SDK of the record
- Ruling, "one failure makes the group run again: accepted": In scope — The proofs of one group are kept together

## Repository context

Owners: `.hooks/proof_owner.py` (`check_regressions`, the kept results), `.hooks/regression_red.py` (`run_targets`, `_overlay_tests`, `_targets`), `.hooks/run_recap.py` (`Tally`), `.hooks/gate_cache.py` (`read_entry`, `write_entry`, `verdict_code`, `listed_files`, the new `environment_values`), `.hooks/gate_times.py` (`known_store`, the folder of the store with no process start).
Same cause: the check forgets what it already computed, in two places: a proved result (#1634 item 5) and the score of a gate (#1649); `command grep -rn "run_targets\|_ranked_owners" .hooks` finds no other caller than the ones changed here.
Single source: the choice of overlaid files lives once, in a function of `.hooks/regression_red.py` that the overlay and the key both call; the entry format and the age limit stay in `.hooks/gate_cache.py` and the folder in `.hooks/gate_times.py`; the two inline copies of the environment rule in `.hooks/gate_cache.py` become `environment_values`, which all three keys call; `command grep -rn "read_entry\|write_entry" .hooks` finds no second store.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief gives this slice to one builder, and the ruling of 21 Dec 2026 settles the key (rule K); local commits only, no push and no pull request.
Decision, one entry for each run group: proofs with the same commit before the fix and the same fixed files share one tree and one overlay, so one can change the result of another. The group is kept only when each of its proofs is proved.
Decision, key parts for each input of `_overlay_tests`: the ID of the commit before the fix, which names its whole tree; each overlaid path with its status, mode and content or its deletion; each setup file that the gate names; the fixed files; for a test inside a fixed file, that file now and the ID of the fix commit. The key and the overlay share one `git diff` and one `git ls-files`, which the run starts anyway.
Decision, key parts for each input of `prepare_deps`: Python: it reads nothing for Python; Bun: the lockfiles, each patch file that `package.json` names, and the name and install time of each installed package; Dart: `pubspec.lock`, the `.dart_tool` package records and build record, each `.dart`, `.arb` and settings file of the checkout outside dot folders, also an ignored one, and no kept result for a browser run; Swift: no part for Pods, the build folder, Xcode and the simulator, so Swift keeps no result.
Decision, key parts for each input of `build_run`: the target (path, name, node), the gate with its command, the package folder, each pytest, package, lock and Bun settings file in the folders from the test and the package up to the top of the disk, the environment, and the program: its resolved path, size and change time. For Python also `environment_identity` over the installed packages, with no kept result for system packages or Poetry, whose environment only a process start can name.
Decision, packages, a closed list: a reader gives a key only when it parses the whole text lock (`uv.lock`, `bun.lock`, `pubspec.lock`) and each entry is of one of two kinds; each other lock, entry or install gives no key, so the proof runs as on the base. Kind (a): a registry entry with a version and its hash. Kind (b): a relative path entry whose folder, with links followed, is inside the checkout, whose manifest and code files Git lists, and which the test run reads from its own tree.
Decision, the install agrees with the lock: each Dart record is the hosted package of the lock, its path package, or a listed folder of the checkout; each Bun link reaches a path package of the lock or an installed package, and a link inside an installed package or in `.bin` never reaches a path package, as it would read the live checkout; each Python link reaches a path package of the lock, and an `import` line counts only in a file that an installed package records.
Decision, the third kind, a Flutter SDK package: the lock entry is `source: sdk` with the description `flutter`; the SDK root is `flutterRoot` of `.dart_tool/package_config.json`, and the record of the package lies in that root under `packages/` or `bin/cache/pkg/`. The key holds `frameworkVersion` and `frameworkRevision` of `bin/cache/flutter.version.json`, the file that Flutter's own tool reads. Flutter renews that file only at its next start, so the revision must also be the commit that the `HEAD` file of the SDK's Git folder names. Each missing, unreadable or empty part gives no key. A check reads these files once, and again after each new run, as with the packages.
Decision, the started program: `dart_command` of `.hooks/regression_js_dart.py` is the one owner. It finds the first executable file of that name on the `PATH` of the run and puts its absolute path in the command, for the test at the head and before the fix; the key takes the path from the same builder. With an SDK package in the lock, that path is the SDK's own `bin/flutter` or `bin/dart` with links followed, or a regular file whose whole text is one `exec` of that file, with at most one first line of a closed list. Each other program gives no key. A `PATH` with a folder that is not absolute gives no key, and so does a `PATH` that the gate changes while one of its folders holds the path of the checkout, as the run before the fix has another folder.
Decision, limit of the started program: a project whose `flutter` comes from a version manager shim keeps no proof, which costs time and never a wrong result. The steps that make generated files start `dart` or `flutter` by name, as on the base.
Decision, limit of the third kind: a change made by hand inside the SDK folder, with no change of its version or revision, is not seen.
Decision, forms that give no key by this list: another SDK name or description, a Git or URL package, a Bun `file:` folder and a Python `directory` folder (the tool installs a copy that the key does not name), a binary or missing lock, a lock entry with no hash, a path package with built code that Git ignores, and a `node_modules` that is a link to another checkout.
Decision, key parts for all: every hook module (`verdict_code`), the system and the machine type.
Decision, the environment: `environment_values` of `.hooks/gate_cache.py` holds the rule of the kept gate results, the variables whose name starts with a tool's own prefix and not `UV_CACHE_DIR`. A proof asks it for UV_, PYTEST_, PYTHON, BUN_, NODE_, DART_, FLUTTER_ and PUB_, and for each variable that the gate's command or package script names.
Decision, limits that the gate store has too: an ignored file or another variable that only the test reads, the content of a submodule beyond its commit, a Python package that uv built here, which counts by name and version, and, in a project with no Flutter SDK package, a program that is a small start script, which names only itself. The CI suite still runs each test at the head.
Decision, the key is computed before and after the run; the result is kept only when both are equal.
Decision, the run at the head under CI ownership: it reads the whole checkout, so its result has its own key over each file that Git lists but the plans (the file rule of `listed_files`), with the commit of each submodule. The names come from the listing that the check already holds (`held_listing`); with none held, no head result is kept. A test that reads a plan file is not run again for a plan edit.
Decision, the closed table: key complete and entry found → the result is used; key complete and no entry, or a corrupt or foreign one → the proofs run, and the result is kept when each proof of the group is proved and the key is still the same; key not complete → the proofs run and nothing is kept; all else exactly as on the base.
Decision, CI: each job of a pull request runs the hook code of that pull request, so its author can write the folder; the base branch gets the folder of the merged pull request. The same people write the kept security and freshness gate results in the same folder, with the same hook digest and age limit, so a kept proof in CI is no weaker than a kept gate result. A runner that names its own kept folder gives it only when a gate of the same check asked for it; else the check keeps no proof, as asking would start a process.

## Acceptance + steps

- [ ] Logic: the time of one proof, split into tree, setup and test, is measured for each language that this machine can run, two forced runs each (brief, part 1) → N/A — a measurement; the table is in Verification
- [ ] Regression: Two equal checks in a row: the second starts no proof tree and no test, and reports the same proofs as proved. (brief, acceptance) → `tests/test_proof_kept.py::test_a_second_equal_check_starts_nothing`; fixed files `.hooks/proof_owner.py` and `.hooks/regression_red.py`
- [ ] Logic: Both paths of `check_regressions` use the store. Every printed verdict for a first run is as on the base. (brief, acceptance) → `tests/test_proof_kept.py::test_a_second_equal_check_starts_nothing`, and `tests/test_regression_owed.py` and `tests/test_proof_owner.py` pass with no changed expectation
- [ ] Logic: One generated table: for each key part, change only that part between two checks, and the proof runs again. Parts for Python, Bun and Dart: hook code, the commit before the fix, each overlaid path with its content, mode or deletion, the target (path, node, files), the test inside a fixed file, the gate's command and package folder, lockfile content, settings files, installed packages, patches, Dart records and generated files, the runtime program, the system, the machine type, and each environment name that the rule reads. Flutter: open, it uses the Dart rows with another program (brief, acceptance) → `tests/test_proof_kept.py::test_each_changed_input_runs_the_proof_again`
- [ ] Logic: a first run and a run with a changed input start exactly as many processes as on the base, and a kept proof starts 3 processes: the parent of the fix, the diff and the file list (ruling, rule K and its table) → `tests/test_proof_kept.py::test_a_check_starts_no_process_for_its_key`, and the unchanged counts 6, 11 and 12 in `tests/test_regression_owed.py::test_local_proof_keeps_its_output_and_starts` and `tests/test_failure_recap.py::test_a_clean_run_keeps_its_output_and_starts`
- [ ] Logic: a proof is kept only when each lock entry is a pinned registry entry or a covered path entry, and a covered path package keeps the result (repair 1, rule K for packages) → `tests/test_proof_packages.py::test_only_a_closed_lock_entry_keeps_the_result`
- [ ] Logic: an install that the lock does not name, and each near miss of a lock form, keeps no result (repair 1, rule K for packages, 3 and 4) → `tests/test_proof_packages.py::test_an_install_that_the_lock_does_not_name_keeps_no_result`
- [ ] Logic: a package outside the checkout keeps no result when the real `dart pub get` or `bun install` wrote it (repair 1, the two review findings) → `tests/test_proof_packages.py::test_a_package_outside_that_the_real_tool_installs_keeps_no_result`
- [ ] Logic: a Flutter SDK package keeps the result for the version and revision of its SDK, and another version or revision runs the proof again (rule K3) → `tests/test_proof_packages.py::test_a_flutter_sdk_package_keeps_the_result` and `tests/test_proof_packages.py::test_another_flutter_sdk_runs_the_proof_again`
- [ ] Logic: an SDK that the key cannot name keeps no result (rule K3) → `tests/test_proof_packages.py::test_an_unnamed_flutter_sdk_keeps_no_result`
- [ ] Logic: a check reads the SDK's two files once (rule K3, the cost) → `tests/test_proof_packages.py::test_a_check_reads_the_flutter_sdk_once`
- [ ] Logic: a project with SDK packages keeps the result only when the started program is the SDK of the record (rule K4) → `tests/test_proof_packages.py::test_only_the_sdk_of_the_record_as_the_started_program_keeps_the_result`
- [ ] Logic: the run starts the path that the key read (rule K4, point 1) → `tests/test_proof_packages.py::test_the_run_starts_the_path_that_the_key_read` and `tests/test_proof_packages.py::test_a_program_that_is_not_found_keeps_its_name`
- [ ] Logic: a project with no SDK package names the program that it starts (rule K4, point 1) → `tests/test_proof_packages.py::test_a_project_with_no_sdk_package_names_the_program_that_it_starts`
- [ ] Logic: an install during the run keeps no result (builder decision, the key before and after) → `tests/test_proof_kept.py::test_an_install_during_the_run_keeps_no_result`
- [ ] Logic: under CI ownership a test that fails at the head starts only itself, as on the base (ruling, rule K) → `tests/test_proof_kept.py::test_a_failing_head_starts_only_its_test`
- [ ] Logic: `environment_values` of `.hooks/gate_cache.py` is the one environment rule, and a changed variable outside the rule keeps the result (ruling, rule K, point 4) → `tests/test_proof_kept.py::test_no_changed_input_keeps_the_result`, and `tests/test_gate_cache.py` passes with no changed expectation
- [ ] Logic: a commit that changes no input keeps the result; an amend that changes only the plan text keeps it; a corrupt or foreign entry runs the proof. (brief, acceptance) → `tests/test_proof_kept.py::test_no_changed_input_keeps_the_result` and `tests/test_proof_kept.py::test_a_corrupt_or_foreign_entry_runs_the_proof`
- [ ] Logic: A planted wrong row (its test passes before the fix) fails in the first and in each later check. (brief, acceptance) → `tests/test_proof_kept.py::test_a_wrong_row_fails_in_each_check`
- [ ] Logic: A failed, owed or unfinished proof is never kept and always runs again. The proofs of one group are kept together, and an input that changes during the run keeps nothing (brief, part 3) → `tests/test_proof_kept.py::test_only_a_proved_result_is_kept` and `tests/test_proof_kept.py::test_an_owed_proof_runs_again`
- [ ] Logic: under CI ownership a changed checkout runs the head test again and keeps the proof, and a plan amend starts nothing (builder decision on the head key) → `tests/test_proof_kept.py::test_a_changed_checkout_runs_the_head_test_and_keeps_the_proof` and `tests/test_proof_kept.py::test_a_plan_amend_starts_no_test_under_ci_ownership`
- [ ] Logic: An input with no part means that the language keeps no result. A Swift proof keeps no result, and so does a package outside the checkout (brief, part 2) → `tests/test_proof_kept.py::test_an_unnamed_input_keeps_no_result`
- [ ] Regression: The count line still counts each proof one time. It says how many of the proved ones come from an earlier check. A run with no kept result prints the base text. (brief, part 4) → `tests/test_proof_kept.py::test_the_count_line_names_kept_proofs`; fixed file `.hooks/run_recap.py`
- [ ] Regression: Rank one time for each candidate. Two owed candidates of one Bun gate read `package.json` no more often than the first ranking needs (#1649; brief, part 5) → `tests/test_proof_kept.py::test_owed_candidates_rank_each_gate_once`; fixed file `.hooks/regression_red.py`
- [ ] Logic: The Stop hook and the push hook start no proof, and do no more work than on the base (brief, limits; #1634, "No hook gets slower.") → `tests/test_regression_red.py::test_pre_fix_red_check_runs_only_in_full_check_and_ci`, and `hook_work.py --base origin/develop` in Verification
- [ ] Logic: a kept proof in CI is no weaker than a kept gate result (brief, limits: "If you cannot show it, CI does not read kept proofs.") → N/A — an argument, in the CI decision above
- [ ] Logic: No new option turns the store off or on. No file passes 1,000. No new module unless `proof_owner.py` cannot hold it. (brief, limits) → N/A — read from the diff and the line counts in Verification

## Baseline + execution

Result: Passed
Evidence: On the branch point `aa1445486`, `tests/test_proof_owner.py`, `tests/test_regression_owed.py`, `tests/test_regression_red.py` and `tests/test_regression_red_cases.py` gave 153 passed, exit 0.
Execution: One builder. The plan, the second reader, the test commits (red on the plan commit), then one fix commit for each part, then static, quick and the rest shard once. The coordinator runs the review, push and delivery.

## Risks + recovery

- An input that no part names could keep an old result. The limits are the ones of the gate store, and an entry ends after 14 days (`MAX_AGE_SECONDS` in `.hooks/gate_cache.py`). Recovery: delete the gate-cache folder; each proof then runs again.
- A rebase gives the commit before the fix a new ID, so each proof runs again; an amend of the fix commit does the same for a test inside a fixed file. That costs time and never a verdict.
- In a project with no Flutter SDK package, a Dart program that is a start script names only itself, so a new SDK behind it is seen first in the package records that its `pub get` writes. A project with an SDK package sees a new SDK by its version and revision. After an SDK upgrade such a project keeps no proof until a `flutter` command writes the version file again. Recovery: as above.
- A start script with no first line, or whose interpreter is missing, cannot start by its path; before this change the system tried the next folder of `PATH`. Recovery: give the script its first line.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: One proof on the base, two forced runs for each language, in the table below. The test is almost all of the time, so the build goes on. With the store, a check with the result kept took 0.01 to 0.04 s for its group in each language, the key included; the key alone took 0.007 to 0.029 s. Swift: not measured, this machine has no Swift. On the base code the test commit gave 106 failed and 16 passed, each regression row red on its own assertion; with the fixes 124 passed. Review round 1 found two package forms outside the key; before the repair 34 rows of the package table failed, and then all 189 tests passed. For rule K3, 7 SDK rows failed first, and then all 211 tests passed; for rule K4, 43 rows failed first, and now all 291 tests pass; a real Flutter proof took 5.7 s in the first check and 0.02 s in the next, the key included. Process starts of one check: a first run and a changed input 6, a kept proof 3; under CI ownership 7 and 3, and 1 when the test fails at the head. The two flows with 11 and 12 starts take 8 and 9 with the proof kept. Key cost at real size: 0.05 to 0.10 s for 2,000 generated Dart files, and 0.15 s for the checkout of this repository (4,040 files), one time in a check and one time more when a head result is new. The three regression rows of this plan, run by the production code under CI ownership: 3 proved with 51 starts, then 3 proved from an earlier check with 6. `hook_work.py --base origin/develop`: for stop, pre-push, session, guard and guard-sibling the head counts are at or below the base and the CPU time is inside the control band; stop starts 41 processes and pre-push 78 on both sides. A first run of stop and pre-push gave no verdict, as its temp folder held no tools; the second run gave the verdict. Line counts: `proof_owner.py` 930, `regression_js_dart.py` 563, `regression_red.py` 980, `gate_cache.py` 671, `gate_times.py` 322, `run_recap.py` 178.
E2E: N/A — no user journey; the acceptance tests run the real check end with real Git, pytest and Bun.
Real service: N/A — no outside service called.
AI calls: N/A — no model call.
Retro: Two escaped gaps from develop, each now caught by a test that failed there: a proved proof ran again in each check, and an owed candidate ranked each gate two times. The regression tests are the prevention; no new rule text and no new check. The first key started 9 more processes in each first run, and three existing counts stopped it; the key now reads files and shares the two Git answers of the run. The first package readers listed the bad forms, so an unknown form passed the review's probe; they now list the two good forms.

| Language | Run | Total s | Tree s | Setup s | Test s |
| --- | --- | --- | --- | --- | --- |
| Python | 1 | 0.35 | 0.00 | 0.00 | 0.28 |
| Python | 2 | 0.27 | 0.00 | 0.00 | 0.26 |
| Javascript | 1 | 0.01 | 0.00 | 0.00 | 0.01 |
| Javascript | 2 | 0.01 | 0.00 | 0.00 | 0.01 |
| Dart | 1 | 4.80 | 0.01 | 0.01 | 4.79 |
| Dart | 2 | 5.83 | 0.01 | 0.00 | 5.82 |
| Flutter | 1 | 21.15 | 0.02 | 0.00 | 21.13 |
| Flutter | 2 | 8.91 | 0.01 | 0.02 | 8.87 |

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
