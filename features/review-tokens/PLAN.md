# Fewer tokens per independent review (challenge)

Status: Ready

## Outcome + scope

Cut token usage per PR in `challenge` without weakening or skipping any required review:
- plan-only and safe-docs-only commits after a clean review carry the clean record in code with no new model call, while any code, test, config, or rule-text change still triggers a review;
- a clean review survives a blob-identical rebase onto a disjoint base (extending existing Hard Eng update carry to disjoint project changes with bidirectional static import-closure checks);
- a round after findings settles clean in code with no new model call when every finding is answered by a valid `Review declined:` or `Decision:` line and only plan files changed;
- plan-format policing moves out of the reviewer prompt into `plans.py`/`plan_runs.py`/`plan_texts.py` (including malformed `Review declined:` and `Decision:` lines);
- `challenge` passes one bounded prepared review bundle (diff, changed plan Outcome/Acceptance, commit messages, earlier findings/decisions, and cited-line source excerpts in closing rounds) inside the single fenced data block while keeping the reviewer free to read any file.

Non-goals: weakening any code review rule, skipping code/config/rule-text reviews, changing `look`, or pushing/opening a PR.

## Sources + coverage

Sources: N/A — the request is the only source: the review-tokens builder brief, wave 3 common rules, and research findings item 3, read in full.

## Repository context

Owners:
- `.hooks/challenge_carry.py` (new module, registered in `pyproject.toml` `known_first_party` and `challenge_host.REVIEW_INPUTS`) owns clean-review carry (Hard Eng update, plan/docs-only commits, disjoint-base rebase with static import closure) and all-answered code settling, keeping `.hooks/challenge_host.py` focused on host-session orchestration and under 1000 lines.
- `.hooks/challenge_bundle.py` (new module, registered in `pyproject.toml` `known_first_party` and `challenge_host.REVIEW_INPUTS`) owns preparing bounded open-round and closing-round review bundles, keeping `.hooks/challenge.py` under 1000 lines.
- `.hooks/challenge.py` and `.hooks/challenge_host.py` wire carry/settle, prompt wording, bundle inclusion, and shipping/announcement notes.
- `.hooks/plan_texts.py` and `.hooks/plan_runs.py` validate `Review declined:` and `Decision:` line syntax on edited active plans (keeping `.hooks/plans.py` under 1000 lines and `SESSION_START_MODULES` unchanged).
- `.agents/skills/code-review/references/challenge.md` and `.agents/skills/he/references/plan-checks.md` describe the updated `challenge` rules.
Same cause: avoidable `challenge` reruns and high per-run tool-call counts share one root cause — sending a bare git command to a fresh model session even when deterministic Git/AST/plan checks already decide the state or can pre-pack the review inputs.
Single source: reuse `plans.is_plan_path`, `plans.is_documentation`, `rule_files.is_rule_file`, `change_size._is_protected`, `decision_lines.scan_decisions`, `python_package_layout`, and `bloat_audit` static import parsers rather than duplicating them.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Builder brief authorizes all five changes, tests, rule-text updates, and scratch-clone token measurement on branch `feat/review-tokens`; do not push, open a PR, or merge.

## Acceptance + steps

- [ ] Plan-only and safe-docs-only commits after a clean review carry the clean record with no model call, while code, test, config, rule-text, and nested JS Markdown changes still require a review → `tests/test_challenge_carry.py::test_plan_or_doc_only_commits_after_a_clean_review_carry_without_a_model_call` + `tests/test_challenge_carry.py::test_code_test_config_or_rule_text_after_a_clean_review_still_needs_a_review`
- [ ] A blob-identical rebase onto a disjoint base carries the clean record, while a connected import, config/rule/skill change, or blob-changing rebase still requires a review → `tests/test_challenge_carry.py::test_a_clean_review_carries_across_a_disjoint_base_rebase` + `tests/test_challenge_carry.py::test_a_rebase_does_not_carry_when_base_touches_connected_code_or_config` + `tests/test_challenge_delta.py::test_a_rebase_that_changes_a_blob_of_the_branch_change_reviews_the_whole_branch`
- [ ] When every finding of the last round is answered by valid `Review declined:` or `Decision:` lines and only plan files changed, the round settles clean in code with no model call; partial answers, invalid lines, or non-plan edits still run a closing round → `tests/test_challenge_carry.py::test_all_findings_answered_by_plan_lines_settle_clean_in_code` + `tests/test_challenge_carry.py::test_unanswered_finding_or_code_change_does_not_settle_in_code`
- [ ] Plan format policing (including malformed `Review declined:` and `Decision:` lines) runs in code on edited plans and is removed from the reviewer prompt → `tests/test_plan_runs.py::test_edited_plan_rejects_malformed_decline_and_decision_lines` + `tests/test_challenge_rules.py::test_prompt_leaves_plan_format_to_code_and_includes_review_bundle`
- [ ] Open and closing review prompts include one bounded prepared review bundle inside the single fenced block while leaving the reviewer free to read any file, with measured token savings on a real reviewer CLI → `tests/test_challenge_rules.py::test_prompt_leaves_plan_format_to_code_and_includes_review_bundle` + `tests/test_challenge_rules.py::test_closing_round_bundle_includes_fix_diff_and_cited_lines`
- [ ] Rule text matches implemented `challenge` behavior, passes link/reference tests, and passes a fresh Writing Great Skills Reader check → `tests/test_skill_links.py::test_skill_links_exist`

## Baseline + execution

Result: Passed
Evidence: Focused baseline on `144f34700` passed: 388 passed in 220.97s across `tests/test_challenge.py`, `tests/test_challenge_carry.py`, `tests/test_challenge_delta.py`, `tests/test_challenge_host.py`, `tests/test_challenge_rules.py`, `tests/test_ship_review_findings.py`, `tests/test_reviewer_delay.py`, `tests/test_pre_push_challenge_and_speed.py`, `tests/test_plans.py`, `tests/test_plan_runs.py`, `tests/test_decision_lines.py`, and `tests/test_skill_links.py`.
Execution: Single builder in this checkout; failing tests first for each change, then minimal implementation, focused verification, rule-text updates + Reader check, real CLI scratch-clone token measurement, static gates, hook timing, and Complete check.
Removed tests: `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_base_gained_a_project_file` protected that non-Hard-Eng base files did not carry under the old Hard-Eng-only rule; replaced by `test_a_clean_review_carries_across_a_disjoint_base_rebase` and `test_a_rebase_does_not_carry_when_base_touches_connected_code_or_config`, which prove disjoint base files carry while connected/config/rule files still refuse carry.

## Risks + recovery

An overly broad carry rule could skip review of a real code or rule-text interaction; every carry path fails closed on symlinks, gitlinks, review inputs, dot-folders, config/manifest/lockfiles, syntax errors, dynamic imports, non-analyzable languages, and any bidirectional static import-graph edge. An unbounded prompt bundle could exceed OS argv limits or blow up prompt tokens; every bundle section is byte-capped inside the single random-nonce fence. Recovery: revert the commits on `feat/review-tokens`.

## ux_reference

N/A — no visual interface; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Build in progress on `feat/review-tokens`; baseline recorded above.
E2E: N/A — `challenge` and plan validation are local CLI and hook checks proved by pytest tests and the real reviewer CLI scratch-clone run.
Real service: Required — Codex CLI: run one open round and one closing round on an identical scratch-clone diff before and after these changes and record input, cached, output, and total tokens.
Retro: Pending — fill before marking Complete.

Delivery target: PR
Delivery: Pending — required remote proof.
