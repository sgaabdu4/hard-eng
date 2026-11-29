# Conditional GitLab support

Status: Complete

## Outcome + scope

Add strictly conditional first-class GitLab support to Hard Eng so GitLab repositories (both `gitlab.com` and self-hosted GitLab instances, including nested group/subgroup paths) get native CI workflow generation and blocking validation (`.gitlab-ci.yml`), fail-closed MR shipping (`ship --stage ready|merge|delivered|cleanup`), `pr-text`, `update-pr`, `ci-usage`, idle-branch tidying, and PreToolUse/Codex `glab` merge guards, while GitHub repositories remain byte-for-byte untouched with zero GitLab files, gates, or `glab` requirements. Non-goals: no new `--new` starter stack, no upstream `gap-issue` forge migration (upstream Hard Eng lives on GitHub), and no modifications to external repositories.

## Sources + coverage

Sources: N/A — user request in this thread is the only source.
Deliverables: None

## Repository context

Owners: `.hooks/forge.py` (forge detection, remote/MR URL parsing with self-hosted and multi-level subgroup support, `glab` runner, and CI env helpers), `.hooks/gitlab_ci.py` (`.gitlab-ci.yml` generation/adaptation, blocking/security validation, `pre_push_checks == "ci"` validation, and GitLab CI runtime base/checkout checks), `.hooks/gitlab_ship.py` (GitLab MR shipping verification, pipeline/job budget checks, discussion resolution, branch protection checks, MR merge, `pr-text`, and GitLab UI attachment checks), `.hooks/gitlab_tools.py` (GitLab `update-pr`, `ci-usage`, reused-MR check skipping, and `stale_updates` tidying), `.hooks/gitlab_merge.py` (PreToolUse `glab` merge/API/alias/auto-merge guard and conditional Codex `glab` rules), `.agents/skills/gitlab/SKILL.md` (strictly conditional GitLab skill installed only when GitLab is detected), plus minimal call-sites in `setup.py`, `.hooks/ci_setup.py`, `.hooks/ci_jobs.py`, `.hooks/workflow_blocking.py`, `.hooks/shipping.py`, `.hooks/ship_actions.py`, `.hooks/pr_text.py`, `.hooks/polling.py`, `.hooks/merge_guard.py`, `.hooks/update.py`, `.hooks/update_pr.py`, `.hooks/ui_proof.py`, `.hooks/ship_evidence.py`, `.hooks/ci_usage.py`, `.hooks/gate_runner.py`, `.hooks/gate_config.py`, `.hooks/change_size.py`, `.hooks/capture_fresh.py`, `.hooks/agent_hooks.py`, `.hooks/stale_updates.py`, `.hooks/whole_project.py`, `.hooks/plan_controls.py`, `pyproject.toml`, `README.md`, and `DECISION.md`.
Same cause: N/A — new conditional forge support cleanly parallel to existing GitHub integration.
Single source: Forge detection and URL/CLI primitives live only in `.hooks/forge.py`; GitLab CI generation, blocking checks, and runtime CI verification live only in `.hooks/gitlab_ci.py`; GitLab MR API, shipping, `pr-text`, and attachment checks live only in `.hooks/gitlab_ship.py`; GitLab `update-pr`, `ci-usage`, and branch tidying live only in `.hooks/gitlab_tools.py`; `glab` merge-guard logic lives only in `.hooks/gitlab_merge.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous within user's explicit requests to implement conditional GitLab support in Hard Eng targeting `develop` in `sgaabdu4/hard-eng` and merge once verified.

## Acceptance + steps

- [x] Detect GitLab conditionally from `origin` (`gitlab.com`, `gitlab.*`, `*.gitlab.*`, HTTPS/SSH/SCP, arbitrary subgroup depth), explicit `shipping.forge: "gitlab"`, `GITLAB_CI=true`, or `.gitlab-ci.yml` without `.github/workflows` on a non-GitHub remote, leaving GitHub repositories byte-for-byte untouched with zero `.gitlab-ci.yml`, zero `.agents/skills/gitlab/`, zero `glab` rules, and zero `glab` calls → `tests/test_gitlab_ci.py::test_github_repo_stays_untouched_with_zero_gitlab_files` and `tests/test_gitlab_ci.py::test_forge_detection_and_subgroup_url_parsing`
- [x] Generate, regenerate when managed, and preserve custom `.gitlab-ci.yml` for GitLab repositories (MR and base-branch `workflow: rules:`, blocking `hard-eng` job with `BASE_SHA`, `timeout:`, `interruptible: true`, Fallow artifact on failure, pytest `parallel:` shards, and `pr-text` job), enforce blocking rules (`allow_failure`, `when: manual|never|delayed|on_failure`, narrowing `rules`/`changes`/`exists`, `only`/`except`, `include:`, `extends` variable merge, `after_script` bypasses, overridden `BASE_SHA`/CI vars, launcher shadowing, shell bypasses) and `pre_push_checks: "ci"` verification, and verify `GITLAB_CI` checkout SHA and `--base` at runtime → `tests/test_gitlab_ci.py::test_gitlab_ci_generation_shards_and_custom_preservation`, `tests/test_gitlab_ci.py::test_gitlab_workflow_blocking_and_pre_push_ci_validation`, and `tests/test_gitlab_ci.py::test_gitlab_ci_runtime_base_and_checkout_checks`
- [x] Verify and ship GitLab MRs (`ship --stage ready|merge|delivered|cleanup`, `pr-text`, `update-pr`, `ci-usage`, `stale_updates`, and GitLab relative/absolute `/uploads/` UI evidence) across `gitlab.com` and self-hosted subgroups, supporting NDJSON/paginated `glab api`, merged-results pipelines, CI API fallback for untruncated `pr-text` and reused-MR checks, `ci_seconds` budget, non-`allow_failure` jobs, resolved discussions, current-with-base check, non-fork check, project merge settings, `--auto-merge=false --yes --sha <head>` merge without `--skip-ci`, and post-merge fast-forward/merge-commit delivery proof → `tests/test_gitlab_ship.py::test_gitlab_ship_ready_merge_and_delivered_lifecycle`, `tests/test_gitlab_ship.py::test_gitlab_ship_rejects_unresolved_discussions_behind_base_budget_and_allow_failure`, `tests/test_gitlab_ship.py::test_gitlab_pr_text_update_pr_ci_usage_and_ui_attachments`, and `tests/test_gitlab_ship.py::test_gitlab_review_fixes_pagination_long_body_uploads_and_merged_results`
- [x] Enforce fail-closed `glab` and `git push -o merge_request.*` merge guards in PreToolUse (`polling.py` + `gitlab_merge.py`) and conditional Codex rules (`.codex/rules/hard-eng.rules`), blocking `glab mr merge`, `glab mr accept`, `--auto-merge` / `--when-pipeline-succeeds` (including on `mr create`/`new`/`update`), `/merge` quick actions, `--skip-ci`, typed `--rebase`, mismatched `--repo`/MR URLs, `glab api` merge/GraphQL/merge-train/encoded/opaque calls, `glab alias set`, and shell/interpreter wrappers while allowing read-only `glab` commands and valid recorded non-rebase merges, with real `glab` CLI flag parity verified → `tests/test_gitlab_merge_guard.py::test_gitlab_merge_guard_blocks_bypasses_and_allows_recorded_merges` and `tests/test_gitlab_merge_guard.py::test_real_glab_cli_flag_and_subcommand_parity`
- [x] Protect `.gitlab-ci.yml` and `.gitlab/` in `.hooks/change_size.py`, update `gate_config.py`, `update.py`, `capture_fresh.py`, `whole_project.py`, `plan_controls.py`, `pyproject.toml`, and conditional `.agents/skills/gitlab/SKILL.md` / `README.md` / `DECISION.md` docs while staying under Codex's 36,000-byte reference limit and passing `test_own_hooks_semgrep.py` and `test_skill_links.py` → `tests/test_gitlab_ci.py::test_gitlab_paths_protected_and_hooks_stay_under_limits`

## Baseline + execution

Result: Passed
Evidence: Clean feature branch worktree branched from `origin/develop` (`4038b353`); baseline `uv run --no-sync --with pytest pytest tests/test_skill_links.py -q` and `python3 .hooks/hard-eng.py check --base origin/develop --quick` passed before any edits.
Execution: Implementing in vertical slices: forge core, GitLab CI generation/blocking/runtime, GitLab MR shipping/pr-text/update-pr/ci-usage, `glab` merge guard, docs/tests, real `glab` CLI parity verification, and independent advisor review.

## Risks + recovery

- Existing `.hooks/*.py` files sit near the 1,000-line `HE-FILE-LENGTH` cap (`agent_hooks.py` 998, `comments.py` 999, `update.py` 995, `ci_setup.py` 983, `shipping.py` 974, `ship_actions.py` 971). Recovery: keep all GitLab logic in five dedicated modules (`forge.py`, `gitlab_ci.py`, `gitlab_ship.py`, `gitlab_tools.py`, `gitlab_merge.py`) with 1-8 line call-sites and zero `jscpd` clones.
- GitLab differs from GitHub on fast-forward merges (`merge_commit_sha` can be null), `glab mr merge` auto-merge default (`--auto-merge` defaults to `true`), `glab mr accept` alias, `allow_failure: true` jobs, `after_script` exit codes, and multi-level subgroup URL encoding. Recovery: explicitly verify every flag against real `glab` 1.133.0 and cover every edge case in focused tests and independent advisor review.
- Conditional isolation regression could leak `.gitlab-ci.yml` or `glab` rules into GitHub repositories. Recovery: test full `setup.py --plan` on GitHub repositories and assert byte-for-byte identical output with zero GitLab artifacts.
- Review declined: .hooks/gitlab_merge.py:127 Codex prefix rules cover only `glab mr merge` and `glab mr accept`, not `glab mr create --auto-merge` or `glab api` :: Codex `prefix_rule` matches command prefixes only and cannot match flags or separate read vs write API calls without blocking legitimate `glab mr create` and read-only `glab api` commands; this matches `agent_hooks.CODEX_MERGE_PATTERNS` for `gh pr merge`, while flag-level, quick-action, push-option, and API write enforcement runs in PreToolUse (`gitlab_merge.py`).
- Review declined: .hooks/gitlab_ship.py:732 Typed `glab mr merge` with a passed non-rebase `ship ready` record does not query GitLab again to check whether the target branch advanced since `ship ready` :: PreToolUse `gitlab_merge.py` intentionally stays offline and mirrors GitHub's `merge_guard.py` contract (checking the passed record, head SHA, method, `--auto-merge=false`, and no `--skip-ci` without live API calls), while `ship --stage merge` re-verifies base currency immediately before merging and typed rebase merges remain refused.
- Review declined: features/gitlab-support/PLAN.md:24 features/gitlab-support/PLAN.md:62 Updating `Delivery target:` from `PR` to `Merge` and `Authority:` in `PLAN.md` without an in-repo approval artifact :: User merge approval is given out of band in the interactive operator session rather than stored as a signed git artifact, so recording `Delivery target: Merge` and `Authority:` in `PLAN.md` is the intended Hard Eng plan handoff before `ship --stage merge`.
- Review declined: .hooks/gitlab_ship.py:263 Base-branch CI repeats verified MR checks on private GitLab projects when only `CI_JOB_TOKEN` (no `GITLAB_TOKEN`) is configured :: GitLab restricts `CI_JOB_TOKEN` from reading MR pipeline and job listings on private projects by platform design; failing closed to re-run checks on the base push is safe, and configuring `GITLAB_TOKEN` enables MR check reuse.

## ux_reference

N/A — non-visual harness, CI template, CLI, and documentation change.

## Verification

Result: Passed
Evidence: Full `python3 .hooks/hard-eng.py check --base origin/develop --shard rest --plan-stage Complete` passes (0 lint, 0 types, 0 complexity, 0 dead code, 0 jscpd duplicates, 0 Semgrep findings across 250 rules, 4/4 performance tests). Passed 100/100 focused GitLab, skill link, skill routing, Semgrep, and greenfield tests plus full shipping/CI/merge-guard/update-pr/stale-updates suites, and resolved all 3 blockers, 9 majors, and 8 minors from independent Claude Fable 5.2 adversarial review.
E2E: Passed — verified `setup.py --plan` end-to-end on both GitHub (byte-for-byte zero GitLab files, zero `glab` rules, zero `.agents/skills/gitlab/`) and GitLab (unsharded, sharded, custom-preserved, managed-regenerated, and explicit `shipping.forge: "gitlab"` self-hosted) repositories, plus real `glab` 1.133.0 CLI flag and subcommand parity.
Real service: N/A — local GitLab CLI (`glab` 1.133.0) flag/subcommand parity and offline YAML/API contract verification without requiring a live GitLab server token.
Retro: Independent adversarial review against real `glab` 1.133.0 caught high-impact gaps that mocked unit tests missed (`glab api --paginate` concatenated JSON arrays fixed via `--output ndjson` and streaming decoder, `CI_MERGE_REQUEST_DESCRIPTION` 2,700-char truncation fixed via `CI_API_V4_URL` + `CI_JOB_TOKEN`, relative `/uploads/` UI links, `/merge` quick actions and `git push -o` auto-merge options, merged-results pipeline parent verification, and strict `.gitlab-ci.yml` blocking rules). Keeping GitLab strictly conditional via `.agents/skills/gitlab/SKILL.md` and forge-gated checks preserves zero-noise isolation on GitHub repositories.

Delivery target: Merge
Delivery: Pending — required remote proof.
