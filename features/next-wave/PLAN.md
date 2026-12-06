# Next wave: one picture identity, a PR hook that reads like bash, and the mutation report in CI

Status: Complete

## Outcome + scope

Issues #888, #890 and #889 are fixed on one branch. `look` tells which screen a picture shows in one place; the PR text hook and the merge guard read ANSI-C quotes, heredocs, quoted substitutions and line joins as bash does; and under `pre_push_checks: "ci"` the push runs only the commit secret scan while the mutation report runs in the CI tests job. Non-goals: other look carry rules and the CI workflow layout.

## Sources + coverage

Sources: issue #888 body read in full; issue #889 body read in full; issue #890 body read in full; the coordinator's builder brief read in full.
Reviewer: A second reader that read only the three issues, the brief and this plan found source items with no row (exact name and digest first, the renamed-copy rule, one read of the capture records, released-writer form for each table row, no extra CI round, the real-bash table, the brief's build rules), no named test for two table rows, no case 4 closing-read observable, and the stored-route fallback against the issue's released-writer rule. Each now has a row, a Test column or a line; the fallback stays, with the reason under Risks.
Deliverables: None

- #888 one owner for picture identity, reading the capture records once for both consumers: In scope — Earlier findings, closing reads and the dispute call one owner, which reads the capture records once per run
- #888 rule: match the exact capture file name and digest first; resolve a renamed copy by digest only when the digest names one route; a route-less or bare entry is a fallback: In scope — answer table
- #888 rule: pin each table row with a test in the released writer's form: In scope — one test for each answer-table row, with stored entries in the released writer's form
- #888 case 1, same name on two routes: In scope — Same file name on two routes (#888 case 1)
- #888 case 2, released-writer entries: In scope — Same bytes on two routes with released-writer entries (#888 case 2)
- #888 case 3, renamed copy: In scope — A renamed copy reused for another route (#888 case 3)
- #888 case 4, routed entry wins in any order: In scope — A routed finding wins over a route-less or bare clean record in any record order (#888 case 4)
- #890 case 1, ANSI-C quote hides a write: In scope — An ANSI-C quote cannot hide a later PR write (#890 case 1)
- #890 cases 2 and 3, false refusals: In scope — A heredoc body or a joined comment that only mentions `gh pr edit` passes (#890 cases 2 and 3)
- #890 hook time: In scope — The PR hook is no slower
- #889 push runs only the secret scan: In scope — Under "ci" the push runs only the commit secret scan
- #889 mutation report in the CI tests job: In scope — The CI tests job prints the mutation report once per package
- #889 `testing.md` points to the CI run: In scope — `testing.md` points to the survivors in the PR's CI run
- #889 local run on request: In scope — `mutation --base <ref>` still runs it locally
- #889 timings: In scope — the local push time and the CI tests job time before and after
- #889 no extra CI round: In scope — no job or CI round is added
- #890 cases go into the real-bash table test: In scope — the real-bash table tests, which run each command through bash with a `gh` function that records its calls
- Brief build rules (failing test first, static gates, hot paths, first-party list, shard weight, rule-text readers, Complete check): In scope — The brief's build rules

## Repository context

Owners: `.hooks/look_pictures.py` (new: `Pictures`, the picture identity), `.hooks/look_records.py` (look records and earlier findings), `.hooks/look_ends.py` (closing reads), `.hooks/look_dispute.py` (`frame_routes`), `.hooks/merge_guard.py` (`command_segments`, now with the bash reader), `.hooks/pr_create_check.py` (PR text hook), `.hooks/polling.py` (the word prefilters), `.hooks/ship_actions.py` (pre-push), `.hooks/process_group.py` (`ci_duties`), `.hooks/gate_runner.py` (`check`), `.hooks/mutation.py` (report).
Same cause: #888 has three route lookups: `ends_of` (digest only), `earlier_findings` (file name only) and `look_dispute.frame_routes` (file name and digest). The first two now call `look_pictures.Pictures`, and `frame_routes` moves into it. Moving it changes two corners on purpose: a capture with an empty route names no route, and the bytes of a renamed copy name one route only when every capture of those bytes does. `_recorded_routes` in `look_records.py` stays: it picks the Decision lines for the input key of each image and has only digests, and a change there changes the stored keys of every record. #890: the PR hook's `_bash_view` dropped comments as bash does, but `merge_guard.command_segments` read the same commands with shlex, so the merge guard had the same holes (`$'\''`, `"$(...)"`, a heredoc fed to bash), and both word prefilters missed a word that an ANSI-C quote spells. The reader moves to `command_segments`, and both prefilters read any command with `$'`. #889: `push_checks` and `check_pushes` hold the only local mutation run.
Single source: picture identity → `look_pictures.Pictures`; searched `.hooks` for `browser_record_files` route reads and `"picture"`. The bash reading of a guarded command → `merge_guard.bash_view`, called only from `command_segments`; searched `.hooks` for `shlex` readers of a Bash command (`gitlab_merge` reads through `command_segments` too). The mutation limit → `pre_push_mutation_seconds` in the base policy; the CI duty → `process_group.ci_duties`, which replaces `ci_edits`.

### #888 answer table

A picture is its file name and the route of its capture. A stored entry has file f, digest D and maybe a stored route s (from its `picture`).

| Stored entry or new capture | Capture records now | Route | Test in `tests/test_look_pictures.py` |
| --- | --- | --- | --- |
| Routed or released-writer entry | a record of f with D | that record's route; s is ignored | `test_a_released_writer_route_gives_way_to_the_capture_of_its_name_and_bytes` |
| Any entry; f has a record of other bytes | D is also captured under another name | none (fallback) | `test_a_recaptured_name_whose_old_bytes_another_route_holds_falls_back` |
| Any entry; f has a record of other bytes | D has no capture | s | `test_another_route_under_the_same_default_name_gets_no_finding` |
| Renamed copy (f has no record) | the captures of D name one route | that route | `test_a_renamed_copy_reused_for_another_route_gets_no_finding` |
| Renamed copy (f has no record) | the captures of D name two or more routes | none (fallback) | `test_a_renamed_copy_of_bytes_that_two_routes_show_falls_back` |
| Routed or released-writer entry | no capture of D, no record of f | s | `test_a_picture_with_no_capture_record_is_a_fallback_match_for_a_routed_entry` |
| Route-less or bare entry | no capture of D | none (fallback) | `test_a_route_less_or_bare_entry_alone_is_a_fallback_match`, `test_a_routed_finding_wins_over_a_route_less_clean_record_in_any_order` |
| New capture, same name | a record of f with D | that record's route | every test above with a capture |
| New capture, same bytes as a capture of another route | a record of f with D | its own record's route | `test_a_released_writer_route_gives_way_to_the_capture_of_its_name_and_bytes` |
| New picture with no capture record | none | none (fallback) | `test_a_picture_with_no_capture_record_is_a_fallback_match_for_a_routed_entry` |

Every test writes each stored entry in the released writer's form: `picture` as `<file> <route>` with the route the writer stored, `picture` as the bare file name, or no `picture` for a writer before routes. Each test asserts both observables: whether the earlier finding comes back, and whether the read is a closing read.

Match: the same file and the same route is a match. The same file where one side has no route is a fallback match, used only when no record holds a match, in any record order. The newest record at the best level decides the carry. A read entry that matches makes a closing read. A route of an empty string counts as no route.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: The coordinator's builder brief authorizes the build and local commits; no push, PR or merge here.

## Acceptance + steps

- [x] Same file name on two routes (#888 case 1): no carry and an open read → `tests/test_look_pictures.py::test_another_route_under_the_same_default_name_gets_no_finding`
- [x] Same bytes on two routes with released-writer entries (#888 case 2): the finding comes back in a closing read → `tests/test_look_pictures.py::test_a_released_writer_route_gives_way_to_the_capture_of_its_name_and_bytes`
- [x] A name captured again whose old bytes another route still holds: a fallback match → `tests/test_look_pictures.py::test_a_recaptured_name_whose_old_bytes_another_route_holds_falls_back`
- [x] A renamed copy reused for another route (#888 case 3): no carry and an open read → `tests/test_look_pictures.py::test_a_renamed_copy_reused_for_another_route_gets_no_finding`
- [x] A renamed copy of bytes that two routes show: a fallback match → `tests/test_look_pictures.py::test_a_renamed_copy_of_bytes_that_two_routes_show_falls_back`
- [x] A routed finding wins over a route-less or bare clean record in any record order (#888 case 4): the finding comes back and the new read is a closing read → `tests/test_look_pictures.py::test_a_routed_finding_wins_over_a_route_less_clean_record_in_any_order` (four rows)
- [x] answer table: one test for each answer-table row, with stored entries in the released writer's form → N/A — a plan rule; the Test column names one test for each row, and the lines above cite each one
- [x] A route-less or bare entry alone: a fallback match → `tests/test_look_pictures.py::test_a_route_less_or_bare_entry_alone_is_a_fallback_match`
- [x] A picture with no capture record under a routed entry's name: a fallback match → `tests/test_look_pictures.py::test_a_picture_with_no_capture_record_is_a_fallback_match_for_a_routed_entry`
- [x] Earlier findings, closing reads and the dispute call one owner, which reads the capture records once per run → `tests/test_look_pictures.py` (every test calls `earlier_findings` and `ends_of` with one `Pictures`) + `tests/test_look_dispute.py` (the dispute routes) + `tests/test_look_ends.py::test_the_first_read_of_another_route_under_the_same_name_is_open`
- [x] An ANSI-C quote cannot hide a later PR write (#890 case 1), also when the quote spells `gh` or `edit`; the issue's two-line command is a row → `tests/test_pr_create_check.py::test_the_hook_refuses_each_command_where_bash_runs_a_pr_body_write` (the `$'` rows). This and the next two lines are the real-bash table tests, which run each command through bash with a `gh` function that records its calls
- [x] A heredoc that bash runs, a substitution in an unquoted heredoc or inside double quotes, `<<-` and a here-string are still refused → `tests/test_pr_create_check.py::test_the_hook_refuses_each_command_where_bash_runs_a_pr_body_write` (the heredoc and substitution rows)
- [x] A heredoc body or a joined comment that only mentions `gh pr edit` passes (#890 cases 2 and 3) → `tests/test_pr_create_check.py::test_the_hook_passes_each_command_where_bash_runs_no_pr_body_write`
- [x] The merge guard reads commands with the same reader, so the same forms cannot hide a merge → `tests/test_merge_refusal.py::test_direct_merge_needs_a_passed_ship_record` (the `$'`, `"$(...)"` and heredoc rows) + `tests/test_merge_refusal.py::test_near_misses_and_a_recorded_merge_stay_allowed` (two new rows)
- [x] The PR hook is no slower → N/A — a timing, not a test; measured in Verification
- [x] Under "ci" the push runs only the commit secret scan, with no prepared copy → `tests/test_push_check.py::test_a_base_that_leaves_checks_to_ci_runs_only_the_secret_scan_with_mutation_on`
  Removed test: tests/test_push_check.py :: test_a_base_that_leaves_checks_to_ci_still_runs_the_secret_scan_and_the_mutation_report :: it asserted the old three push steps; test_a_base_that_leaves_checks_to_ci_runs_only_the_secret_scan_with_mutation_on asserts the one step that stays
  Removed test: tests/test_push_check.py :: test_a_base_that_leaves_checks_to_ci_sets_up_the_copy_when_mutation_will_run :: it asserted a prepared copy for the local mutation run, which is gone; test_a_base_that_leaves_checks_to_ci_runs_only_the_secret_scan_with_mutation_on asserts the copy is not prepared
- [x] The CI tests job prints the mutation report once per package across no shard, `rest`, numbered and `merge` jobs → `tests/test_mutation.py::test_the_ci_jobs_print_the_mutation_report_once_for_each_package`
- [x] Only in CI, under a base policy of "ci" with a limit above 0 → `tests/test_mutation.py::test_the_ci_job_prints_no_mutation_report_unless_the_base_leaves_checks_to_ci` + `tests/test_mutation.py::test_a_local_check_prints_no_ci_mutation_report`
- [x] Only after the gates pass and edit nothing, and it never fails the job → `tests/test_mutation.py::test_the_ci_job_prints_the_report_only_after_its_gates_pass_and_edit_nothing` + `tests/test_mutation.py::test_a_failing_ci_mutation_report_never_fails_the_job`
- [x] It stops before the job time limit → `tests/test_mutation.py::test_the_ci_mutation_report_stops_before_the_job_time_limit`
- [x] `mutation --base <ref>` still runs it locally → N/A — the command path is unchanged; a run of `python3 .hooks/hard-eng.py mutation --base HEAD~1 --in-place --seconds 120` on a scratch commit printed the report header, recorded in Verification
- [x] Measure the local push time and the CI tests job time before and after → N/A — a timing, not a test; measured in Verification
- [x] The report runs inside `check` in the CI jobs that exist, so no job or CI round is added → `tests/test_mutation.py::test_the_ci_job_prints_the_report_only_after_its_gates_pass_and_edit_nothing` (`check` calls `ci_duties` in place of `ci_edits`; the workflow files are unchanged)
- [x] The brief's build rules: failing test first for each fix, static gates, hot paths, `look_pictures` in `known_first_party`, a weight for `tests/test_look_pictures.py`, the rule-text readers and the Complete check → N/A — process steps; results in Verification
- [x] `testing.md` points to the survivors in the PR's CI run → `tests/test_skill_links.py::test_distributed_skill_links_resolve` + `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit` + the Reader check in Verification
- [x] Round 1 review fix, merge guard and PR hook: a substitution inside double quotes, in backticks or in an expanding heredoc is read as bash reads it (ANSI-C quotes, `\)` and `\"` escapes, `case` patterns, `#` comments, backslash line joins), a bare `case` word in a substitution is refused, and a heredoc holding `\"` or ending in `\` is no longer refused falsely → `tests/test_pr_create_check.py::test_the_hook_refuses_each_command_where_bash_runs_a_pr_body_write` (11 new rows) + `tests/test_pr_create_check.py::test_the_hook_passes_each_command_where_bash_runs_no_pr_body_write` (3 new rows) + `tests/test_merge_refusal.py::test_direct_merge_needs_a_passed_ship_record` (8 new `REFUSED` rows) + `tests/test_merge_refusal.py::test_near_misses_and_a_recorded_merge_stay_allowed` (2 new `ALLOWED` rows). Red on the base code: 11 PR hook rows failed (10 refuse rows and one pass row) and 22 merge guard rows failed. Green: 587 passed across `tests/test_pr_create_check.py`, `tests/test_merge_refusal.py` and `tests/test_gitlab_merge_guard.py`
- [x] Round 1 review fix, the hook is no slower → N/A — a timing, not a test; compiled, interleaved, 60 runs each side, 2 rounds, medians of the quieter round 2 in Verification
- [x] Round 1 review fix, look picture route: a newer routed finding wins over an older route-less clean record when the picture has no route of its own → `tests/test_look_pictures.py::test_a_newer_routed_finding_wins_over_an_older_route_less_clean_record_for_a_picture_with_no_route`. Red on the base code (False, True), green after; `tests/test_look_pictures.py`, `tests/test_look_facts.py`, `tests/test_look_carry.py` and `tests/test_record_store_shared.py`: 120 passed

## Baseline + execution

Result: Passed
Evidence: A clean copy of the start commit e0bd96660 ran the focused files `tests/test_look_ends.py`, `tests/test_look_carry.py`, `tests/test_look_dispute.py`, `tests/test_record_store_shared.py`, `tests/test_look_facts.py`, `tests/test_pr_create_check.py`, `tests/test_ship_actions.py`, `tests/test_mutation.py`, `tests/test_push_check.py` and `tests/test_pre_push_challenge_and_speed.py`: 419 passed.
Execution: One builder, slices in order 888, 890, 889, one commit or more per slice.

## Risks + recovery

A capture record is overwritten when a screen is captured again under the same name, so the table falls back to the stored route. Dropping the stored route there would make issue cases 1 and 3 carry the finding to the other route, since a fix and a new capture is the normal flow. Stated limit: two pictures with the same bytes whose capture records are both gone keep the released writer's route, which can be the other picture's route; with no capture left, nothing better names the route.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Failing first: the 12 tests of `tests/test_look_pictures.py` failed before the owner existed (the issue's own table gives the wrong results of the old code for cases 1 to 4); 7 PR hook rows failed before the reader (the ANSI-C and quoted-substitution writes passed, the heredoc and joined-comment commands were refused); on a clean copy of e0bd96660 the new merge guard rows failed 10 times (two hidden merges passed, two harmless commands were refused); 6 prefilter rows failed; the CI mutation tests failed with no `ci_report`, and the push test saw the old three steps. After: the look files (`tests/test_look_pictures.py`, `tests/test_look_ends.py`, `tests/test_look_carry.py`, `tests/test_look_dispute.py`, `tests/test_record_store_shared.py`, `tests/test_look_facts.py`) 173 passed; `tests/test_pr_create_check.py`, `tests/test_merge_refusal.py`, `tests/test_gitlab_merge_guard.py` and `tests/test_polling.py` 576 passed; `tests/test_mutation.py`, `tests/test_push_check.py`, `tests/test_ship_actions.py`, `tests/test_gate_runner_ci_owned.py` and `tests/test_pre_push_challenge_and_speed.py` 199 passed. Bash against the hook on the same 31 inputs (both real-bash tables plus 9 more forms): 31 agree. Hook time, compiled, interleaved, 2 rounds of 25 runs against origin/develop 5a77d3293: whole hook process median 21.3 against 21.5 ms for a plain command, 33.3 against 33.8 ms for a PR write, 31.4 against 31.0 ms for a 60-line heredoc command; the PR check alone 77 to 79 µs against 74 µs, and `_bash_view` alone 36 against 85 ns on a plain PR write. Push time, replay on the push test project with the default 120 s mutation limit and a "ci" base, 2 rounds: 2.23 and 2.07 s with three steps (secret scan, quick check, mutation report) before, 1.05 and 0.99 s with the secret scan only after; a real project also drops its dependency install and up to 120 s of mutants. CI tests job: Hard Eng's own policy sets `pre_push_mutation_seconds` to 0, so its CI does not change; for a project with the default, the job that runs a package's tests gate adds the report after its gates, capped by 120 s and the time left of `ci_seconds`; a real small Python package report took 7.5 and 8.7 s (`tests/test_mutation.py::test_python_mutation_reports_real_survivors_on_changed_lines`). Local command: `python3 .hooks/hard-eng.py mutation --base HEAD~1 --in-place --seconds 120` on a scratch commit printed the report header. Static gates passed (scratch runner, which skips Semgrep); Semgrep `p/python`, `python.yaml` and `performance.yaml` found nothing in the touched hook files; `hot-paths` found 0. Writing Great Skills Reader: findings fixed (see Sources). Not run here: the full suite, the security and performance gates (CI runs them); the judge cases on the changed rule text ran later (see the judge lines below).
Rebase: the base branch gained 14 commits while this branch was built, so the branch was rebased onto its tip. Two files overlapped. `look_dispute.frame_routes` keeps the call to `Pictures.route`, which already skips a capture with no route, as the base's fix does. `he-ship/references/checks.md` keeps the base's "(Fallow, dart-decimate)" and this branch's push text. On the rebased tree: the look, dispute, renamed-copy and push tests (190) pass; the rule-text readers (498 before the rebase, 150 after) pass; the PR hook and merge guard tests (538) pass; static gates, `hot-paths` (0 findings), the security gate's Semgrep rules on the 13 changed hook files (0 findings) and `tests/performance` (4) pass; on the final commit the push stop, ship action, look facts, record store, polling, base-branch and hook length tests (245) pass; `check --base origin/develop --plan-stage Complete` passes. The types gate found one empty-list reset in the bash reader after the rebase; it now clears the list in place.
E2E: N/A — hook and CLI behavior, proved by the focused tests that run the real commands.
Real service: N/A — no service is called.
Retro: Escaped bugs #888 and #890, and the merge guard and prefilter holes of the same reader → their test rows above, each failing on the revision with the bug. HE-FILE-LENGTH on `look_records.py` first failed in another test file, not in my static run → Ran too late: the scratch static runner has no file length check; the builder brief step should also run `python3 .hooks/hard-eng.py check --static --base origin/develop`. Reader findings on the rule text → fixed; the Reader step already exists. A test that compared a time limit exactly → fixed with a one-second margin.
Round 1 fixes after the first independent review: the merge guard and PR hook read a substitution inside double quotes with the bash view, find its closing `)` as bash does and scan expanding heredoc bodies directly; the look picture route returns an exact match only for a non-empty stored route. Hook time, compiled, interleaved, 60 runs each side, 2 rounds against the commit before the fix, medians of round 2 (new against old): PR write 72.85 against 72.30 ms, merge command 29.33 against 27.72 ms, `ls` 24.01 against 24.10 ms, a double-quoted substitution 23.69 against 23.34 ms, a commit message heredoc 35.72 against 36.03 ms (the old code refused that command falsely; the new code reads it in full). Round 1 was noisy (PR write +5.19 ms, the others -1.5 to +1.4 ms); both rounds ran on the same path for plain commands, so the differences are noise, not added work. Static gates passed, `hot-paths` found 0 and Semgrep performance rules found 0 on the touched hook files. `look` is a command, not a hook event, and the route fix adds one truthiness test, so it was not timed.
Rule text judge runs: `he-ship/references/checks.md`, `he/references/testing.md` and `he/references/workflow.md` were read by a delivery-promotion run with Claude claude-opus-5-5 (PASS, `checks.md`) and with Codex gpt-6-astra (PASS, `checks.md` and `workflow.md`), and by a review-only run with Codex (PASS, `testing.md` and `workflow.md`), at the commits that held their changed lines. Reader record for these files: see Evidence ("Writing Great Skills Reader: findings fixed").
Not checked: the Complete gate is the only run of the full local check; the full suite, security and performance gates (left to CI); `challenge` and `look` on the fixes; the merge guard rows run the hook only, and bash running the same commands is shown by the matching rows of the PR hook table.

Review declined: features/next-wave/PLAN.md:114 Missing required Claude and Codex `tests/agent_checks.py --judge` runs on changed rule text :: the judge cases that read the changed text of this plan's files now ran with both clients and passed (delivery-promotion and review-only, see the line above); no judge case reads every changed rule file, because no case prompt or rubric in tests/agent_checks.py names the gates.md Parallelism row, craft.md, new-design.md, the DESIGN.md template or challenge.md (the design-research-established-app case, which reads ux.md, design-research.md and plan-checks.md, now passes with Claude claude-opus-5-5 and Codex gpt-6-astra at the head after the label rule fix, where Codex failed three times before it, once on develop); the 18 cases not run (planning-only, builder-target, hosted-greenfield, source-coverage, continue-approved, outside-service, routes-to-plan, routes-to-review, routes-to-ship, routes-to-research, routes-to-security, repeat-failure, escaped-bug, repeated-block, routine-ui-edit-skips-research, doc-audit-sealed-copy, pr-text-first and browser-proof) are Not checked, and no case was added for text that no rule asks a case for.

Delivery target: PR
Delivery: Pending — required remote proof.
