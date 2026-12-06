# Fewer tokens per independent review (challenge)

Status: Complete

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
- `.hooks/challenge_carry.py` (new module, registered in `pyproject.toml` `known_first_party` and `challenge_carry.REVIEW_INPUTS`) owns clean-review carry (Hard Eng update, plan/docs-only commits, disjoint-base rebase with static import closure) and all-answered code settling, keeping `.hooks/challenge_host.py` focused on host-session orchestration and under 1000 lines.
- `.hooks/challenge_bundle.py` (new module, registered in `pyproject.toml` `known_first_party` and `challenge_carry.REVIEW_INPUTS`) owns preparing bounded open-round and closing-round review bundles, keeping `.hooks/challenge.py` under 1000 lines.
- `.hooks/challenge.py` and `.hooks/challenge_host.py` wire carry/settle, prompt wording, bundle inclusion, and shipping/announcement notes.
- `.hooks/plan_texts.py` and `.hooks/plan_runs.py` validate `Review declined:` and `Decision:` line syntax on edited Ready/Complete plans (keeping `.hooks/plans.py` at 999 lines and `SESSION_START_MODULES` unchanged).
- `.agents/skills/code-review/references/challenge.md` and `.agents/skills/he/references/plan-checks.md` describe the updated `challenge` rules.
Same cause: avoidable `challenge` reruns and high per-run tool-call counts share one root cause — sending a bare git command to a fresh model session even when deterministic Git/AST/plan checks already decide the state or can pre-pack the review inputs.
Single source: reuse `plans.is_plan_path`, `plans.is_documentation`, `rule_files.is_rule_file`, `change_size._is_protected`, `change_size._is_dependency_file`, `decision_lines.scan_decisions`, `comments._diff_header_paths`, `python_package_layout`, `dart_pubspec`, and `bloat_audit` static import parsers rather than duplicating them.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Builder brief authorizes all five changes, tests, rule-text updates, and scratch-clone token measurement on branch `feat/review-tokens`; do not push, open a PR, or merge.

## Acceptance + steps

- [x] Plan-only and safe-docs-only commits after a clean review carry the clean record with no model call, while code, test, config, rule-text, and nested JS Markdown changes still require a review → `tests/test_challenge_carry.py::test_plan_or_doc_only_commits_after_a_clean_review_carry_without_a_model_call` + `tests/test_challenge_carry.py::test_code_test_config_or_rule_text_after_a_clean_review_still_needs_a_review` + `tests/test_challenge_carry.py::test_nested_markdown_in_javascript_package_and_plan_symlink_do_not_carry`
- [x] A blob-identical rebase onto a disjoint base carries the clean record, while a connected import, config/rule/skill change, or blob-changing rebase still requires a review → `tests/test_challenge_carry.py::test_a_clean_review_carries_across_a_disjoint_base_rebase` + `tests/test_challenge_carry.py::test_a_rebase_does_not_carry_when_base_touches_connected_code_or_config` + `tests/test_challenge_delta.py::test_a_rebase_that_changes_a_blob_of_the_branch_change_reviews_the_whole_branch`
- [x] When every finding of the last round is answered by valid `Review declined:` or `Decision:` lines and only plan files changed, the round settles clean in code with no model call; partial answers, invalid lines, or non-plan edits still run a closing round → `tests/test_challenge_carry.py::test_all_findings_answered_by_plan_lines_settle_clean_in_code` + `tests/test_challenge_carry.py::test_unanswered_finding_or_code_change_does_not_settle_in_code`
- [x] Plan format policing (including malformed `Review declined:` and `Decision:` lines) runs in code on edited plans and is removed from the reviewer prompt → `tests/test_plan_runs.py::test_edited_plan_rejects_malformed_decline_and_decision_lines` + `tests/test_challenge_rules.py::test_prompt_leaves_plan_format_to_code_and_includes_review_bundle`
- [x] Open and closing review prompts include one bounded prepared review bundle inside the single fenced block while leaving the reviewer free to read any file, with measured token savings on a real reviewer CLI → `tests/test_challenge_rules.py::test_prompt_leaves_plan_format_to_code_and_includes_review_bundle` + `tests/test_challenge_rules.py::test_closing_round_bundle_includes_fix_diff_and_cited_lines` + `tests/test_challenge_rules.py::test_open_bundle_clips_oversized_diff_within_budget`
- [x] Rule text matches implemented `challenge` behavior, passes link/reference tests, and passes a fresh Writing Great Skills Reader check → `tests/test_skill_links.py::test_distributed_skill_links_resolve`

## Baseline + execution

Result: Passed
Evidence: Focused baseline on `144f34700` passed: 388 passed in 220.97s across `tests/test_challenge.py`, `tests/test_challenge_carry.py`, `tests/test_challenge_delta.py`, `tests/test_challenge_host.py`, `tests/test_challenge_rules.py`, `tests/test_ship_review_findings.py`, `tests/test_reviewer_delay.py`, `tests/test_pre_push_challenge_and_speed.py`, `tests/test_plans.py`, `tests/test_plan_runs.py`, `tests/test_decision_lines.py`, and `tests/test_skill_links.py`.
Execution: Single builder in this checkout; failing tests first for each change, then minimal implementation, focused verification, rule-text updates with three fresh Writing Great Skills Reader passes, real Codex CLI scratch-clone token measurement, static gates, hook timing, and Complete check.
Removed tests: `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_base_gained_a_project_file` protected that non-Hard-Eng base files did not carry under the old Hard-Eng-only rule; replaced by `test_a_clean_review_carries_across_a_disjoint_base_rebase` and `test_a_rebase_does_not_carry_when_base_touches_connected_code_or_config`, which prove disjoint base files carry while connected/config/rule files still refuse carry.

## Risks + recovery

An overly broad carry rule could skip review of a real code or rule-text interaction; every carry path fails closed on symlinks, gitlinks, review inputs, dot-folders, config/manifest/lockfiles, syntax errors, dynamic imports, non-analyzable languages, and any bidirectional static import-graph edge. An unbounded prompt bundle could exceed OS argv limits or blow up prompt tokens; every bundle section is byte-capped inside the single random-nonce fence. Recovery: revert the commits on `feat/review-tokens`.

## ux_reference

N/A — no visual interface; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Failing tests confirmed red first for each of the five changes, then passed after implementation: change 1 (103 passed across carry/delta/host/rules), change 2 (61 passed across carry/delta), change 3 (91 passed across carry/ship findings), change 4 (221 passed across plan_runs/plans/decision_lines/challenge/rules), change 5 (223 passed across all challenge, carry, delta, host, rules, ship findings, and reviewer_delay tests). Rule-text checks: 101 passed across `tests/test_skill_links.py`, `tests/test_skill_routing.py`, `tests/test_challenge_carry.py`, and `tests/test_challenge_rules.py`; three fresh Writing Great Skills Reader passes flagged wording ambiguities on passes 1–3 and every quoted sentence was reworded. Speed/budget checks: 100 passed across `tests/test_gate_speed.py`, `tests/test_pre_push_challenge_and_speed.py`, and `tests/test_reviewer_delay.py`. Static checks: all 16 gates in `all_static.py` passed (`failed: none`); `hot-paths` reported 0 findings on all 6 touched `.hooks/*.py` files; Semgrep `performance.yaml` reported 0 findings across 12 Python rules on all 6 touched `.hooks/*.py` files; all touched files stay under 1000 lines (`challenge.py` 971, `challenge_bundle.py` 254, `challenge_carry.py` 660, `challenge_host.py` 413, `plan_runs.py` 233, `plan_texts.py` 164, `plans.py` 999). Interleaved hook timing against base `144f34700` (compiled bytecode, 35 interleaved runs x 2 rounds): `plans.validate_plan` medians 35.30 vs 34.83 ms (-0.48 ms) and 33.91 vs 34.24 ms (+0.32 ms); `push_text.push_text_checks` on the same repo tree swapping `.hooks` medians 472.69 vs 454.99 ms (-17.70 ms) and 644.69 vs 617.96 ms (-26.73 ms). On the joined batch 2 tree, the same timing against batch-2-prerebase found plan validation 0.7 to 2.1 ms slower: a plan that only names `Review declined:` or `Decision:` in prose loaded the answer-line rules. 8ffcab048, fe829e3f8 and 92ab206ad load them only for a real answer line, proved by `tests/test_plan_runs.py::test_only_a_real_answer_line_loads_the_answer_line_rules`; a plan with a real `Review declined:` line still pays the moved check, about 0.09 ms of import and 0.05 ms of scan. Local `check --base origin/develop --plan-stage Complete` passed (exit 0, all 18 local gates passed; performance, tests, and security run in CI under `"ci"`).
E2E: N/A — `challenge` and plan validation are local CLI and hook checks proved by the pytest runs and the real Codex CLI scratch-clone measurement below.
Real service: Passed — Codex CLI: measured on identical scratch-clone diffs before (`144f34700`) and after (`HEAD`). Open round (both found the same two `must fix` faults): before 351,096 total tokens (346,668 in / 299,136 cached / 47,532 uncached / 4,428 out, 10 calls, 102.2s) vs after 117,663 total tokens (114,374 in / 94,336 cached / 20,038 uncached / 3,289 out, 4 calls, 76.0s; -66.5% total tokens). Closing round (both `VERDICT: clean`): before 166,955 total tokens (165,855 in / 145,536 cached / 20,319 uncached / 1,100 out, 6 calls, 32.5s) vs after 18,658 total tokens (18,650 in / 0 cached / 18,650 uncached / 8 out, 0 calls, 3.5s; -88.8% total tokens). Plan-only commit, disjoint-base rebase, and all-declined commit on the same scratch clone each settled/carried in 0.2–0.4s with 0 calls and 0 tokens.
Retro: (1) Escaped bug: none found on the base branch. (2) Running the real reviewer CLI before finalizing the prompt revealed two extra token sinks (reading `.hooks/comments.py` and hunting for `pytest`), which were fixed in the prompt and re-measured; `pyrefly` caught a wrong helper name (`_build_dart_index` -> `load_dart_index`) before commit. No extra gate needed beyond existing static/review tests.

Delivery target: PR
Delivery: Pending — required remote proof.
