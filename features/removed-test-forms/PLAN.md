# Removed test lines that a deleted test file cannot cover

Status: Complete
Hotfix: "You build a Hard Eng hotfix to main. A client's live fix PR into its main is blocked on it" — the coordinator's brief of 12 Dec 2026 for issue #1212
Follow-up: None — the declined name-parsing points are rare, the file line covers each deleted file, and the coordinator's brief keeps name parsing out of scope

## Outcome + scope

A branch that deletes whole test files can record them in its plan, so HE-NO-SWITCH-OFF no longer counts their assertion lines as lost. A named `Removed test:` line keeps quote marks that belong to the test name, and the failure text prints each lost named test the way Hard Eng names it. Non-goals: parsing `${...}` nesting in Dart or JS test names (the file line covers deleted files), any other rule, PRs into installed projects.
Journeys: N/A — Hard Eng has no app screens; the change is the changed-lines check and its text.

## Sources + coverage

Sources: issue #1212, read in full; the coordinator's brief of 12 Dec for #1212, read in full; the shared builder brief of 12 Dec, read in full
Reviewer: `challenge --local`, one first round and one closing round on the delta
Deliverables: None

- Issue #1212 problem 1 and suggestion 2, a name that ends in a quote mark never matches: In scope — a `Removed test:` line built from that printed text, bare or with the name in backticks, passes
- Issue #1212 problem 2, a `${...}` name that holds a quote is cut: Proposal — `${...}` nesting stays unparsed, and the file line covers a deleted file that holds such a name; yes — user, audit round 8 thread, 2026-11-11 ("This codebase is yours: what it's for and how it's built are your call")
- Issue #1212 problem 3 and suggestion 1, the top of a deleted test file has no name: In scope — for a deleted Dart test file with a helper `expect` above the first test and a `${...}` test name, passes
- Issue #1212 suggestion 3, the failure text prints the computed name: In scope — the failure text prints `test/a_test.dart :: clears "sent"`
- Coordinator's brief, the testing reference names the file form: In scope — the Strength row of `.agents/skills/he/references/testing.md` and the failure text name the file form
- Coordinator's brief, real proof on a client branch that retires an app: In scope — on a client branch that retires an app, the lost lines fall from 13 to 2 with the plan lines it holds

## Repository context

Owners: `.hooks/comments.py` (`REMOVAL`, `recorded_removals`, `lost_assertions`, `assertion_balance`, `whole_branch_balance`, the HE-NO-SWITCH-OFF text in `validate_suppressions`); `.agents/skills/he/references/testing.md` (Strength row).
Same cause: `recorded_removals` is the only reader of `Removed test` lines; searched `.hooks` for `Removed test`, `REMOVAL`, `tests lose` and `removed at`; no other reader.
Single source: the plan line forms → `comments.REMOVAL`; the test name → `comments.test_name`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
Hosts: the changed-lines check runs in every host and in CI; the failure text reaches Claude Code, Codex and Antigravity the same way.

## Acceptance + steps

- [x] Regression: `Removed test file: <path> :: <reason>`, built from the form the refusal prints or written as a list item with the path in backticks, for a deleted Dart test file with a helper `expect` above the first test and a `${...}` test name, passes; both forms fail while the file still exists, and the bare form fails when a dangling link replaces the file; a line for another path and a line with no reason still fail → `tests/test_comments_removals.py::test_a_removed_test_file_line_covers_only_a_deleted_file`, fixed in `.hooks/comments.py`
- [x] Regression: the failure text prints `test/a_test.dart :: clears "sent"`, and a `Removed test:` line built from that printed text, bare or with the name in backticks, passes; a title that starts with `::`, such as `::1 is loopback`, still reads as main reads it; a title that holds its own backtick marks, such as one that names a command option and a file, matches bare or inside a double-backtick wrapper → `tests/test_comments_removals.py::test_a_named_removal_keeps_quote_marks_and_the_message_prints_the_name`, fixed in `.hooks/comments.py`
- [x] The existing backtick, wrong-name, wrong-file and no-reason rows keep their result → `tests/test_comments.py::test_planned_removal_with_a_reason_allows_only_the_named_test`
- [x] The new tests live in `tests/test_comments_removals.py`, so `tests/test_comments.py` stays under 1,000 lines and the hotfix stays under 200 changed lines; the full-check mirror runs the new file → N/A — test placement; `tests/test_full_check_keeps_added_cases.py` lists the new file in its sources
- [x] Rule text: the Strength row of `.agents/skills/he/references/testing.md` and the failure text name the file form and say it covers only a file gone at the head → N/A — rule text; Writing Great Skills Reader pass, 4 points fixed; `tests/test_skill_links.py`, `tests/test_challenge_carry.py` and `biome ci` check it; no `tests/agent_checks.py` case reads `testing.md` or the removal forms, so a judge case would not exercise this text
- [x] Logic: on a client branch that retires an app, the lost lines fall from 13 to 2 with the plan lines it holds, while 65 are gained; the 2 left are nameless blocks in files that still exist, and a file line for one of them does not cover it → N/A — read only, with a script in the task's scratch folder that loads this `comments.py`
- [x] Logic: hook work reads "yes" on counts for every entry; the first `REMOVAL` pattern with two branches cost 223 more pre-push calls to compile, so one pattern reads both forms and Python splits the name from the reason → N/A — measured with `hook_work.py --base origin/main` and a count by function; result in Verification
- [x] `.hooks/comments.py` stays under 1,000 lines → N/A — HE-FILE-LENGTH in `tests/test_comments_push_range.py::test_pre_push_accepts_a_test_the_branch_added_then_deleted`

## Baseline + execution

Result: Passed
Evidence: on main's code the red commit's tests fail (12 failed in `tests/test_comments_removals.py`); on the client branch main's code counts 13 lost lines against 12 gained
Execution: one builder in this worktree: the failing tests, then the fix; review through `challenge`, one first round and one closing round on the delta.

## Risks + recovery

- A file line could hide lost assertions of a file that stays; the line covers a path only when that path is gone at the head, a link included. Recovery: revert the hotfix.

Review declined: .hooks/comments.py:682 one backtick-wrapped `Removed test:` line covers two removed tests whose titles differ only by wrapping backticks :: two tests in one file whose titles differ only by backticks, both removed, are rare; main's reader also took the unwrapped name.
Review declined: .hooks/comments.py:672 .hooks/plans.py:71 the reader takes plan lines from any file named `PLAN.md`, not the plan checker's lookup :: main's reader used the same name test, and this hotfix does not change which files hold plan lines.
Review declined: .hooks/comments.py:702 .hooks/comments.py:502 when Git pairs a deleted test file with a similar new file as a rename, its removed lines sit under the new path, so the file line for the old path does not cover them :: an app retirement deletes its test files and adds no near copy; the diff reader is unchanged from main, and named `Removed test:` lines for the new path cover a real rename.
Review declined: .hooks/comments.py:957 .hooks/comments.py:711 two suites in one file that each lose a test of the same name print that name once :: one `Removed test:` line covers every removed test of that name in the file, as main's reader did, so the printed name is the one line to write.
Review declined: .hooks/comments.py:954 a later push that restores a deleted test file passes the push range, and only the whole-branch check refuses the lost tests :: CI judges the whole branch and refuses it with the lost tests printed; the push-range design is unchanged from main.

Review declined: .hooks/comments.py:966 a JavaScript test title that spans lines puts a raw newline into the failure text :: a test title with a raw newline is rare, and no plan line can hold one; the file line covers a deleted file, and the failure text already prints the code's own paths unchanged.
Review declined: .hooks/comments.py:711 .hooks/comments.py:658 `TEST_NAME` stops at an escaped quote, so two titles that start `doesn\'t` share one name :: the name reader is unchanged from main, and the coordinator's brief keeps name parsing out of this hotfix; a longer `TEST_NAME` pattern also costs hook work at every load.
Review declined: .hooks/comments.py:650 a test title that holds `::`, such as `formats IPv6 ::1`, cannot be written as a plan line :: main's plan line splits at the first `::` the same way; such titles are rare, and a deleted file takes the file line.
Review declined: .agents/skills/he/references/testing.md:16 features/removed-test-forms/PLAN.md:43 no Claude or Codex judge case read the changed row :: no `tests/agent_checks.py` case reads `testing.md` or the removal forms, so a judge run would not exercise the row; the Writing Great Skills Reader read it, and the failure text that agents see is tested.
Review declined: .hooks/env_config.py:26 .hooks/local_stack_setup.py:175 .hooks/env_config.py:328 .hooks/env_config.py:334 .hooks/env_config.py:331 .hooks/env_config.py:386 .hooks/env_config.py:251 .hooks/env_config.py:361 .hooks/local_stack_setup.py:585 .hooks/local_stack_setup.py:622 .hooks/env_config.py:511 .hooks/env_config.py:382 .hooks/env_config.py:346 .hooks/env_config.py:272 nine points on the deploy reader and the Sentry notice :: this branch does not change these files, and no closing delta touches them; the review range began on develop, so it read main's earlier hotfix for #1192, which features/sentry-hosted-sources/PLAN.md follows up.
Review declined: .hooks/hook_chain.py:324 tracked worktree hooks with gitignored local pre-push fails inference in fresh clone :: the join carries this hook-path inference unchanged from main's landed hotfix #1283, which its own PR reviewed; a fault in landed code gets its own issue and PR on develop.
Review declined: .hooks/ci_setup.py:687 setup_written skips checking a missing planned post-checkout.project companion copy :: the join carries setup_written unchanged from main's landed hotfix #1283, which its own PR reviewed; a fault in landed code gets its own issue and PR on develop.
Review declined: .hooks/hook_chain.py:336 .hooks/hook_chain.py:334 matches_planned ignores git file mode on post-checkout.project and follows symlinks :: the join carries matches_planned unchanged from main's landed hotfix #1283, which its own PR reviewed; a fault in landed code gets its own issue and PR on develop.
Review declined: .hooks/hook_chain.py:334 byte-exact comparison in matches_planned fails on CRLF ordinary setup files :: the join carries matches_planned unchanged from main's landed hotfix #1283, which its own PR reviewed; a fault in landed code gets its own issue and PR on develop.
Review declined: .hooks/debt_change.py:396 deleted-path matcher accepts a path followed by wildcard star :: the join carries this deleted-path cleanup rule unchanged from main's landed hotfix #1265, which its own PR reviewed; a fault in landed code gets its own issue and PR on develop.
Review declined: .hooks/ui_measure.py:790 .hooks/ui_measure.py:755 button-only toolbar before a second row loses [far] because lines excludes button text :: the join carries underTitle and lines unchanged from main's landed hotfix #1233, which its own PR reviewed; a fault in landed code gets its own issue and PR on develop.
Review declined: .hooks/ui_measure.py:784 sr-only hint between title block and action row stops the sibling scan :: the join carries underTitle unchanged from main's landed hotfix #1233, which its own PR reviewed; a fault in landed code gets its own issue and PR on develop.
Review declined: .hooks/ui_measure.py:788 .hooks/ui_measure.py:238 gradient-backed card directly below title misses boxed check in underTitle :: the join carries underTitle unchanged from main's landed hotfix #1233, which its own PR reviewed; a fault in landed code gets its own issue and PR on develop.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: `tests/test_comments.py` and `tests/test_comments_push_range.py` 382 passed; `tests/test_comments_removals.py` with its full-check mirror 24 passed; hook work against main on cite-or-die: pre-push "counts head <= base: yes" (571,357 calls against 571,451) at the final code, session and guard "yes", stop gave no verdict as it found nothing to check; `tests/test_skill_links.py` and `tests/test_challenge_carry.py` 103 passed; ruff, ruff format and pyrefly clean on the changed files; Semgrep `performance.yaml` 0 findings on `.hooks/comments.py`
E2E: N/A — changed-lines check text; the tests run the real check on real Git repositories.
Real service: N/A — the check reads local files and calls no service.
AI calls: N/A — no AI or paid-media call.
Retro: the plan line forms had no test for a deleted file or a quote-ended name; both now have one

Delivery target: Merge
Delivery: Pending — required remote proof.
Closes #1212
