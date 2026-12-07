# Merge guard and measure faults found after the 0690ddd release

Status: Complete

## Outcome + scope

The merge guard reads `-R` as the repo flag, and allows one checked plain merge into a repository with no Hard Eng; `browser measure` does not crash with an open dialog at narrow widths, judges text in a transparent full-width row button by its text start, and counts a search submit button only beside its field; the test suite installs the browser tools once per worker (#927). Non-goals: the Codex rule file, which still refuses every typed merge; other measure rules.
Journeys: N/A — no product user journey; these are agent tool commands.

## Sources + coverage

Sources: hard-eng issue #920, read in full; hard-eng issue #916, read in full; the installed-project thread's report on measure sent 2026-12-06 (points 1 to 3), read in full; its second report on the search text button, read in full; hard-eng issue #927 and its comment, read in full.
Reviewer: second reader (a separate agent), 2026-12-07, given only the five sources and this plan: it found 5 requests with no row, 4 narrowed rows, 3 partial proofs and 3 wrong claims; each now has its own row, a reworded row, a new test case or a corrected line.
Deliverables: None

- #920 `-R` read as rebase: In scope — A plain merge with `-R <repo>` and the recorded method passes, and `-r` still reads as rebase
- #916 plain repo merge: In scope — A ready plain merge into a repository with no Hard Eng passes the guard
- #916 refused cases: In scope — A plain merge into a repository with no Hard Eng is refused with its reason
- #916 repo with Hard Eng: In scope — A plain merge into a repository with Hard Eng still needs ship
- #916 no added time: In scope — Commands that are not a plain merge load no new module and add no measurable time
- #916 marker read once: In scope — The base marker is read once through `gh api`
- Report point 1, measure crash with an open dialog: In scope — Measure does not crash when a landmark parent is not measured
- Report point 2, near-edge on transparent row buttons: In scope — Text in a transparent full-width row button is judged by its text start
- Second report, search text button counted from the whole form: In scope — A form's own submit button that is not beside an icon search box is no search text button
- Second report, reply to the reporting thread: Proposal — a message to that thread after the release, not code; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #927 per-test tool installs: In scope — Tests with their own temporary folder install the browser tools once per worker
- #927 install tests keep their own folder: In scope — Tests of the install keep their own folder and their fake provisioning
- #927 measure before and after: In scope — Disk use and wall time of the browser test files are recorded before and after the fix
- #927 CI shard numbers: Proposal — they come from this PR's own CI run and go in the next PR's plan; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #927 task cleanup of old pytest folders: Proposal — the next PR, with the #912 cleanup; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #927 standard (comment): Proposal — the next PR; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Report point 3, old findings on a changed page: Proposal — no change; a changed page keeps the no-findings rule (HE-DEBT-SHRINK-ONLY); yes — user, "hard eng is hard for a reason" (this session)

## Repository context

Owners: `.hooks/merge_guard.py` (typed merge rule), `.hooks/plain_repo_merge.py` (no-Hard-Eng merge check), `.hooks/review_bypass.py` (`head_checks_problem`), `.hooks/shipping.py` (`_pull`, `_compare`, `merge_settings`, `_graphql_pull`), `.hooks/ui_shape.py` (`cont`, `fullBleed`), `.hooks/ui_alignment.py` (near-edge items), `.hooks/ui_measure.py` (field-control), `tests/conftest.py` (test temporary folders).
Same cause: #920 — the guard lowercases the command to match words; only the plain merge path reads flags, so only it moves to case-kept words; other upper-case flags such as `-F` and `-A` are read with their case on that path too. Measure crash — every reader of `cont` reads `info`; the fix is at `cont`, so no reader needs a guard.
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
- [x] Commands that are not a plain merge load no new module and add no measurable time → `tests/test_merge_refusal.py::test_any_other_merge_form_keeps_the_ship_rule_and_reads_nothing` (13 forms) and hook timing: the old and new hook differ by less than the ±0.4 ms run-to-run noise.
- [x] The base marker is read once through `gh api` → `tests/test_merge_refusal.py::test_a_ready_plain_merge_in_a_repo_with_no_hard_eng_passes_the_guard` counts one marker read in each of its 6 cases.
- [x] Measure does not crash when a landmark parent is not measured → `tests/test_ui_alignment_browser.py::test_a_landmark_the_measure_leaves_out_is_not_a_container` (display contents, a sticky zero-height header, hidden parent, modal panel in main, placed modal in header), each at 390 and 768 px, the widths of the report: all 5 crashed with the `fullBleed` error before the fix; after it each gives one 12 px edge finding inside its dialog.
- [x] Text in a transparent full-width row button is judged by its text start → `tests/test_ui_row_buttons_browser.py::test_text_in_a_transparent_row_button_lines_up_with_the_field_text` (6 cases): the plain and wrapped rows failed at 322 and 335 before the fix and pass after; near misses still found: a bordered row at 335 against the select box at 322, and row text at 330 against select text at 335. Round 1 cases: a `display: contents` wrapper inside the row failed before and passes after; an icon-led row in a flex wrapper is still judged by its icon (`[322, 335]`); a label at the select edge above the rows gives no finding (`test_a_label_at_the_select_edge_above_text_led_rows_is_no_finding`). Round 2: an icon wrapped two levels deep before a title and subtitle is still judged by its icon (failed before, passes after); a full-width row with a visible 1 px border gives no finding.
- [x] A form's own submit button that is not beside an icon search box is no search text button → `tests/test_ui_variants.py::test_real_patterns_that_look_like_faults_are_not_findings[icon-search-in-a-form-with-its-own-save]` (Save below) and `[icon-search-with-save-on-its-row]` (Save on the same row, a field between): each failed at 390 before the fix, passes after; the true fault still found: `test_real_variants_of_each_field_and_text_fault_are_found[icon-search-with-a-text-button]`.
- [x] Tests with their own temporary folder install the browser tools once per worker → `tests/test_browser.py::test_tests_with_their_own_temporary_folder_install_the_tools_once`: two installs before the fix, one after.
- [x] Tests of the install keep their own folder and their fake provisioning → `tests/test_browser.py::test_installs_like_other_tools`, `test_each_tool_path_installs_chrome_once` and `test_parallel_first_runs_install_chrome_once` set their own tool folder through `no_provision`/`shared_tool_folder` and pass.
- [x] Disk use and wall time of the browser test files are recorded before and after the fix → N/A — a measured run, not a test: 4 workers on this Mac: with a temporary folder per test, before the fix 19 tests took 91 s with a 1.65 GB peak (4 failed on Chrome download time limits); after it all 308 passed in 266 s with a 212 MB peak; plain develop 307 passed in 490 s at a 6.4 MB peak, after the fix 308 in 301 s at 12.7 MB (machine load differed, so the time gap is not a speed claim).
- [x] A new Flutter app declares only the packages its code imports, so its unused dependency check passes on Flutter 3.50.2 → N/A — the proof is the CI `new project (scaffold-flutter)` job, which failed on this PR with `unused pub dependency flutter_localizations`; Flutter 3.50.2 generates `app_localizations.dart` from `material_ui`, so the starter no longer needs `flutter_localizations`; on 3.50.2 here, the starter without it passes `flutter pub get`, `flutter gen-l10n`, `build_runner`, `flutter analyze` and its test; with the scaffold's `analysis_options.yaml` and `flutter test --coverage`, `dart-decimate` 0.0.82 `check . --threshold 0 --strict` reported the CI finding at `pubspec.yaml:12` before the fix and passes with 0 findings after it.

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
Evidence: 1800 tests in the 45 files that read the changed modules or the rule text passed; after the review fixes, `tests/test_ui_alignment_browser.py` and `tests/test_ui_row_buttons_browser.py` (89 together), the 13 other measure files (446), `tests/test_merge_refusal.py` comment cases and `tests/test_skill_links.py` (14) passed; the 94 files that name the tool folder passed in the #927 builder run (pytest-cov shard tests with `--with pytest-cov`); 16 static gates and the Semgrep performance and python rules on the changed hook files passed; independent review clean after 5 rounds before the Flutter starter repair; round 6 on that repair found two plan faults (an unrun `dart-decimate` proof and this line claiming a review not yet run), both fixed; the result for the fix is in the challenge record.
E2E: N/A — agent tool commands with no user journey; the hook and measure tests drive the real hook and a real browser.
Real service: N/A — GitHub reads run read-only on real PRs in the builder run; no write to an outside service.
AI calls: N/A — no AI call.
Retro: Two lasting points. A builder's `git bisect run` passed `GIT_DIR` into tests, and a bare init turned the shared repository bare; filed as #930 for the next PR. A rule-text agent case counts only when its actions show the agent read the changed file; the routing case did not read `checks.md`, `delivery-promotion` did.

Delivery target: Merge
Delivery: Pending — required remote proof.
