# Ship's false errors, temporary folders and pytest workers

Status: Complete

## Outcome + scope

Ship no longer fails on a lost fetch race and no longer names a review that nobody asks for; an old temporary folder whose name is in the sweep pattern goes; an automatic worker count from a settings file or `PYTEST_ADDOPTS` gets the memory cap. Non-goals: one owned temporary root, removal at the moment of a kill, another age limit, another memory size for each worker.
Journeys: N/A — Hard Eng has no app screens; the change is in command line output and local cleanup.

## Sources + coverage

Sources: brief of the coordinator, read in full; triage groups 78 and 79, read in full; issue #1658 with its comment, read in full; issue #1596, read in full; issue #1458, read in full; issue #1496 with its two comments, read in full
Reviewer: A second reader read only the sources and this plan, after the first build and before the repairs. It found these points, all repaired: no rows for four parts that #1496 leaves open, for the suggestion of #1458 that task cleanup removes folders, and for the prefix that made the 15 GB; a wrong status for the `live-change` folder; false sentences about the kinds of folder that go, about the names that match the pattern and about the fetches that run after a merge; and two rows whose cited ruling did not cover them. A last reader read the joined branch. It found that the refusal named an up-to-date rule as a cause for a branch that is up to date, and that the sweep could take a folder that a person named. Both are repaired and have a test row.
Deliverables: None

- #1658, a second fetch: In scope — a fetch that loses the race for the shared ref is started one more time, and the merge check goes on
- #1658, a second failure still raises, and other failures keep their words: In scope — a second lost race, a missing ref and a missing remote still end with the words of git; a fetch that git never answers is started one time
- #1658, a real race on a local repository, with no timing: In scope — a fetch that loses the race for the shared ref is started one more time, and the merge check goes on
- #1596, name the stack base and the unstack step: In scope — a refused PR whose stack has another base than the PR names its own cause first, then that base and the unstack step as a condition; with no other known cause it names the stack
- #1596, name the requirement that is unmet when no review is required: In scope — with no outstanding review, the refusal names the head check or the merge rule that is unmet, not the bypass right
- #1596, tolerate an absent stack and add no API call: In scope — a PR with no stack, a stack of an unknown shape or a stack with the same base keeps its refusal words, and the number of API calls stays
- #1458, one pattern for every temporary prefix: In scope — each `hard-eng-` temporary folder name that `.hooks` makes, except `live-change`, matches the sweep pattern
- #1458, remove folders of killed runs: In scope — an old folder of each name in the pattern goes, and a young, linked, locked, foreign or unknown one stays
- #1458, the Git entry of a red-proof tree: In scope — the Git worktree entry of a swept red-proof tree goes from the repository that made it, also when a kill during the checkout left it locked
- #1458, never remove a folder that a live run holds: In scope — the code copy of the merge-time tidy counts as young from its start
- #1458, gate folders under one root that Hard Eng owns: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "One pattern owns every temp prefix that .hooks makes"
- #1458, each run removes its own folder at exit, also on a timeout or a kill: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "removal at the moment of a kill is not possible for the killed run itself"
- #1458, "Task cleanup removes folders that no live run holds": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "the age limit stays, because liveness is not proven for every folder"
- #1458, which prefix made the 15 GB: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "not proven"
- #1458, a sweep of the `live-change` folder: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "the folder holds what a person needs to undo a live change, so the sweep keeps it"
- #1496, `-n auto` or `-n logical` only in the settings file or in `PYTEST_ADDOPTS`: In scope — an automatic worker count that sits only in the settings file or only in `PYTEST_ADDOPTS` gets the cap
- #1496, every other unchanged command stays unchanged: In scope — each command outside those two cases stays as on the base
- #1496, an argument file behind a bare value option, one memory size for each worker, the 12 GB machine: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "one memory size per worker and the argument file stay as they are; a 12 GB machine is not available"
- #1496, the names of the tests that failed before a kill: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "stay open as the issue itself says"
- #1496, the memory peak in the signal note: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "stay open as the issue itself says"
- #1496, the pytest temporary folder off a memory-backed `/tmp`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "stay open as the issue itself says"
- #1496, the count of installed projects that use a launcher of the closed list: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "stay open as the issue itself says"

## Repository context

Owners: `_fetch_remote_base` and `_ready_state` in `.hooks/shipping.py` (998 lines); `bypass_problem` in `.hooks/review_bypass.py` (421); `sweep_temporary` in `.hooks/stale_updates.py` (981); the lock and copy rules in `.hooks/tidy_guards.py` (613); `start_tidy` in `.hooks/ship_actions.py` (967); `capped_command` in `.hooks/temp_budget.py` (275).
Same cause: #1658 has no earlier fix. Other fetches that can move a shared ref stay as they are, because #1658 names only the merge check: `fetch_tip` in `.hooks/stale_updates.py`, `fetch_base` in `.hooks/update_runner.py` and `fetch_update_branch` in `.hooks/update_pr.py`. #1596 has no earlier fix; `author_only_review_block` has the same words and gets the same rule. #1458: #1091 added the update and tidy names one at a time, which helped only for those names. #1496: `f882587b4` helped for a count in the command.
Single source: the temporary folder names were in one pattern in `.hooks/stale_updates.py` and in each maker. The one pattern stays in `.hooks/stale_updates.py`, so that a push does not compile it; the rule for a folder that no run holds goes to `.hooks/tidy_guards.py`, beside the lock rule; and a test reads each maker. The decision on an unclean PR moves from `.hooks/shipping.py` to `.hooks/review_bypass.py`. The settings file of pytest stays read by `.hooks/shard_discovery.py` alone.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous. The owner's messages of 23 Dec 2026: "get all the 220+ issues done" and "giving you full autonomy right now". The coordinator's brief of the same day sets the boundary of each issue.

Causes, checked in the code:

- #1658: as the triage says. One plain fetch, no second try.
- #1596: as the triage says, and the PR record that ship reads (`GET pulls/<n>`) is the record that holds `stack`, so no call is added. GitHub's REST page for stacks says that the number in the unstack address is the stack number, not the PR number.
- #1458: the triage is wrong on one name. `live-change` keeps its folder on purpose: it holds the only copy of the rows before a live change, and its output tells the person to undo from it. The sweep must never remove it. Three makers give no name at all (`join_merge.py`, `fold.py`, `dart_pubspec.py`); their folders look like those of any program, so each gets a name.
- #1496: as the triage says.

#1658, when a second fetch starts (all else exactly as on the base):

| First fetch | Second fetch | Result |
| --- | --- | --- |
| exit 0 | none | goes on |
| git exits with an error | one | goes on when it exits 0, else its words are raised |
| time limit, or git cannot start | none | the words of the base |

#1596, for an open PR in state `blocked` (all else exactly as on the base):

| Head check still runs | Review decision | Stack base differs | Result |
| --- | --- | --- | --- |
| yes, author | any | any | the words of the base |
| yes, another author | none or approved | any | the words that an author gets |
| no | none or approved | no | the first unmet: head check, then merge rule, then "not an outstanding required review" with the note that no other cause is reported |
| no | other | no | the words of the base |
| no | any, base refuses, a cause is found by the rows above | yes | that cause first, then the stack base and the unstack step, only as a condition |
| no | none or approved, no cause is found | yes | the stack base as the cause, and the unstack step |
| no | any, base allows the bypass | yes | allowed, as on the base |

#1458, when the sweep takes a folder ("live" = any line that says no; all else exactly as on the base):

| Fact | Goes only when |
| --- | --- |
| Place | a direct child of the temporary folder, of the visible one, or of this account's push copy folder |
| Name | the whole name matches the pattern: a known word and the 8 characters of Python |
| Kind | a real folder, not a link |
| Owner | this account |
| Age | the folder itself did not change for 24 hours, as on the base |
| Lock | no process holds its `owner.lock` |

#1496, when a tests gate gets the cap (all else exactly as on the base):

| Count in the command | Last count in `PYTEST_ADDOPTS`, else the settings file | Result |
| --- | --- | --- |
| automatic | any | as on the base, which includes unchanged when `PYTEST_ADDOPTS` is set; a word that names no existing path and no argument file, such as the value of `--log-level`, no longer stops the cap |
| fixed, also when it is only joined to short options as in `-vn4` | any | unchanged, no read |
| none | none or fixed | unchanged, no memory read |
| none | automatic | the cap, when every stop of the base allows it for all the words together |

Order of the words, as pytest joins them: settings file, `PYTEST_ADDOPTS`, command. The last count wins.

## Acceptance + steps

- [x] Regression: a fetch that loses the race for the shared ref is started one more time, and the merge check goes on → `tests/test_fetch_race.py::test_a_fetch_that_loses_the_ref_race_is_started_again`; fix in `.hooks/shipping.py`
- [x] Logic: a second lost race, a missing ref and a missing remote still end with the words of git; a fetch that git never answers is started one time → `tests/test_fetch_race.py::test_a_race_lost_two_times_is_refused`, `tests/test_fetch_race.py::test_another_fetch_failure_keeps_its_words`, `tests/test_fetch_race.py::test_a_fetch_with_no_answer_is_started_one_time`
- [x] Regression: a refused PR whose stack has another base than the PR names its own cause first, then that base and the unstack step as a condition; with no other known cause it names the stack → `tests/test_stacked_pull.py::test_a_blocked_pull_in_a_stack_names_the_stack_base_and_the_unstack_step`; fix in `.hooks/review_bypass.py` and `.hooks/shipping.py`
- [x] Regression: with no outstanding review, the refusal names the head check or the merge rule that is unmet, not the bypass right → `tests/test_stacked_pull.py::test_a_block_with_no_outstanding_review_names_the_unmet_requirement`; fix in `.hooks/review_bypass.py`
- [x] Logic: a PR with no stack, a stack of an unknown shape or a stack with the same base keeps its refusal words, and the number of API calls stays → `tests/test_stacked_pull.py::test_a_stack_that_changes_nothing_keeps_the_refusal_and_the_calls`, `tests/test_stacked_pull.py::test_a_stack_does_not_stop_a_bypass_that_was_allowed`
- [x] Regression: each `hard-eng-` temporary folder name that `.hooks` makes, except `live-change`, matches the sweep pattern → `tests/test_temporary_sweep.py::test_each_temporary_folder_of_the_hooks_has_a_name_that_the_sweep_knows`; fix in `.hooks/stale_updates.py`, `.hooks/join_merge.py`, `.hooks/fold.py` and `.hooks/dart_pubspec.py`
- [x] Regression: an old folder of each name in the pattern goes, and a young, linked, locked, foreign or unknown one stays → `tests/test_temporary_sweep.py::test_the_sweep_takes_only_old_folders_of_this_account_that_no_run_holds`; fix in `.hooks/tidy_guards.py` and `.hooks/stale_updates.py`
- [x] Regression: the Git worktree entry of a swept red-proof tree goes from the repository that made it, also when a kill during the checkout left it locked → `tests/test_temporary_sweep.py::test_a_swept_red_proof_tree_leaves_no_worktree_entry`; fix in `.hooks/tidy_guards.py` and `.hooks/stale_updates.py`
- [x] Regression: the code copy of the merge-time tidy counts as young from its start → `tests/test_worktree_background.py::test_the_code_copy_of_the_merge_time_tidy_is_young_for_the_sweep`; fix in `.hooks/ship_actions.py`
- [x] Logic: the sweep keeps a Git checkout that a person made under a name of its own form → `tests/test_temporary_sweep.py::test_the_sweep_keeps_a_checkout_that_a_person_made_and_takes_the_debt_copy`
- [x] Logic: the sweep keeps a folder that a person named with a word new to it, when its last part has only letters or only digits, as a date has → `tests/test_temporary_sweep.py::test_the_sweep_takes_only_old_folders_of_this_account_that_no_run_holds`
- [x] Logic: with no outstanding review, a rule that needs the branch up to date is not named, from a ruleset or from a branch protection, because GitHub gives a branch that is behind another state → `tests/test_stacked_pull.py::test_a_block_with_no_outstanding_review_names_the_unmet_requirement`
- [x] Regression: an automatic worker count that sits only in the settings file or only in `PYTEST_ADDOPTS` gets the cap → `tests/test_worker_cap_settings.py::test_an_automatic_count_outside_the_command_gets_the_cap`; fix in `.hooks/temp_budget.py`
- [x] Logic: an option value that is too long for a file name is no path on each Python version, so the cap stays and the gate starts → `tests/test_worker_cap_settings.py::test_an_option_value_too_long_for_a_file_name_is_no_path`
- [x] Logic: with no outstanding review, the unmet requirement is named also when another person made the PR → `tests/test_stacked_pull.py::test_a_block_with_no_outstanding_review_names_the_unmet_requirement`
- [x] Logic: each command outside those two cases stays as on the base → `tests/test_worker_cap_settings.py::test_a_run_that_no_automatic_count_decides_keeps_the_command`, `tests/test_temp_budget.py::test_one_case_for_each_line_of_the_closed_rule_keeps_the_command`

## Baseline + execution

Result: Passed
Evidence: On `01826fbf1`, `tests/test_review_bypass.py`, `tests/test_temp_budget.py`, `tests/test_shipping_delivered.py`, `tests/test_storage_hygiene.py` and `tests/test_shipping.py`: 247 passed, 1 failed. The one failure is `tests/test_temp_budget.py::test_cleanup_removes_a_read_only_test_folder_and_reports_only_what_went`: this machine runs as root, and root can remove a read-only folder. No project code is wrong.
Execution: One builder made the four fixes in the order #1658, #1596, #1458, #1496; a second builder made the repairs after the second reader. Each fix comes after its failing test.

## Risks + recovery

- Limit: about 6 of 100 left folders with one of the new words have only letters in their last part. The sweep leaves those.
- Limit: a person's own folder goes after a day when its name is `hard-eng-`, a known word, and 8 characters that mix letters, digits or `_`, for example `hard-eng-red-build_v2`. Nothing tells it from the folder of a killed run. With a word new to the sweep, a date or a plain word at the end keeps the folder; with a word that the base knows, the folder goes, as on the base.
- Limit: only a red-proof tree loses its Git worktree entry. A killed run of the workflow check or of the revision update can leave a locked entry, as on the base.
- Limit: the sweep keeps a Git checkout only when it is the matched folder itself. It removes one that a person put a level deeper in an old folder with exactly such a name, because a killed run leaves the same form.
- Existing tests that call each changed function: `_fetch_remote_base` in `tests/test_shipping_delivered.py`; `bypass_problem` and `author_only_review_block` in `tests/test_review_bypass.py`, `tests/test_shipping.py`, `tests/test_update_pr.py` and `tests/test_ship_scope.py`; `sweep_temporary` in `tests/test_storage_hygiene.py` and, through its caller, `tests/test_update_race.py` and `tests/test_update_runner.py`; `capped_command` in `tests/test_temp_budget.py`; `start_tidy` in `tests/test_worktree_background.py`.
- Existing words that stay: `tests/test_shipping.py` needs "required review" in the refusal when no review is required and all checks pass. The sentence says that the block is not a review, so it stays, with a note after it.
- Deleting: the sweep removes whole folders. The table above is closed, and the live-change folder is named as kept in the test. A linked `tree` inside a red-proof folder is never given to Git.
- Shared reach: every installed project gets the wider sweep at its next update run. A folder that a run uses for more than 24 hours with no change at its top level can go, as on the base.
- Limit: a run whose option value is also a folder with an own settings file, as in `--ignore tests`, keeps the command when the two readings differ.
- Cost: a tests gate with no count in its command opens its pytest settings file one time more; no other run opens a file more. The recorder in `tests/test_temp_budget.py::test_one_case_for_each_line_of_the_closed_rule_keeps_the_command` watches the reader for named paths only, so it does not see that read; `tests/test_worker_cap_settings.py::test_a_run_with_no_count_in_its_command_opens_its_settings_file_one_time` counts it. The sweep makes at most five file status calls for a folder with a word new to it and as many as the base for each other one, and starts Git only for an old red-proof tree. A failed fetch can take the time of two.
- Boundary: the stack text uses only `stack.base.ref`. The person puts in the stack number.
- Recovery: revert the fix commits of the issue; each issue stands alone.

## ux_reference

N/A — no screen changes; only command line text and local cleanup.

## Verification

Result: Passed
Evidence: The lines marked "first build" ran before the repairs; the others ran after the last fix.

- Replay of the eight `Regression:` tests on the trees before their fixes: 8 red, 0 bad, `order: None`.
- The ten test files of the repaired code and its callers: 306 passed.
- `tests/test_gate_speed.py` and `tests/test_gitlab_ci.py`: 95 passed, 1 failed, the git count test named below.
- `check --quick`: exit 0.
- A real `git worktree add` killed during its checkout leaves a lock with the reason `initializing`; one `--force` is refused with exit 128, two remove the tree and its entry.
- First build, tests of the callers: 1,531 passed for the refused pull request; 228 passed for the sweep and the three renamed folders.
- First build, new tests, `tests/test_temp_budget.py`, `tests/test_gate_speed.py` and `tests/test_gitlab_ci.py`: 204 passed, 2 failed. Both fail on `01826fbf1` on this machine too: the read-only folder test needs an account that is not root, and `tests/test_gate_speed.py::test_stop_with_nothing_changed_starts_no_more_git_commands_than_before` counts 22 git starts on both trees, where 6 is the limit.
- First build, the lost race: git 2.43.0 with a second real fetch started between the read and the write of the ref.
- First build, the worker count: 26 forms of settings compared with the real pytest-xdist 3.9.0 and pytest 9.2.0, 26 agree.
- Format, lint, complexity, annotations, types, dead-code, duplicates and declarations: exit 0. `hot-paths`: 0 findings.
- Not checked: a live stacked pull request and a 12 GB machine.
Joined run: this part was first checked together with three other parts, then cut out onto the newest `develop` alone. The checks of this branch are in its pull request.
E2E: N/A — no app journey; the race runs with the real git, and the worker cap runs with the real pytest-xdist, in the tests named above.
Real service: N/A — no call to an outside service is added or changed; the stack field was not seen on a live PR, because this build may not call GitHub.
AI calls: N/A — none.
Retro: Escaped bugs on the base branch: a lost fetch race ended a merge that had landed → `tests/test_fetch_race.py::test_a_fetch_that_loses_the_ref_race_is_started_again`; a refusal named a review that nobody asked for → `tests/test_stacked_pull.py::test_a_block_with_no_outstanding_review_names_the_unmet_requirement`; old folders stayed → `tests/test_temporary_sweep.py::test_each_temporary_folder_of_the_hooks_has_a_name_that_the_sweep_knows`; a count in a settings file got no cap → `tests/test_worker_cap_settings.py::test_an_automatic_count_outside_the_command_gets_the_cap`. The second reader found that the sweep could take the code of a tidy that starts → `tests/test_worktree_background.py::test_the_code_copy_of_the_merge_time_tidy_is_young_for_the_sweep`. The longer name pattern cost more at a hook start → a step: run `hook_work.py` on the final head before the first review.

Delivery target: Merge
Delivery: Pending — the pull request of this branch and its checks.
