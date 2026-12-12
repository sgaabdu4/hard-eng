# Release 2 step 1: carry a clean review across a Hard Eng update and run tests in a far-off time zone

Status: Complete
Parent: features/speed-release-2/PLAN.md

## Outcome + scope

A clean independent review carries to the rebased head when the base gained only Hard Eng files, `challenge` at the branch point shows the finished review, and every tests gate runs in a far-off time zone. Non-goals: any agent hook change, CI template changes, a carry when any project, review input, CI or hook file changed.

## Sources + coverage

Sources: N/A — this step covers the parent plan's step 1 rows; the parent lists the sources.

## Repository context

Owners:
- `.hooks/challenge_host.py`: `finished` (218-225) accepts a record only when `covers` is the current branch point; `shown` (271) and `host_review` (381-401) show a finished record only when `base is None`.
- `.hooks/challenge.py`: records per revision (271-273), `earlier_reviews` (293-318), `covered_point` (561-577), `reviewed_by` (765), `_has_clean_challenge` (850-863).
- `.hooks/update.py`: `maybe_installed` (816-829), `RULE_FILES`; `.hooks/rule_files.py`: `link_targets`, `prose_lines` (99-115).
- `.hooks/gitleaks_scan.py`: `run_gate_command` (373-379) already sets one variable for the freshness gate.
- Model to copy: `.hooks/look_records.py` `carried_record` (96-147), `branch_heads` (150-165).
Same cause: see the parent plan.
Single source: see the parent plan.

## Decisions + authorization

Blockers: None
Handoff: None
Decisions (mine):
- Carry rule, all must hold: tree clean; candidate head H0 in the branch reflog since its creation with a `clean` record whose `covers` is P0; P0 an ancestor of the current branch point P1; `git diff --raw --no-abbrev --no-renames --no-ext-diff P0 H0` equal to the same for `P1 H1`; `git log --format=%B` of both ranges equal; every file in `P0..P1` passes `update.maybe_installed`; none is a review input (`update.RULE_FILES`, `docs/requirements.md`, `.agents/models.json`, `.hooks/challenge.py`, `.hooks/challenge_host.py`, `.hooks/models.py`, anything under `.agents/skills/code-review/`, `.claude/skills/code-review/`, `.claude/rules/`, or any file `AGENTS.md` or the code-review references link at P1) and none is a CI or hook file (`.github/workflows/*`, `.gitlab-ci.yml`, `.husky/pre-push`). `git patch-id` is not used: it ignores whitespace.
- The carried record is written by the `challenge` command, so readers and hooks stay unchanged. All carry code lives in `challenge_host.py`.
- Branch-point fault: a `--base` that resolves to the branch point is treated like no base. `tests/test_challenge_host.py::test_a_base_asks_for_a_review_also_when_one_is_finished` keeps passing for other bases.
- Zone: `environment["TZ"] = "Pacific/Kiritimati"` for the tests role in `run_gate_command`, also when the job sets `TZ`; a test that needs a zone sets it inside the test.
Authority: see the parent plan.

## Acceptance + steps

Review carry:
- [x] A clean review carries across a rebase onto a base that gained only Hard Eng files → `tests/test_challenge_carry.py::test_a_clean_review_carries_across_a_rebase_onto_a_base_that_gained_only_hard_eng_files` (fails on the base).
- [x] A review does not carry when the base gained a project file → `tests/test_challenge_carry.py::test_a_rebase_does_not_carry_when_base_touches_connected_code_or_config`.
- [x] A review does not carry when the base changed a review input (`AGENTS.md`, a code-review reference, `.hooks/challenge.py`, `.agents/models.json`, a file `AGENTS.md` links) → `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_base_changed_a_review_input`.
- [x] A review does not carry when the base changed a CI or hook file (workflows, `.gitlab-ci.yml`, `.husky/pre-push`, the agent hook files, the Codex rules file, `.hooks/hard-eng.py`) → `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_base_changed_a_ci_or_hook_file`.
- [x] A review does not carry when the rebase changed one line of the change, and the changed patch never reaches the release proof → `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_rebase_changed_one_line_of_the_change` (the proof assertion fails on the earlier order).
- [x] A review does not carry when a commit message changed → `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_a_commit_message_changed`.
- [x] A review with findings or not done never carries → `tests/test_challenge_carry.py::test_a_findings_or_not_done_review_never_carries`.
- [x] A carried review counts for the push, and ship names where it came from → `tests/test_challenge_carry.py::test_a_carried_review_counts_for_the_push_and_ship_names_where_it_came_from`.
- [x] The round after a carry passes the earlier review text once → `tests/test_challenge_carry.py::test_the_round_after_a_carry_passes_the_earlier_review_text_once`.
- [x] A review does not carry when the base gained a project skill → `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_base_gained_a_project_skill` (ownership is proven by `update.proven_installed`, the owner `check` already uses; the test fakes the release proof, which needs the network).
- [x] A review does not carry when the base moved a hidden submodule pin → `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_base_moved_a_hidden_submodule_pin`.
- [x] A review does not carry when the base changed a file that only the override links → `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_base_changed_a_file_that_only_the_override_links`.
- [x] A review does not carry after a newer review with findings → `tests/test_challenge_carry.py::test_a_review_does_not_carry_after_a_newer_review_with_findings`.
- [x] A review does not carry when the base did not move → `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_base_did_not_move`.

Branch point:
- [x] A base at the branch point shows the finished review and opens no request → `tests/test_challenge_host.py::test_a_base_at_the_branch_point_shows_the_finished_review_and_opens_no_request` (fails on the base).
- [x] An unknown base is refused where no branch point is found → `tests/test_challenge_host.py::test_an_unknown_base_is_refused_where_no_branch_point_is_found`.

Test zone:
- [x] A tests gate runs in a far-off zone → `tests/test_gitleaks_env.py::test_the_tests_gate_puts_the_local_date_on_another_day_than_utc` (since #1051 the zone follows the UTC hour; the gate prints `-1200` or `+1400`, which also proves the zone data exists).
- [x] A zone set in the environment is replaced → `tests/test_gitleaks_env.py::test_a_zone_set_in_the_environment_is_replaced`.
- [x] The testing rules name clock, zone and locale faults → N/A — rule text in `.agents/skills/he/references/testing.md` (set clocks and zones inside the test, pin date formats through one helper, real iPhone limits stay stated), no behavior to test; a Writing Great Skills Reader check compared the old and new text (three sentences reworded: the zone name, the 10:00 UTC to midnight window, the en-GB locale); `tests/test_skill_links.py` keeps the file under the size limit.

Speed:
- [x] A quiet Stop loads no review module and starts no more git commands → `tests/test_gate_speed.py::test_stop_with_nothing_changed_loads_no_network_module` and `tests/test_gate_speed.py::test_stop_with_nothing_changed_starts_no_more_git_commands_than_before` (existing) pass unchanged.

## Baseline + execution

Result: Passed
Evidence: see the parent plan (`origin/develop` 5c81975ed CI passed; full suite passed under the zone).
Execution: One builder (Sonnet, high), failing tests first, then focused tests and the static gates. Then a fresh GPT 6.2 Sol review.

## Risks + recovery

- A branch rebased in another checkout has no H0 in its reflog, so it gets no carry and asks for a review, as today.
- The `challenge` command adds about 5 git calls when no record matches. No hook runs it. When the change and the inputs match, the carry reads the verified release from GitHub and fetches two source trees (14.4 s on a real update); it runs that read last, so a changed patch or a review input never pays it.
- A client test that depends on the local date can fail under the zone on its next update, when the run falls between 10:00 and 24:00 UTC; the project fixes the test (one CI round at most). A run outside those hours can still pass.

## ux_reference

N/A — no visible change; hook commands and the test gate environment only.

## Verification

Result: Passed
Evidence: Focused tests: the carry, host, challenge, zone, skill-link, gate-speed and update files, 236 passed, then the three challenge files, 118 passed after the order fix. `check --base origin/develop --plan-stage Ready --static` passed. Hook timing, develop hooks against branch hooks in two fixture repositories, compiled, 61 alternating runs: quiet Stop 64.4 ms against 64.5 ms, session start 69.1 ms against 68.6 ms; modules equal (102 and 116); one more Python call at each. The full Complete check runs on the final head before the push. Each new behaviour test failed on the base or on the code before its fix.
E2E: N/A — no user-facing journey; the paths run on real git repositories in the tests.
Real service: Passed — GitHub (releases and source): `update.proven_installed` ran once on a scratch clone of an installed project at its real Hard Eng update commit (from b0194d773 to 00f754794): it read the verified release, fetched both source trees with their submodules, and proved 6 of 6 changed paths in 14.4 s. Then the whole carry ran on the same clone, each step in its own process like real commands: a clean review saved at a probe head on the commit before a real Hard Eng update of 2026-11-12, the branch rebased onto that update, and `challenge_host.ask` carried it and printed the carried-review line; the record covers the new branch point and `_has_clean_challenge` reads it as clean for the push. On the way, an update that changed a file `AGENTS.md` links did not carry, and an update whose release revision no longer exists on GitHub (HTTP 422) did not carry. Of the project's last 35 updates, 14 change no review input, CI or hook file, so the carry can fire on about 2 in 5 updates.
Retro: Review round 1 (10 points) → each code point has a failing-first test listed above (ownership, submodule pin, override links, hook files, newer findings, unknown base, unmoved base); the overclaimed zone text → a Writing Great Skills Reader check, and the row now states the 10:00 UTC to midnight window. My own check of the real-service line found that the carry calls GitHub and ran its network proof first → the release-proof assertion in `tests/test_challenge_carry.py::test_a_review_does_not_carry_when_the_rebase_changed_one_line_of_the_change`. Review round 3 asked for the whole carry against the real service → the real carry run in Real service. The builder worked in my checkout and its commit took in my plan edit → None — next time each builder gets its own worktree (already in the builder-checkouts note).

Delivery target: Merge
Delivery: Pending — required remote proof.
