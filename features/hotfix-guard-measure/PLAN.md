# Merge guard and measure faults found after the 0690ddd release

Status: Complete

## Outcome + scope

The merge guard reads `-R` as the repo flag, and allows one checked plain merge into a repository with no Hard Eng; `browser measure` does not crash with an open dialog at narrow widths, judges text in a transparent full-width row button by its text start, and counts a search submit button only beside its field; the test suite installs the browser tools once per worker (#927). Non-goals: the Codex rule file, which still refuses every typed merge; other measure rules.
Journeys: N/A — no product user journey; these are agent tool commands.

## Sources + coverage

Sources: hard-eng issue #920, read in full; hard-eng issue #916, read in full; the installed-project thread's report of 2026-12-06 on measure (points 1 to 3), read in full; its second report on the search text button, read in full; hard-eng issue #927, read in full (first part: the Hard Eng test fix; the standard in its comment goes in the next PR).
Reviewer: N/A — three short sources, each with its own acceptance line below.
Deliverables: None

- #920 `-R` read as rebase: In scope — A plain merge with `-R <repo>` and the recorded method passes, and `-r` still reads as rebase
- #916 plain repo merge: In scope — A ready plain merge into a repository with no Hard Eng passes the guard
- #916 refused cases: In scope — A plain merge into a repository with no Hard Eng is refused with its reason
- #916 repo with Hard Eng: In scope — A plain merge into a repository with Hard Eng still needs ship
- #916 no added time: In scope — Commands that are not a plain merge load no new module
- Report point 1, measure crash with an open dialog: In scope — Measure does not crash when a landmark parent is not measured
- Report point 2, near-edge on transparent row buttons: In scope — Text in a transparent full-width row button is judged by its text start
- Second report, search text button counted from the whole form: In scope — A form's own submit button below an icon search box is no search text button
- #927 per-test tool installs: In scope — Tests with their own temporary folder install the browser tools once per worker
- #927 standard (comment): Out of scope — next PR with #921 to #925
- Report point 3, old findings on a changed page: Proposal — no change; a changed page keeps the no-findings rule (HE-DEBT-SHRINK-ONLY); yes — user, "hard eng is hard for a reason" (this session)

## Repository context

Owners: `.hooks/merge_guard.py` (typed merge rule), `.hooks/plain_repo_merge.py` (no-Hard-Eng merge check), `.hooks/review_bypass.py` (`head_checks_problem`), `.hooks/shipping.py` (`_pull`, `_compare`, `merge_settings`, `_graphql_pull`), `.hooks/ui_shape.py` (`cont`, `fullBleed`), `.hooks/ui_alignment.py` (near-edge items), `.hooks/ui_measure.py` (field-control), `tests/conftest.py` (test temporary folders).
Same cause: #920 — the guard lowercases the command to match words; only the plain merge path reads flags, so only it moves to case-kept words. Measure crash — every reader of `cont` reads `info`; the fix is at `cont`, so no reader needs a guard.
Single source: The merge checks reuse `shipping.py` reads; nothing is copied. The rule text has one place, `.agents/skills/he-ship/references/checks.md`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — "feel free to use opsu 5.5 as subagents etc and then let's get this all done and fixed in parallel and released asap pls" (the maintainer, this session).

## Acceptance + steps

- [x] A plain merge with `-R <repo>` and the recorded method passes, and `-r` still reads as rebase → `tests/test_merge_refusal.py::test_an_upper_case_repo_flag_is_not_read_as_a_rebase`: failed before the fix, passes after; a comment after a plain merge is not read as its flags → `test_a_comment_after_a_plain_merge_is_not_read_as_its_flags` (open quote, flags in a comment): both failed before the round 1 fix, pass after.
- [x] A ready plain merge into a repository with no Hard Eng passes the guard → `tests/test_merge_refusal.py::test_a_ready_plain_merge_in_a_repo_with_no_hard_eng_passes_the_guard` (6 method flags).
- [x] A plain merge into a repository with no Hard Eng is refused with its reason → `tests/test_merge_refusal.py::test_a_plain_merge_in_a_repo_with_no_hard_eng_is_refused_with_its_reason` (failed check, behind, method not allowed, moved head, no checks) and `test_a_base_with_required_checks_judges_only_those_checks`.
- [x] A plain merge into a repository with Hard Eng still needs ship → `tests/test_merge_refusal.py::test_a_plain_merge_in_a_repo_with_hard_eng_still_needs_ship`.
- [x] Commands that are not a plain merge load no new module → `tests/test_merge_refusal.py::test_any_other_merge_form_keeps_the_ship_rule_and_reads_nothing` (13 forms) and hook timing within ±0.4 ms.
- [x] Measure does not crash when a landmark parent is not measured → `tests/test_ui_alignment_browser.py::test_a_landmark_the_measure_leaves_out_is_not_a_container` (display contents, zero height, hidden parent, modal panel in main, placed modal in header): all 5 crashed with the `fullBleed` error before the fix; after it each gives one 12 px edge finding inside its dialog.
- [x] Text in a transparent full-width row button is judged by its text start → `tests/test_ui_row_buttons_browser.py::test_text_in_a_transparent_row_button_lines_up_with_the_field_text` (6 cases): the plain and wrapped rows failed at 322 and 335 before the fix and pass after; near misses still found: a bordered row at 335 against the select box at 322, and row text at 330 against select text at 335. Round 1 cases: a `display: contents` wrapper inside the row failed before and passes after; an icon-led row in a flex wrapper is still judged by its icon (`[322, 335]`); a label at the select edge above the rows gives no finding (`test_a_label_at_the_select_edge_above_text_led_rows_is_no_finding`).
- [x] A form's own submit button below an icon search box is no search text button → `tests/test_ui_variants.py::test_real_patterns_that_look_like_faults_are_not_findings[icon-search-in-a-form-with-its-own-save]`: failed at 390 before the fix, passes after; the true fault still found: `test_real_variants_of_each_field_and_text_fault_are_found[icon-search-with-a-text-button]`.
- [x] Tests with their own temporary folder install the browser tools once per worker → `tests/test_browser.py::test_tests_with_their_own_temporary_folder_install_the_tools_once`: two installs before the fix, one after; a measured run of all browser files kept the pytest folder at 212 MB peak, against 1.65 GB for 19 tests before.

## Baseline + execution

Result: Passed
Evidence: Base `4395d4081` on develop: CI `Hard Eng` and `Canary` passed.
Execution: One builder for #916, one for the measure faults, one for #927, each in its own checkout from develop; joined on `fix/merge-guard-case`; Neon reviews the join.

## Risks + recovery

A GitHub read in the guard can be slow: a read over 3 s refuses and points to ship.
Review round 1 declined: (a) reading `refUpdateRule` for a collaborator who is not an admin: GitHub enforces required checks on the server, and with no readable rule the guard judges every head check, which is stricter; stated limit. (b) Pairing text-led row buttons with plain text: it brings back the false `[322, 335]` finding for a label at the select edge above the rows (`test_a_label_at_the_select_edge_above_text_led_rows_is_no_finding` failed with it); a row button's text is judged only against field and box text.
Stated limits of the plain merge form: real bash agrees with the guard's word reading on 13 of 14 inputs; the difference is a `#` inside the head SHA, which both refuse. Real gh 2.106.1 agrees on 4 of 10 inputs; for the other 6 (`--squash=false`, `--rebase=true`, `--repo=`, `--match-head-commit=`, `-sR`, no method flag) gh reads the flags and the guard refuses them and points to ship; the guard never passes a form gh refuses. The marker read agrees with real `gh api --jq .sha` on 4 of 4 cases: a base with the file is Hard Eng; a missing file, a missing branch and a missing repository each print `(HTTP 404)` and read as no Hard Eng (the PR read runs first, so a missing repository or branch is refused there).
Rule text checks before review: the Writing Great Skills Reader read the changed `checks.md` paragraph two times; after the fixes it found no wrong or conflicting sentence. `tests/agent_checks.py --client claude --case delivery-promotion --judge`: PASS, and its actions show the agent read `checks.md` (`coverage/agent-checks/20261207T005007Z-claude-claude-opus-5-5`). The Codex case did not run: the Codex account is over its usage limit until 2026-12-10 (BLOCKED, `coverage/agent-checks/20261207T002440Z-codex-gpt-6-astra/results.json`); not checked.
Review declined: .hooks/review_bypass.py:308 .hooks/review_bypass.py:31 .hooks/review_bypass.py:316 head_checks_problem omits refUpdateRule for a collaborator who is not an admin :: GitHub enforces required checks on the server, and with no readable rule the guard judges every head check, which is stricter; stated limit.
Review declined: .hooks/ui_alignment.py:211 text-led row buttons left out of the box edge list :: pairing them with plain text brings back the false `[322, 335]` finding for a label at the select edge above the rows; `test_a_label_at_the_select_edge_above_text_led_rows_is_no_finding` failed with that change.
Review declined: .agents/skills/he-ship/references/checks.md:123 no Codex `agent_checks.py --judge` case for the changed rule text :: the task owner chose to ship without it: the Codex account cannot run until 2026-12-10 (BLOCKED result above), the Claude case that reads `checks.md` passed, and this hotfix unblocks client releases; the Codex case runs on the next PR that touches `checks.md` after the limit resets.
Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; measure rules change only what they report.

## Verification

Result: Passed
Evidence: 1800 tests in the 45 files that read the changed modules or the rule text passed; after the review fixes, `tests/test_ui_alignment_browser.py` (89), the 13 other measure files (446), `tests/test_merge_refusal.py` comment cases and `tests/test_skill_links.py` (14) passed; the 94 files that name the tool folder passed in the #927 builder run (pytest-cov shard tests with `--with pytest-cov`); 16 static gates and the Semgrep performance and python rules on the changed hook files passed; independent review clean at c8b814787 after 3 rounds.
E2E: N/A — agent tool commands with no user journey; the hook and measure tests drive the real hook and a real browser.
Real service: N/A — GitHub reads run read-only on real PRs in the builder run; no write to an outside service.
AI calls: N/A — no AI call.
Retro: Two lasting points. A builder's `git bisect run` passed `GIT_DIR` into tests, and a bare init turned the shared repository bare; filed as #930 for the next PR. A rule-text agent case counts only when its actions show the agent read the changed file; the routing case did not read `checks.md`, `delivery-promotion` did.

Delivery target: Merge
Delivery: Pending — required remote proof.
