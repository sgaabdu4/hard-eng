# Eliminate CI friction, batch git calls, and fix Hard Eng hot paths

Status: Complete

## Outcome + scope

Reduce multi-round-trip CI rejections and API rate limits across PR text and plan checks, fix verified hot-path bugs and sequential I/O in `.hooks/`, deduplicate shared utilities, and remove four test-only production wrappers. Non-goals: editing `.agents/skills/` prose or `.hooks/look.py`, or changing shipping merge semantics.

## Sources + coverage

Sources: N/A — the task scope and repository source code are the only sources.

## Repository context

Owners: `.hooks/pr_text.py`, `.hooks/ci_jobs.py`, `.hooks/ci_setup.py`, `.hooks/gate_runner.py`, `.hooks/deliver.py`, `.github/workflows/pr-text.yml`, `.github/hard-eng.yml`, `.github/workflows/hard-eng.yml`, `.github/workflows/canary.yml`, `.hooks/plans.py`, `.hooks/plan_runs.py`, `.hooks/plan_coverage.py`, `.hooks/change_size.py`, `.hooks/fallow_resolved.py`, `.hooks/deno_setup.py`, `.hooks/supabase_setup.py`, `.hooks/ui_proof.py`, `.hooks/ship_evidence.py`, `.hooks/freshness.py`, `.hooks/gitlab_tools.py`, `.hooks/coverage_sources.py`, `.hooks/project_files.py`, `.hooks/stale_updates.py`, `.hooks/update.py`, `.hooks/tool_setup.py`, `.hooks/local_ui_proof.py`, `.hooks/models.py`, `.hooks/challenge.py`, `.hooks/tidy_guards.py`, `.hooks/reports.py`, and `pyproject.toml`.
Same cause: checked all short-circuiting validators (`pr_text.py`, `plans.py`, `plan_runs.py`, `plan_coverage.py`), all `oven-sh/setup-bun` workflow and template steps plus workflow migrations, all sequential network/process loops in `.hooks/`, and all duplicate URL/file/git helpers across `.hooks/`.
Single source: `DEPENDENCY_BOTS` in `.hooks/pr_text.py` is reused by `.hooks/change_size.py`; `parallel_map`, `resolve_file_url`, `replace_file`, and `git_stdout` live canonically in `.hooks/project_files.py`; `pr-text` CLI argument parsing lives in `.hooks/ci_jobs.py`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — implementing PR A in an isolated worktree on branch `feat/ci-friction-and-hotpaths` without pushing or opening a PR.

## Acceptance + steps

- [x] `pr_text` reports all missing body sections, all long Mermaid labels, and UI evidence faults in one pass → `tests/test_pr_text.py::test_body_problem_reports_all_faults_and_long_labels_in_one_pass`, `tests/test_pr_text.py::test_remote_check_reports_both_text_faults_and_missing_pictures`
- [x] `pr-text --body-file` validates PR body and local UI rules without calling `gh` → `tests/test_pr_text.py::test_pr_text_command_checks_local_body_file_without_github_api`
- [x] `pr-text.yml` cancels stale PR text runs and skips `gh api` in `remove-claude-footer` when no Claude footer matches → `tests/test_pr_text.py::test_a_new_event_cancels_the_running_pr_text_job`, `tests/test_pr_text.py::test_remove_claude_footer_skips_gh_api_when_event_body_has_no_footer`
- [x] `oven-sh/setup-bun` steps pass `GITHUB_TOKEN` across templates, workflows, and migration → `tests/test_bootstrap_bun.py::test_setup_bun_passes_github_token_in_workflows_and_migration`
- [x] `plans` and `ux_proof` collect and report all validation faults in one pass → `tests/test_plan_runs.py::test_validate_plan_reports_all_missing_sections_and_fields_in_one_pass`, `tests/test_plan_runs.py::test_ux_proof_reports_all_missing_fields_in_one_pass`
- [x] Verified dependency bots are exempted from `PLAN.md` in CI only when all changed files are dependency manifests or lockfiles → `tests/test_plan_runs.py::test_dependency_bot_plan_exemption_in_ci`
- [x] `fallow_resolved`, `deno_setup`, and `supabase_setup` eliminate twin double-scans, per-file/per-candidate regex recompiles, and redundant URL parses → `tests/test_fallow_resolved.py::test_named_in_native_files_scans_non_twin_package_once_and_compiles_per_form`, `tests/test_deno_guards.py::test_workspace_member_manifests_precompiles_member_globs_once`, `tests/test_supabase_setup.py::test_supabase_url_validation_parses_each_url_once`
- [x] `ui_proof`, `freshness`, `gitlab_tools`, and `coverage_sources` parallelize I/O and cache/deduplicate repeated downloads and registry fetches → `tests/test_merged_ui_route.py::test_delivered_caches_after_downloads_and_checks_attachments_in_parallel`, `tests/test_freshness_steps.py::test_behind_deduplicates_and_fetches_in_parallel_and_caches_registry_json`, `tests/test_gitlab_ship.py::test_collect_gitlab_usage_fetches_pipeline_jobs_in_parallel`, `tests/test_swift.py::test_erased_swift_parses_files_in_parallel`
- [x] `project_files` batches `git check-ignore`, provides atomic `mkstemp` `replace_file` and canonical `resolve_file_url`/`git_stdout`, and `stale_updates` batches `git rev-parse --git-path` → `tests/test_project_files.py::test_refuse_ignored_locks_batches_git_check_ignore_into_one_subprocess`, `tests/test_project_files.py::test_replace_file_is_atomic_mkstemp_and_handles_symlinks`, `tests/test_project_files.py::test_stale_updates_named_commits_batches_rev_parse_into_one_call`
- [x] Four test-only production wrappers are removed and `previews` is listed in `pyproject.toml` `known_first_party` → `tests/test_challenge.py::test_unknown_or_ambiguous_host_asks_for_the_host`, `tests/test_gitlab_ci.py::test_gitlab_ci_runtime_base_and_checkout_checks`, `tests/test_tidy.py::test_an_unreadable_process_counts_as_unknown_only_for_another_person`, `tests/test_line_coverage.py::test_coverage_requires_unexecuted_files_and_merges_lcov`

## Baseline + execution

Result: Passed
Evidence: Every bug fix and optimization started with failing repro tests on `origin/develop` (all 16 new/updated repro tests failed before edits: 6 in PR text/workflow, 3 in plans/bot exemption, 3 in fallow/deno/supabase hot paths, 4 in parallel I/O and download caching, and 3 in batched git calls/atomic replace). All affected pytest suites passed after each logical commit.
Execution: Six green commits covering PR text and workflow fixes, plan multi-error and bot exemption, regex/URL hot paths, parallel I/O and download caching, batched git and deduplicated utilities, and dead-wrapper removal plus `pyproject.toml`, followed by this plan commit.

## Risks + recovery

Multi-error aggregation changes error strings only when multiple faults occur simultaneously; single-fault messages keep their exact substrings. `pr-text` concurrency now cancels stale runs on rapid edits while `remove-claude-footer` keeps `cancel-in-progress: false`. Undo is reverting the commits on `feat/ci-friction-and-hotpaths`; no persistent state schema changed.
Not checked: live GitHub Actions workflow execution and full sharded CI matrix on remote runners.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Ran targeted and full affected pytest suites across all commits (PR text & CI workflows: 239 passed; plans & change size: 521 passed; fallow/deno/supabase: 64 passed; UI proof/freshness/gitlab/swift: 187 passed; project_files/updates/tidy/models: 254 passed; challenge/reports/coverage/setup/hot_paths: 594 passed), `ruff format --check`, `ruff check`, `ruff check --select C901,PLR0912,PLR0915`, `wc -l` (every modified `.hooks/*.py` and `tests/*.py` ≤ 1000 lines), `hot-paths` (0 findings), and `check --plan-stage Complete --base origin/develop --quick --without-dependents`.
E2E: N/A — verification runs real CLI entrypoints, git repositories, workflow bash steps, and native tool gates locally.
Real service: N/A — no outside service API contract changed; all changes are local validation, concurrency, and workflow configuration.
Retro: Escaped base-branch issues fixed across PR text, plan validation, and hook hot paths with regression tests in `tests/test_pr_text.py::test_body_problem_reports_all_faults_and_long_labels_in_one_pass`, `tests/test_plan_runs.py::test_validate_plan_reports_all_missing_sections_and_fields_in_one_pass`, `tests/test_fallow_resolved.py::test_named_in_native_files_scans_non_twin_package_once_and_compiles_per_form`, and `tests/test_merged_ui_route.py::test_delivered_caches_after_downloads_and_checks_attachments_in_parallel`.

Delivery target: Merge
Delivery: Pending — required remote proof.
