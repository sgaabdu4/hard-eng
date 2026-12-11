# Real-clock tests, an hourly bump job, a stale Trello coordinator, and plan-free version bumps

Status: Complete

## Outcome + scope

Issues #904, #906 and #917 are fixed on one branch. The full check fails a test file that reads the real clock with no fake for that test. An hourly CI job runs each freshness gate's automatic steps and opens or updates one bump PR. The Trello `check` refuses a worktree or older hooks. It lists merged cards still in Doing. It cannot report healthy while the error tracker holds unresolved issues. A dependency bump needs no plan and no `challenge`, from anyone. In a bump, every file is a manifest or lock, and only versions move. Hard Eng's own tests no longer read the real clock. This branch also holds the skill pin freshness gate and the bump job's pin moves. The local stack and official skills plans cite those tests. Non-goals: weaker freshness gates, and plugin MCP files in the bump exemption.
Journeys: N/A — Hard Eng has no app screens; the change is checks, a CI workflow and a skill script.

## Sources + coverage

Sources: issue #904 body, read in full; issue #906 body, read in full; issue #917 body, read in full
Reviewer: A second reader read only the three issues and this plan. It found 9 source items with no row, 9 rows whose line did not fully prove the item, and 2 acceptance lines that carried a plan rule. Repaired: rows for the outside rule file and old model, the bot, removed packages and fields, the bump job PR, "the moment", the strict gate and the CI gates; Proposal rows for the clock-read scope, the hourly schedule, the stale-checkout guard, the card sent back to Doing, the bump job files that still need a plan, the submodule exemption and the manifest-edit cost; acceptance words now name the refusal text, the exit code, the open checklist items and the listed tracker issues. Declined: the bump workflow written only beside a freshness gate, the job failing on a by-hand step and the tracker token stop, since they follow from the source rules; near misses for each manifest pair, since the source asks only for the no-plan pass per pair; the skill pin gate in the Outcome, which the local stack and official skills plans cover.
Deliverables: None

- #904 fix 1: a test file that reads the real clock with no fake clock fails: In scope — Real clock reads without a fake fail in Dart, TypeScript and Python
- #904 acceptance: with a fake clock it passes: In scope — Fake clocks and injected fixed times pass
- #904 what counts as a fake and a clock read: Proposal — a fake counts only for its own test, fixtures, hooks, class and top-level setting; monotonic timers are not clock reads; aliased imports are not found; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #904 fix 2: a scheduled job opens the bump PR once a version passes the cutoff: In scope — Due releases are bumped in one run and listed
- #904 fix 2: "the moment" a version passes the cutoff: Proposal — the job runs hourly at minute 7, so a bump can wait up to an hour; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #904 fix 2: the gate stays as strict as now: In scope — The freshness gate is unchanged
- #904 acceptance: one PR that bumps every newly allowed version: In scope — Due releases are bumped in one run and listed
- #904 acceptance: no PR when nothing is due: In scope — Publish opens one PR only when a bump changed files
- #906 problem: a coordinator ran from an old worktree with an outside rule file and an old model: Proposal — no check reads which rule file or model a coordinator follows; the stale-checkout refusals are the guard; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #906 fix 1: `check` refuses to run from a worktree: In scope — `check` refuses to run from a worktree
- #906 fix 1: `check` refuses when the `.hooks` revision is older than the base branch's: In scope — `check` refuses hooks older than the base branch
- #906 fix 2: `check` lists every card in Doing whose PR merged over an hour ago, with open checklist items: In scope — `check` lists cards in Doing whose PR merged over an hour ago
- #906 fix 2: "every card": Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); not built in this PR; the issue stays open for the next PR
- #906 fix 3: the health step prints the unresolved error total and cannot report clean above zero: In scope — Unresolved tracker issues are listed and block a healthy report
- #917 a dependency bump needs no plan, from a person, an agent or the bump job: In scope — A version-only bump needs no plan from anyone
- #917 the verified dependency bot, the only exemption today: In scope — A version-only bump needs no plan from anyone
- #917 acceptance: a fixture PR from the scheduled bump job passes with no plan: Proposal — a bump job PR that moves a plugin MCP file or a `SOURCE.json` still needs a plan; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #917 a skill submodule pointer or Marionette MCP pin beside a bump: Proposal — it needs no plan, though it is not a manifest or lock file; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #917 a dependency bump needs no `challenge` before push: In scope — A bump pushes with no challenge record
- #917 every CI gate stays: In scope — No CI gate is skipped for a bump
- #917 near miss: a bump that adds or removes a package, a script, a field or a setting, or also edits a source file, needs a plan: In scope — A bump that adds, removes or touches more still needs a plan
- #917 the same rule for `pubspec`, `pyproject`/`uv.lock` and `Cargo`: In scope — A version-only bump needs no plan from anyone
- #917 no added time on the push path for changes that are not bumps: In scope — A change with a file that holds no pin reads no file
- #917 a manifest edit that is not a bump: Proposal — it pays about 10 ms to read the old manifest and lock; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Repository context

Owners: `.hooks/real_clock.py` and `.hooks/clock_scope.py` (#904 fix 1, in `whole_project.validate_whole_project`, full check only), `.hooks/dependency_bump.py` and `write_bump_workflow` in `ci_setup.configure_github_ci` (#904 fix 2), `.github/workflows/hard-eng-bump.yml` and `update.py` `INSTALLED_FILES`, `trello-coordinator/scripts/trello_board/health.py` (#906), `.hooks/dependency_versions.py` and `change_size.dependency_bump_needs_no_plan` (#917, replaces `dependency_bot_needs_no_plan`), `tests/conftest.py` (fixed clocks and the `own_temporary` fixture).
Same cause: #917 replaces the bot-only exemption `change_size.dependency_bot_needs_no_plan`; its two bot tests were removed, and `features/ci-friction-and-hotpaths/PLAN.md` now points at the two new tests. #904: Hard Eng's own tests read the real clock in 22 places in 14 files; all now use fixed times or a frozen clock. `features/trello-coordinator/PLAN.md` named a test that an earlier commit removed; its row now names `test_config_takes_timing_overrides_and_refuses_retired_fields`.
Single source: `line_starts` and `PYTHON_LITERALS` moved to `source_scan`; `MCP_FILES` and `SKILL_SUBMODULES` moved to `project_files`, read by `mcp_setup`, `dependency_bump`, `source_pins`, `change_size` and `dependency_versions`. The bump step text keeps "Run `…` in a separate PR first (baseline repair)." from the freshness gate.

## Decisions + authorization

Blockers: None
Handoff: Approval
Real-service accounts: the person, this session: "you choose for pr 936 and i give permission". Chosen: the person's Sentry organization for the read-only unresolved issue count, and a new private test repository, `sgaabdu4/hard-eng-bump-proof`, for the bump job's PR create and body edit.
Authority: "feel free to use opsu 5.5 as subagents etc and then let's get this all done and fixed in parallel and released asap pls" (the person, this session)

## Acceptance + steps

- [x] Real clock reads without a fake fail in Dart, TypeScript and Python (red: DID NOT RAISE, then green) → `tests/test_real_clock.py::test_real_clock_reads_without_a_fake_fail_in_dart_typescript_and_python`
- [x] Fake clocks and injected fixed times pass: fixed `DateTime`, `new Date(args)`, `datetime(...)`, reads in strings and comments, `performance.now`, `time.monotonic`, `time.localtime(stamp)`, non-test files; a fake covers only its own test, fixtures, hooks, class and top-level setting → `tests/test_real_clock.py::test_fake_clocks_and_injected_fixed_times_pass`
- [x] Hard Eng's own tests hold no raw clock read; the day-old temp sweep test uses its own temp folder (40 of 40 beside a looping real sweep and a second copy) → `tests/test_update_runner.py::test_update_sweeps_day_old_hard_eng_temporary_directories`
- [x] Setup writes the bump workflow only beside a freshness gate (red without the `ci_setup` call; the mise token rule red on the first writer) → N/A — removed with the scheduled bump job in #990; `tests/test_dependency_bump.py::test_setup_deletes_the_old_scheduled_bump_workflow` proves setup now deletes the file
- [x] Due releases are bumped in one run and listed; nothing due bumps nothing → `tests/test_dependency_bump.py::test_due_releases_are_bumped_in_one_run_and_listed` + `tests/test_dependency_bump.py::test_nothing_due_bumps_nothing`
- [x] A step that needs a person fails the job → `tests/test_dependency_bump.py::test_a_step_that_needs_a_person_fails_the_job`
- [x] Publish opens one PR only when a bump changed files; an open PR is updated, not opened again → N/A — removed with the scheduled bump job in #990; no job opens a PR now
- [x] The bump PR text passes the PR text check → N/A — removed with the scheduled bump job in #990; no job writes a PR text now
- [x] `check` refuses to run from a worktree, with "not in a worktree" in its error → `tests/test_trello_coordinator.py::test_secrets_file_must_be_ignored_and_is_found_from_a_worktree`
- [x] `check` refuses hooks older than the base branch: exit 1 and ".hooks in this checkout is older than on origin/main" (red: 8 failed with the check wiring removed; green: 8 passed) → `tests/test_trello_health.py::test_check_refuses_hooks_older_than_the_base_branch`
- [x] `check` lists cards in Doing whose PR merged over an hour ago, each with its open checklist items; a card sent back to Doing after the merge is skipped (Reader find: red, card listed; green) → `tests/test_trello_health.py::test_check_lists_cards_in_doing_whose_pr_merged_over_an_hour_ago`
- [x] Unresolved tracker issues are listed and block a healthy report; a quiet board is healthy and says no tracker is named → `tests/test_trello_health.py::test_unresolved_tracker_issues_block_a_healthy_report` + `tests/test_trello_health.py::test_a_quiet_board_is_healthy_and_says_no_tracker_is_named`
- [x] A named tracker without its token stops `check`; an unreadable tracker is listed and never healthy → `tests/test_trello_health.py::test_a_named_tracker_without_its_token_stops_check` + `tests/test_trello_health.py::test_an_unreadable_tracker_is_listed_and_never_healthy`
- [x] A tracker page read drops the token on a redirect to another host (red: the token reached the second host; green) → `tests/test_trello_health.py::test_a_tracker_page_reads_rows_and_next_link_and_a_redirect_to_another_host_drops_the_token`
- [x] The health reference names every health field → `tests/test_trello_health.py::test_the_health_reference_names_every_health_field`
- [x] The freshness gate is unchanged: the bump job runs each gate's own automatic steps and leaves the gate as it is → N/A — not checked by a test; the bump job runs the gates as the gate runner does and takes only their automatic steps; this branch also adds the skill pin gate and moves step text into `freshness.failure_text`
- [x] No CI gate is skipped for a bump: the change edits only the plan rule → N/A — not checked by a test; `change_size.dependency_bump_needs_no_plan` decides only whether a plan is needed, and the push review asks only for an edited Complete plan
- [x] A version-only bump needs no plan from anyone, for `package.json`, `pubspec.yaml`, `pyproject.toml`/`uv.lock` and `Cargo.toml` with their locks (5 bump rows red first) → `tests/test_dependency_versions.py::test_a_version_only_bump_needs_no_plan_from_anyone`
- [x] A bump that adds, removes or touches more still needs a plan: an added package, a script line, a source file, an npm alias, a git source → `tests/test_dependency_versions.py::test_a_bump_that_adds_removes_or_touches_more_still_needs_a_plan`
- [x] A bump pushes with no challenge record → `tests/test_dependency_versions.py::test_a_bump_pushes_with_no_challenge_record`
- [x] A skill submodule move beside a bump needs no plan unless a source file moves too (new pass rows red first) → `tests/test_dependency_versions.py::test_a_skill_submodule_move_beside_a_bump_needs_no_plan_unless_a_source_file_moves_too`
- [x] A change with a file that holds no pin reads no file (the first three rows red on the old first look) → `tests/test_dependency_versions.py::test_a_change_with_a_file_that_holds_no_pin_reads_no_file`

## Baseline + execution

Result: Passed
Evidence: Base CI: the Hard Eng push run on develop 04746196d passed (https://github.com/sgaabdu4/hard-eng/actions/runs/47731115506). The notes record no separate starting run. On the shared base, the new clock check found 22 real-clock reads in 14 of Hard Eng's own test files; the first commit fixed them. `tests/test_shards.py` needs pytest-xdist, which this venv lacks, on the base too.
Execution: one builder; the clock fixes in tests first, then the clock check and the bump job. Then the Trello health step, the skill pin gate and the plan line repair. Then the temp sweep fix, then #917.

## Risks + recovery

- A PR opened with `GITHUB_TOKEN` starts no workflow runs. The job uses the `HARD_ENG_BUMP_TOKEN` secret when set; without it the PR waits for a person.
- A uv failure can mix automatic and by-hand steps; the job then stops before publish, so pin moves wait too.
- After each update-PR merge, the next check refuses until the owner pulls.
- Recovery: revert the commits; remove `.github/workflows/hard-eng-bump.yml`.

Rule text checks before review: recorded once for all rule text of this branch in `features/agent-turns/PLAN.md` (Risks + recovery).

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Real projects (scratch clones, read only), clock check: a Flutter app 48 hits in 15 files, a Flutter monorepo 23 in 14, a TypeScript and Deno web app 14 in 9, a Python CLI 0, a large mixed monorepo 478 in 227, this repository 22 in 14 before its fix; every sampled hit judged real, no false hits found. These counts came before a later refactor; the clones were removed. Clock check on the large monorepo (2,897 test files): 2.0 s first version, 0.4 to 0.7 s after. `source_scan` timing, 30 interleaved runs x 2 rounds, same output: base 391.5 / new 389.5 ms, base 364.7 / new 364.2 ms. `real_clock` import 19.5 ms against 19.9 ms before the last round. Bump workflow: actionlint 0 and zizmor 1.33.1 0 findings on the generated file. #917 timing, compiled, caller loaded, 20 alternating runs, median: a `.vscode` change 2.429 ms base against 0.023 ms new, `.gitignore` 2.562 / 0.027, `package.json` with `.vscode` 2.371 / 0.028, `package.json` with a source file 2.429 / 0.026, all with no module loaded; a `package.json` script edit 2.309 / 12.753 ms (only `dependency_versions` loaded; the cost of the feature). `validate_plans` on a non-bump change, 30 alternating fresh processes: 633.1 ms base, 619.0 ms new. Focused tests on the final content (33 files naming a changed module): 360 + 566 + 267 passed; one adoption case failed once because a fold moved HEAD during the run, and passed 2 of 2 alone. Static gates 17 of 17; hot-paths 0; Semgrep performance 0 on the 6 changed hook files. Complete check (`--base origin/develop`): exit 0, 19 gates; performance, tests and security left to CI by the repository setting. Readers on the Trello rule text: 28 rounds; round 28 quoted nothing. No hook loads `ci_usage.py`. One autouse `own_temporary` fixture in `tests/conftest.py` gives every test its own temp folder beside `tmp_path`; 9 fixture files 219 passed. Not checked: which date GitHub's `until` compares; plugin MCP files that the bump job writes are not in the plan exemption; a real Trello board and a real Sentry project; a real bump PR on GitHub.
E2E: N/A — check, workflow writer and script behavior, proved by focused tests with stub `gh`, stub `bun` and local servers.
Real service: Passed — Sentry API and GitHub, on the accounts the person approved (Decisions). Sentry, read only: `unresolved_issues` with its real page fetch counted every project of the organization; all 13 counts equal Sentry's own `issues-count` total (names hashed in the run log). GitHub: `dependency_bump.py publish` from this branch's `.hooks` ran three times in the test repository, each from a fresh `main` as the hourly job does: run 1 opened bump PR #1 and pushed its branch; run 2, the same bump, pushed nothing (the branch head stayed 16ceb84) and printed that the open PR holds it; run 3, a new bump, pushed 0028bb2 and edited the PR body to the new step. The test PR was then closed and its branch deleted; the test repository stays private for later proofs. Also ran live: the Trello and GitHub reads behind `mergedInDoing` on the approved test board, with no state save and the client in dry run (48 cards, merged PRs read, 0 merged cards in Doing, 0 planned writes, the board checkout unchanged); the GitHub compare calls of the skill pin gate (nothing due on this repository; an older pin of one skill failed with a step the job parses).
AI calls: N/A — no AI or paid-media call.
Retro: Hard Eng's own tests read the real clock in 22 places → `tests/test_real_clock.py::test_real_clock_reads_without_a_fake_fail_in_dart_typescript_and_python` now runs on this repository's full check. `update.py` `INSTALLED_FILES` lacked the bump workflow, so 5 update tests failed → added in the bump commit. The bump step lacked `GITHUB_TOKEN` for mise and failed the mise token rule → removed with the scheduled bump job in #990. The types gate inside `check` found 7 errors that a standalone run missed → run the gate's own types command. A test passed only because real time moved → its comment age moved from 24 to 25 hours. A binary lock read crashed the bump check (advisor correction) → the binary lock row in `tests/test_dependency_versions.py::test_a_version_only_bump_needs_no_plan_from_anyone`.

Review declined: .hooks/dependency_bump.py:117 the local bump loads every group and can move packages that the failing PR did not report :: the bump moves each dependency past the freshness cutoff, which every PR is told to move anyway; scoping it needs a new option, and the owner banned new options for #990
Review declined: .hooks/freshness.py:290 the local command needs a steps file :: the command's own steps argument is unchanged and the owner named it in the hint; dropping it needs a new mode
Review declined: features/ci-hygiene/PLAN.md:7 features/ci-hygiene/PLAN.md:61 features/ci-hygiene/PLAN.md:71 features/bump-keeps-setup-steps/PLAN.md:7 features/local-stack/PLAN.md:122 features/official-skills/PLAN.md:55 features/silent-fails/PLAN.md:7 outcome text of completed plans still names the scheduled job :: a completed plan records what shipped then; each acceptance row of the removed job now names the #990 removal as its reason

Delivery target: Merge
Delivery: Pending — required remote proof.
