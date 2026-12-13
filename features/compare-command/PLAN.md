# A resumable real-project comparison command

Status: Complete

## Outcome + scope

`uv run python project_compare.py --base <ref> --head <ref> --projects <list file> --out <folder>` compares two Hard Eng revisions on real installed projects so branches no longer copy comparison scripts by hand (#1054). The list file and output folder sit outside the checkout; the list holds one line per project: its local path, a tab, and its base branch. For each line, in order, the command resolves the project's base branch tip (the commit keying the result) and runs two sides, base and head. Each side runs in a sealed copy started from the base branch tip on a separate `hard-eng/update` branch with local `origin/<base>` and no remote; installs the side's built tree through `update.install_revision` in a child process; rewrites `.hooks/hard-eng-source.json["revision"]` to the real Hard Eng commit SHA; and runs `check --base <base commit>` offline with local-mirror `sitecustomize.py`, stubbed CLI tools, no GitHub token, and dead proxy environment variables. Each Hard Eng tree (base, head, and each project's installed revision) is built once and cached by its Git tree hash via atomic temp-write-and-rename with no lock and no queue. Each project gets one atomically renamed result file named by the base tree, the head tree, and the project's base commit, landing in one fixed-table row (`not run` > `new failure` > `new pass` > `text only` > `same`). A second run resumes at the first project without a complete result and reruns any project whose base commit moved. When every project has a result, the command writes a done record last with each row's count. It is a single root script beside `hook_work.py` under 1,000 lines: projects do not install it, no `.hooks/` file changes, and no always-loaded rule or skill text changes. Non-goals: CI impact listing, whole-project pass, push-findings parse, concurrent sides/projects, and disk-space wait loops (all Later rows below).
Journeys: N/A — a command-line tool whose output is files; no user screen.

## Sources + coverage

Sources: hard-eng issue #1054 with its triage comment of 12 Dec 2026, read in full; the coordinator's message of 2026-12-13 and build brief, read in full; the common builder brief, read in full; the prior external comparison scripts (tree build, sealed replay, install, local-mirror sitecustomize, two-side loop, and result comparison), read in full.
Reviewer: Second reader on Draft bc8cb5710 found 10 gaps (missing Coordinator reuse and sealed-copy rows, missing offline revision rewrite and sitecustomize mirror, underspecified base-branch copy setup, missed `FAIL <gate>: ... @ <path>` format, partial fixture and privacy proof, mis-mapped 12 Dec triage and missing no-always-loaded-text check, missing command-shape row and scaffold test, unproposed and contradictory missing-revision and table-precedence rules, overbuilt concurrency/fleet-run/review-loop scope, and unfilled Reviewer/pending baseline); all 10 are repaired in this Ready plan.
Deliverables: None

- #1054 a command takes a base, a head and a project list kept outside the repository: In scope — given a base, a head and a project list outside the checkout, the command runs both sides from each project's base branch tip on a separate hard-eng/update branch and writes one result per project, named by the base tree, the head tree and the project's base commit
- #1054 each Hard Eng tree is built once, cached by tree hash: In scope — each Hard Eng tree is built once per tree hash
- #1054 one result per project keyed by base tree, head tree and project head: In scope — writes one result per project, named by the base tree, the head tree and the project's base commit
- #1054 rows are classified into a fixed table: In scope — each project lands in one row of the fixed table
- #1054 a run resumes from the first missing result: In scope — a second run starts at the first project with no result
- #1054 a done record: In scope — the done record is written last
- #1054 no lock and no queue: In scope — trees and results are written under a temporary name and renamed into place with no lock and no queue
- #1054 project names and output stay out of tracked files; a sealed fixture list proves it: In scope — a list or an output folder inside the checkout is refused, and a run on a sealed fixture list leaves git status --porcelain clean with no real project names, paths or SHAs in tracked files
- #1054 triage of 12 Dec: small base scope and no added hook work: In scope — the command is a single root script under 1,000 lines with no .hooks file changes
- #1054 triage of 12 Dec: no always-loaded text: In scope — no always-loaded rule or skill text changes
- Coordinator: command shape (root script project_compare.py beside hook_work.py instead of hard-eng.py subcommand or .hooks script): In scope — project_compare.py sits at the repository root beside hook_work.py, projects do not install it, and no .hooks file changes
- Coordinator: reuse the old scripts' working replay and offline install path: In scope — each side installs with its own built tree in a child process, rewrites .hooks/hard-eng-source.json revision to the real commit SHA, and runs check --base offline with local-mirror sitecustomize.py and dead proxy env
- Coordinator: follow the sealed audit-copy rules: In scope — each side runs in a sealed copy with no remote, local origin/<base>, stub gh, codex, claude, agy and glab first on PATH, no GitHub token, dead proxy env, and its own temporary folder removed after the side
- Common brief: public repo — never write client or project names, local paths of other projects or their SHAs in tracked files: In scope — a list or an output folder inside the checkout is refused, and a run on a sealed fixture list leaves git status --porcelain clean with no real project names, paths or SHAs in tracked files
- Missing-revision handling: Proposal — missing --base or --head (or their skill submodule pins) stops up front without fetching, while a single project's missing installed revision (or its pin) lands only that project in not run; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Fixed table buckets and precedence: Proposal — five rows in strict precedence order: not run > new failure > new pass > text only > same; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Old scripts: the CI impact listing, the whole-project pass and the push-findings parse: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Old scripts: two sides or two projects at once, and waits for free disk space: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `project_compare.py` (new, at the repository root beside `hook_work.py`: list parsing, checkout-boundary check, tree-hash cache, sealed copy replay, revision rewrite, offline `sitecustomize.py`, result classification, resume, and done record), `hard-eng.gates.json` (root script entries matching `hook_work.py` across sources, format, lint, complexity, annotations, types, dead-code, duplicates, and security), `tests/test_project_compare.py` (new). Read only: `.hooks/update.py` (`install_revision`, `scaffold_files`, `verified_revision`, `REPOSITORY`, `fetch_sources`), `hook_work.py` (root-script pattern, dead proxy constants, signal cleanup, and fake Hard Eng tree tests), `.hooks/gate_runner.py` (both `PASS`/`FAIL <gate> (...) @ <path>` and `FAIL <gate>: ... @ <path>` result lines).
Same cause: N/A — a new command; no existing behavior is broken.
Single source: `project_compare.py` owns comparison orchestration, tree caching, sealing, classification, and resume; installs delegate to each built tree's own `update.install_revision` in a child process and checks run the installed `.hooks/hard-eng.py check --base` directly so neither install nor check logic is copied.
Decision: a root script (`project_compare.py` beside `hook_work.py`) rather than a `hard-eng.py` subcommand or `.hooks/` file, so projects never install it and hooks gain zero work — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md line 12), 2026-12-13.
Decision: missing `--base`/`--head` stops up front without fetching, while a single project's missing installed revision lands only that project in `not run`, and table buckets follow `not run` > `new failure` > `new pass` > `text only` > `same` — coordinator build brief of 2026-12-13 under docs/adr/0003-the-codebase-is-the-agents-own.md line 12.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator build brief of 2026-12-13 instructing build of issue #1054 on fresh branch `feature/project-compare` from `origin/develop`, plan first with all 10 second-reader gap fixes, red tests first, implementation, gates, `challenge --local`, and PR into `develop` without merging.

## Acceptance + steps

- [x] Logic: given a base, a head and a project list outside the checkout, the command runs both sides from each project's base branch tip on a separate hard-eng/update branch and writes one result per project, named by the base tree, the head tree and the project's base commit (#1054; old replay.sh) → `tests/test_project_compare.py::test_each_project_gets_one_result_named_by_both_trees_and_its_base_commit`
- [x] Logic: each Hard Eng tree is built once per tree hash, also for two commits with the same tree, and the revision a project has installed is built as its previous tree (#1054) → `tests/test_project_compare.py::test_a_tree_is_built_once_per_tree_hash`
- [x] Logic: under Missing-revision handling, a missing --base or --head (or its skill submodule pin) stops up front with its name and fetches nothing, while a single project's missing installed revision (or pin) lands only that project in not run → `tests/test_project_compare.py::test_missing_revisions_stop_on_cli_refs_and_mark_project_not_run`
- [x] Logic: under Fixed table buckets and precedence, each project lands in one row of the fixed table (not run > new failure > new pass > text only > same), parsing both PASS/FAIL <gate> (...) @ <path> and FAIL <gate>: ... @ <path> (#1054) → `tests/test_project_compare.py::test_each_project_lands_in_one_row_of_the_fixed_table`
- [x] Logic: a second run starts at the first project with no result; a partial result does not count; a project whose head moved runs again (#1054) → `tests/test_project_compare.py::test_a_second_run_starts_at_the_first_missing_result`
- [x] Logic: the done record is written last, only when every project has a result, with the count of each row (#1054) → `tests/test_project_compare.py::test_the_done_record_is_written_last_with_each_row_count`
- [x] Logic: trees and results are written under a temporary name and renamed into place with no lock and no queue, so leftover temp writes never count as completed trees or results (#1054) → `tests/test_project_compare.py::test_temp_writes_rename_into_place_with_no_lock_or_queue`
- [x] Logic: a list or an output folder inside the checkout is refused, and a run on a sealed fixture list leaves git status --porcelain clean with no real project names, paths or SHAs in tracked files (#1054; common brief) → `tests/test_project_compare.py::test_a_list_or_output_inside_the_checkout_is_refused`
- [x] Logic: each side runs in a sealed copy with no remote, local origin/<base>, stub gh, codex, claude, agy and glab first on PATH, no GitHub token, dead proxy env, and its own temporary folder removed after the side (coordinator brief; old replay.sh) → `tests/test_project_compare.py::test_each_side_runs_in_a_sealed_copy_that_is_removed_after`
- [x] Logic: each side installs with its own built tree in a child process, rewrites .hooks/hard-eng-source.json revision to the real commit SHA, and runs check --base offline with local-mirror sitecustomize.py and dead proxy env (coordinator brief; old replay.sh and sitecustomize.py) → `tests/test_project_compare.py::test_each_side_installs_and_checks_offline_with_its_own_tree`
- [x] Logic: project_compare.py sits at the repository root beside hook_work.py, projects do not install it, and no .hooks file changes; the command is a single root script under 1,000 lines with no .hooks file changes (#1054 triage; coordinator brief) → `tests/test_project_compare.py::test_no_shipped_hook_file_is_the_project_compare_command`
- [x] Logic: no always-loaded rule or skill text changes (#1054 triage) → N/A — verified by `git diff --stat origin/develop -- .hooks AGENTS.md AGENTS.override.md CLAUDE.md .claude/rules .agents/skills` in Verification

## Baseline + execution

Result: Passed
Evidence: Base `origin/develop` `9f287dfd55921aaac11e71445c1a631b03db784f` (rebased onto `ced3b5187`) passed required GitHub CI checks `hard-eng` (all 12 test shards and `hard-eng-checks`) and `canary` (`completed / success`); local `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Ready` passed on the Ready plan commit.
Execution: One builder on `feature/project-compare` from `origin/develop` `9f287dfd5`: commit Ready plan first, commit failing tests in `tests/test_project_compare.py`, implement `project_compare.py` and register it in `hard-eng.gates.json` (proving with a sealed fixture list and clean `git status --porcelain`; no full-fleet real run on this busy Mac), run focused pytest, `ruff check`, `ruff format --check`, `pyrefly check`, `check --base origin/develop --plan-stage Complete`, and `challenge --local` (one first round plus one closing round on fixes), then open PR into `develop`.

## Risks + recovery

- A side can fill temporary disk space during builds or checks. Recovery: each side uses its own temporary folder and removes the copy and temp directory in `finally` (and on terminating signals) before the next side starts.
- An older Hard Eng tree's `update.py` expects network access to GitHub when checking an update. Recovery: `sitecustomize.py` redirects `update.REPOSITORY` and `update.fetch_sources` to the local Hard Eng repository and marks `update.verified_revision` true while dead proxy variables block outbound network access.

## ux_reference

N/A — command-line tool with no visible UI.

## Verification

Result: Passed
Evidence: Rebased on `origin/develop` `ced3b5187` (code commit `976360d93`). Red tests before code: `uv run --no-sync pytest -q -p no:cacheprovider tests/test_project_compare.py` failed at collection with `ModuleNotFoundError: No module named 'project_compare'` (exit 2). Green focused tests: `uv run --no-sync --with pytest-xdist pytest -q -p no:cacheprovider -n 4 --cov=project_compare --cov-report=term-missing tests/test_project_compare.py tests/test_gate_hygiene.py tests/test_gate_tools.py tests/test_hook_work.py::test_no_shipped_hook_file_is_the_hook_work_command` passed 138 tests in 43.94s (85% coverage on `project_compare.py`, 869 lines; `tests/test_project_compare.py`, 789 lines). Static: `ruff format --check`, `ruff check` (including complexity and annotations), `pyrefly check --check-unannotated-defs=true --min-severity info` (0 diagnostics), `vulture` (0 findings), and `semgrep scan --error --strict --config p/python --config .agents/skills/he/semgrep/performance.yaml project_compare.py tests/test_project_compare.py` (163 rules, 0 findings, 100% parsed). Diff boundary: `git diff --stat origin/develop -- .hooks AGENTS.md AGENTS.override.md CLAUDE.md .claude/rules .agents/skills` returned empty. No full-fleet real run on this busy Mac; proved with sealed fixture list.
Retro: Initial `tests/test_project_compare.py` reached 1,033 lines → extracted `cli_args` helper to stay under 1,000 lines (`HE-FILE-LENGTH`). Class-based `TypedDict` triggered `vulture` unused-variable hits → switched to functional `TypedDict(...)` (`vulture` gate). Importing `.hooks/update.py` in a sealed copy without `__pycache__/` in `.git/info/exclude` dirtied `git status --porcelain` → `prepare_sealed_copy` appends `__pycache__/` to `.git/info/exclude`, proved by `tests/test_project_compare.py::test_each_side_installs_and_checks_offline_with_its_own_tree`. Background `git maintenance` left `.git/objects/maintenance.lock` inside cached trees during parallel pytest → disabled `gc.auto=0` and `maintenance.auto=false` in `build_tree` and `GITCONFIG_BODY`, proved by `tests/test_project_compare.py::test_temp_writes_rename_into_place_with_no_lock_or_queue`.
E2E: N/A — no user journey; command-line tool proved by focused fixture tests.
Real service: N/A — sealed copies run offline and call no outside service.
AI calls: N/A — no AI call.

Delivery target: Merge
Delivery: Pending — required remote proof.
