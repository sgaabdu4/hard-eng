# Eliminate CI friction, batch git calls, and fix Hard Eng hot paths

Status: Complete

## Outcome + scope

Reduce multi-round-trip CI rejections and API rate limits across PR/MR text and plan checks, fix verified hot-path bugs and sequential I/O in `.hooks/`, deduplicate shared utilities, and remove four test-only production wrappers. Non-goals: editing `.agents/skills/` prose or `.hooks/look.py`, changing shipping merge semantics, or adding redundant `env.GITHUB_TOKEN` to pinned `oven-sh/setup-bun` (which already uses `with.token` defaulting to `${{ github.token }}`).

## Sources + coverage

Sources: N/A — the task scope, repository source code, and challenge review findings are the only sources.

## Repository context

Owners: `.hooks/pr_text.py`, `.hooks/gitlab_ship.py`, `.hooks/ci_jobs.py`, `.hooks/ci_setup.py`, `.hooks/gate_runner.py`, `.hooks/deliver.py`, `.github/workflows/pr-text.yml`, `.hooks/plans.py`, `.hooks/plan_runs.py`, `.hooks/plan_coverage.py`, `.hooks/change_size.py`, `.hooks/fallow_resolved.py`, `.hooks/deno_setup.py`, `.hooks/supabase_setup.py`, `.hooks/ui_proof.py`, `.hooks/ship_evidence.py`, `.hooks/freshness.py`, `.hooks/gitlab_tools.py`, `.hooks/coverage_sources.py`, `.hooks/project_files.py`, `.hooks/stale_updates.py`, `.hooks/update.py`, `.hooks/tool_setup.py`, `.hooks/local_ui_proof.py`, `.hooks/models.py`, `.hooks/challenge.py`, `.hooks/tidy_guards.py`, `.hooks/reports.py`, and `pyproject.toml`.
Same cause: checked all short-circuiting validators (`pr_text.py`, `gitlab_ship.py`, `plans.py`, `plan_runs.py`, `plan_coverage.py`), all sequential network/process loops in `.hooks/`, both workspace glob loops in `deno_setup.py`, all URL parsing paths in `supabase_setup.py`, and all duplicate file/URL/git helpers across `.hooks/`.
Single source: `DEPENDENCY_BOTS` in `.hooks/pr_text.py` is reused by `.hooks/change_size.py` (scoped strictly to GitHub `pull_request.user.login`); `parallel_map`, `resolve_file_url`, and `git_stdout` live canonically in `.hooks/project_files.py` (with lazy stdlib imports so hook events load no unused modules); atomic `mkstemp` `replace_file` lives canonically in `.hooks/tool_setup.py` (keeping capture-taking tools self-contained) and is reused by `project_files.py` and `update.py`; `pr-text` CLI argument parsing lives in `.hooks/ci_jobs.py`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — implementing PR A in an isolated worktree on branch `feat/ci-friction-and-hotpaths` without pushing or opening a PR.

## Acceptance + steps

- [x] `pr_text` and `gitlab_ship` report all missing body sections, all long Mermaid labels, and all UI evidence faults in one pass → `tests/test_pr_text.py::test_body_problem_reports_all_faults_and_long_labels_in_one_pass`, `tests/test_pr_text.py::test_remote_check_reports_both_text_faults_and_missing_pictures`, `tests/test_gitlab_ship.py::test_gitlab_local_body_file_and_mr_multi_error_reporting`
- [x] `pr-text --body-file` validates PR body and local UI rules without calling `gh`, fails loudly on invalid `--base`, treats binary UI assets as visible, and accepts GitLab `/uploads/...` links in GitLab repos → `tests/test_pr_text.py::test_pr_text_command_checks_local_body_file_without_github_api`, `tests/test_pr_text.py::test_local_body_file_fails_on_bad_base_and_treats_binary_ui_asset_as_visible`, `tests/test_gitlab_ship.py::test_gitlab_local_body_file_and_mr_multi_error_reporting`
- [x] `pr-text.yml` cancels stale PR text runs and skips `gh api` in `remove-claude-footer` when no Claude footer matches → `tests/test_pr_text.py::test_a_new_event_cancels_the_running_pr_text_job`, `tests/test_pr_text.py::test_remove_claude_footer_skips_gh_api_when_event_body_has_no_footer`
- [x] `plans` and `ux_proof` collect and report all validation faults in one pass, including present sections when another section heading is misnamed → `tests/test_plan_runs.py::test_validate_plan_reports_all_missing_sections_and_fields_in_one_pass`, `tests/test_plan_runs.py::test_ux_proof_reports_all_missing_fields_in_one_pass`, `tests/test_plan_runs.py::test_validate_plan_checks_present_sections_when_another_section_is_misnamed`
- [x] Verified GitHub dependency bots (`pull_request.user.login`) are exempted from `PLAN.md` in CI only when all changed files are dependency manifests or lockfiles; GitLab `GITLAB_USER_LOGIN` is not exempted → `tests/test_dependency_versions.py::test_a_version_only_bump_needs_no_plan_from_anyone`, `tests/test_dependency_versions.py::test_a_bump_that_adds_removes_or_touches_more_still_needs_a_plan`
- [x] `fallow_resolved`, `deno_setup`, and `supabase_setup` eliminate twin double-scans, per-file/per-candidate regex recompiles (in both `_workspace_member_manifests` and `filter_deno_manifests`), and redundant URL parses (including `_resolve_cloud_url`) → `tests/test_fallow_resolved.py::test_named_in_native_files_scans_non_twin_package_once_and_compiles_per_form`, `tests/test_deno_guards.py::test_workspace_member_manifests_precompiles_member_globs_once`, `tests/test_supabase_setup.py::test_supabase_url_validation_parses_each_url_once`
- [x] `ui_proof`, `freshness`, `gitlab_tools`, and `coverage_sources` parallelize I/O and cache/deduplicate repeated downloads and registry fetches across `run_gates` groups → `tests/test_merged_ui_route.py::test_delivered_caches_after_downloads_and_checks_attachments_in_parallel`, `tests/test_freshness_steps.py::test_behind_deduplicates_and_fetches_in_parallel_and_caches_registry_json`, `tests/test_freshness_steps.py::test_run_gates_caches_shared_registry_fetch_across_groups`, `tests/test_gitlab_ship.py::test_collect_gitlab_usage_fetches_pipeline_jobs_in_parallel`, `tests/test_swift.py::test_erased_swift_parses_files_in_parallel`
- [x] `project_files` batches `git check-ignore`, keeps hook imports lazy, reuses canonical `mkstemp` `replace_file` from `tool_setup`, provides canonical `resolve_file_url`/`git_stdout`, and `stale_updates` batches `git rev-parse --git-path` → `tests/test_project_files.py::test_refuse_ignored_locks_batches_git_check_ignore_into_one_subprocess`, `tests/test_project_files.py::test_replace_file_is_atomic_mkstemp_and_handles_symlinks`, `tests/test_project_files.py::test_stale_updates_named_commits_batches_rev_parse_into_one_call`, `tests/test_hook_setup.py::test_a_clean_hook_event_loads_no_module_that_it_does_not_use`, `tests/test_capture_freshness.py::test_the_taking_files_are_the_hook_files_that_run_in_a_capture`
- [x] Four test-only production wrappers are removed and `previews` is listed in `pyproject.toml` `known_first_party` → `tests/test_challenge.py::test_unknown_or_ambiguous_host_asks_for_the_host`, `tests/test_gitlab_ci.py::test_gitlab_ci_runtime_base_and_checkout_checks`, `tests/test_tidy.py::test_an_unreadable_process_counts_as_unknown_only_for_another_person`, `tests/test_line_coverage.py::test_coverage_requires_unexecuted_files_and_merges_lcov`

## Baseline + execution

Result: Passed
Evidence: Every fix started with failing repro tests before editing (including all 11 Codex challenge findings and 4 CI failures: GitLab pipeline starter non-exemption, bad `--base` refusal, binary UI asset visibility, GitLab `/uploads/...` local body check and MR multi-error, misnamed section partial plan validation, `run_gates` cross-group freshness cache, `filter_deno_manifests` glob precompile, `_resolve_cloud_url` single parse, `vulture` dead wrappers, lazy `project_files` imports, `tool_setup` self-contained `replace_file`, and `ui_problem` monkeypatch compatibility). All affected pytest suites and static gates passed after every commit.
Execution: Clean logical commits for PR text/workflow fixes, plan multi-error and bot exemption, regex/URL hot paths, parallel I/O and download caching, batched git and deduplicated utilities, dead-wrapper removal plus `pyproject.toml`, challenge and CI fixes, and this plan update.

## Risks + recovery

Multi-error aggregation changes error strings only when multiple faults occur simultaneously; single-fault messages keep their exact substrings. `pr-text` concurrency now cancels stale runs on rapid edits while `remove-claude-footer` keeps `cancel-in-progress: false`. Undo is reverting the commits on `feat/ci-friction-and-hotpaths`; no persistent state schema changed.
Not checked: live GitHub Actions workflow execution and full sharded CI matrix on remote runners after the challenge fixes.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Ran all affected pytest suites (`test_pr_text.py`, `test_gitlab_ship.py`, `test_ui_quality.py`, `test_capture_freshness.py`, `test_hook_setup.py`, `test_plans.py`, `test_plan_runs.py`, `test_change_size.py`, `test_bootstrap_bun.py`, `test_freshness.py`, `test_freshness_steps.py`, `test_tool_setup.py`, `test_deno_guards.py`, `test_supabase_setup.py`, `test_project_files.py`, `test_fallow_resolved.py`, `test_merged_ui_route.py`, `test_swift.py`, `test_challenge.py`, `test_gitlab_ci.py`, `test_tidy.py`, `test_line_coverage.py`, `test_reports.py`, `test_dart_coverage.py`, `test_setup.py`, `test_hot_paths.py`), `ruff format --check`, `ruff check`, `ruff check --select C901,PLR0912,PLR0915`, `vulture` (0 findings), `wc -l` (every modified `.hooks/*.py` and `tests/*.py` ≤ 1000 lines), `hot-paths` (0 findings), and `check --plan-stage Complete --base origin/develop --quick --without-dependents`.
E2E: N/A — verification runs real CLI entrypoints, git repositories, workflow bash steps, `run_gates`, and native tool gates locally.
Real service: N/A — no outside service API contract changed; all changes are local validation, concurrency, and workflow configuration.
Retro: Escaped base-branch and challenge review findings fixed with regression tests in `tests/test_pr_text.py::test_local_body_file_fails_on_bad_base_and_treats_binary_ui_asset_as_visible`, `tests/test_gitlab_ship.py::test_gitlab_local_body_file_and_mr_multi_error_reporting`, `tests/test_plan_runs.py::test_validate_plan_checks_present_sections_when_another_section_is_misnamed`, `tests/test_dependency_versions.py::test_a_bump_that_adds_removes_or_touches_more_still_needs_a_plan`, and `tests/test_freshness_steps.py::test_run_gates_caches_shared_registry_fetch_across_groups`.

Delivery target: Merge
Delivery: Pending — required remote proof.
