# An update may drop the names of the paths it deletes from a project file

Status: Complete
Hotfix: "the hotfix must live in the update path" — the coordinator's message for #1224, 13 Dec
Follow-up: None — the same-cause search found no other place; see `Same cause:`

## Outcome + scope

An update branch whose only project edit drops, from a tracked project file, the names of paths that the same verified update deletes now counts as the update alone, so `adopt --update` may record its first debt file and the check passes it. The edit may take each dropped name with its quote pair and at most one run of commas, spaces, line breaks or newline escapes beside it. Any added name, any other changed character, or a dropped name the update does not delete is still other work, and HE-DEBT-SHRINK-ONLY still refuses. Non-goals: the `ship` freshness exemption of #1224, which goes to develop in PR #1260; any other edit beside an update.
Journeys: N/A — no product user journey; this is an agent tool command and a CI check.

## Sources + coverage

Sources: hard-eng issue #1224, read in full; the coordinator's three messages that set this hotfix's scope and its rule, read in full
Reviewer: a second reader that saw only the sources word for word and this plan; 11 gaps, all repaired: Message C rows, the older install and the other-file edit in the regression and refusal rows, the shapes named in the rows, the joiner run's reason and bounds, the hotfix size rule named, and the report step
Deliverables: None

- Coordinator, the update-alone branch fails one gate because the project's contract test lists a file inside a skill folder the update deletes: In scope — Regression: an update branch that drops the deleted paths from a project file was refused as other work beside the update
- Coordinator, "`update_alone` also accepts a tracked project file whose diff only removes" names of paths the same update deletes: In scope — A project file that only drops names of deleted paths counts as part of the update
- Coordinator, "its new text equals its old text with some path names taken out, each a path the same update deletes, plus at most the one joiner next to each": In scope — A project file that only drops names of deleted paths counts as part of the update
- Coordinator, "Test it with both shapes: a one-line joined list and a list with one path per line": In scope — A project file that only drops names of deleted paths counts as part of the update
- Coordinator, "Any other character change, any added name, or a removed name the update does not delete makes it other work": In scope — An added name, a dropped kept path, a deleted path cut out of a longer name, another changed character, or one more edit in another file is still other work
- Coordinator, "a branch with one more unrelated edit is still refused": In scope — An added name, a dropped kept path, a deleted path cut out of a longer name, another changed character, or one more edit in another file is still other work
- Coordinator, "The shrink-only rule stays whole": In scope — An added name, a dropped kept path, a deleted path cut out of a longer name, another changed character, or one more edit in another file is still other work
- Coordinator, "Make one hotfix test case match it": one single-quoted string on one line, joined by the two-character backslash-n escape, ending in `.splitlines()`, with several adjacent repo-root `.agents/skills/...` names that git shows as D dropped: In scope — A project file that only drops names of deleted paths counts as part of the update
- Coordinator, "The string is about 4,700 characters, so the walk must stay linear": In scope — A project file that only drops names of deleted paths counts as part of the update
- Coordinator, "with generic file and variable names (no client names in tests)": In scope — A project file that only drops names of deleted paths counts as part of the update
- Coordinator, "If your joined-line case already has this exact form ... say so and change nothing": In scope — A project file that only drops names of deleted paths counts as part of the update
- Coordinator, a joiner is "a newline escape, comma, space or quote pair": Proposal — the quote pair goes with its name, and the joiner beside it is one run of only commas, spaces, tabs, line breaks or backslash-n escapes, or the start of the run after the name; the coordinator's "a list with one path per line" shape needs this, because a dropped line there takes its comma, its line break and the next line's indent together, while a hand edit may take the comma alone; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Coordinator, "The ship suggestion from #1224 comes second, in the same PR if small": Proposal — it does not fit: its port is about 219 changed lines in 5 files, alone over the hotfix limit of 200 changed lines in `.agents/skills/he-ship/references/branch-checks.md`, so it stays on develop with the batch in PR #1260; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Coordinator, "Report when ready for `ship --stage ready`": Proposal — this builder pushes the branch, opens the PR into main and reports it ready for `ship --stage ready`; the coordinator runs the notices and the merge, which is this plan's Merge delivery; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.hooks/debt_change.py` `update_alone` decides whether committed names are what the verified update wrote; `.hooks/debt.py` `sole_update` asks it for every debt path: `beside_other_work` for `adopt --update`, the UPDATE_ALONE refusal in the check, and `judged_update` for CI's update judge.
Same cause: `update_alone` required every changed name to be a file the update wrote, so a project edit that the update's own deletion forces counted as other work. Searched `.hooks` for `update_alone`, `sole_update`, `UPDATE_ALONE` and `judged_update`: every path reaches the rule through `sole_update`, so the one change covers all of them. No other place; no earlier fix of this cause.
Single source: the deleted paths come from `git diff --diff-filter=D` between the base and HEAD, limited to the names that `update_wrote` then proves.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's message: "Hotfix scope, from origin/main, branch `hotfix/update-deleted-path-refs`".

## Acceptance + steps

- [x] Regression: an update branch that drops the deleted paths from a project file was refused as other work beside the update; the test installs an older release whose project file lists the files a newer release deletes, then updates → `tests/test_update_deleted_refs.py::test_a_project_file_that_only_drops_deleted_paths_is_part_of_the_update`, fixed in `.hooks/debt_change.py`
- [x] A project file that only drops names of deleted paths counts as part of the update; the "the deleted paths dropped" cases cover the one joined line (a single-quoted string of about 4,700 characters, backslash-n joiners, `.splitlines()`, four adjacent names dropped plus the first, before the filler, and the last) and the list with one path per line, with generic names; the "one joiner only" cases drop each name with its comma or one escape and keep the rest of the run → `tests/test_update_deleted_refs.py::test_a_project_file_that_only_drops_deleted_paths_is_part_of_the_update`
- [x] An added name, a dropped kept path, a deleted path cut out of a longer name, another changed character, or one more edit in another file is still other work, in both shapes → `tests/test_update_deleted_refs.py::test_a_project_file_that_only_drops_deleted_paths_is_part_of_the_update`

## Baseline + execution

Result: Passed
Evidence: On main 2703d124d with only this plan's test commit, the test ran red: the "the deleted paths dropped" and "one joiner only" cases failed, 4 of 4, one of each for each shape, because `debt.sole_update` returned False; the 10 refusal cases passed.
Execution: one builder in this worktree, branch `hotfix/update-deleted-path-refs` from `origin/main`; plan rows, then the failing test, then the fix; review through `challenge`; Complete with `--base origin/main`; hook work against main; a trial merge into develop names any port the join needs, and develop's plan check reads this plan.

## Risks + recovery

An update branch can now carry one project edit beside the update: the names of paths the same update deletes, dropped from a tracked file. Such a branch now reaches CI's later update judge, which runs the gates first and then judges the record, as for any update with no scaffold-only proof. Recovery: revert the commits; no change keeps stored state.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: With the fix, `tests/test_update_deleted_refs.py`: 14 passed, both shapes, the two passing edits and the five refusals. Review at 0ec80c634 (codex) found 2 points, both repaired: a name dropped with its comma alone, leaving the line break and indent, was refused, and the case failed on that head before `joiner_stops`; the joined line now puts a deleted name before the filler. Complexity gate command, ruff, pyrefly and Semgrep performance rules after that repair: clean. Focused run of every `tests/test_debt*.py` file with the new test, adoption and scaffold replay at e0a72c0ac: 331 passed. Ruff, ruff format and pyrefly on `.hooks/debt_change.py` and the test file: clean. Semgrep performance rules on `.hooks/debt_change.py`: 0 findings. Hook work against origin/main 2703d124d at e0a72c0ac with the outside project case: pre-push, session and guard each read "counts head <= base: yes"; pre-push and guard CPU inside the control band; session CPU outside it by 1 to 17 ms with equal imports, file opens and process starts and fewer calls, so the time is run noise. Trial merge into develop d19b6aa21: this plan's files merge clean; the three conflicts are main's own with develop. Develop's plan check reads this plan.
E2E: N/A — agent tool command with no user journey.
Real service: N/A — the rule reads git only and calls no outside service.
AI calls: N/A — no AI call.
Retro: (1) The first hotfix scope changed `ship`, which a blocked project never runs, since its task branch runs its own old hooks; a fix for a blocked project goes where the new source runs: setup and the update branch — Judgement, `.agents/skills/code-review/references/review.md` already asks for the real caller. (2) The first rule read removed lines, but the project's list is one changed line; the rule now reads the text, with both shapes in `tests/test_update_deleted_refs.py`. (3) A constant regex compiled inside a function failed the Semgrep performance rule in the focused checks; replaced by a loop, caught where it should be. (4) The first Complete check failed the complexity gate on `deleted_path_edits` (11 > 10), because its inner walk was a nested function; the walk moved to `joiner_stops` and `only_drops` — Ran too late: ruff on the changed hook ran without the complexity rule, so the builder brief's focused checks now run `check`'s complexity gate before the first Complete. (5) The second reader found 11 plan gaps, all repaired above. (6) Review found that the walk allowed a name with its whole joiner run but not with part of it, and that no deleted name came first in the joined line; both are cases in `tests/test_update_deleted_refs.py` now — Judgement, the review method already asks for nearby valid cases. (7) The Complete check refused a coverage row marked In scope with no acceptance line; it is a Proposal row now, caught where it should be. Escaped bug (HE Learn): the tests had no update that deletes a path a project file names; `tests/test_update_deleted_refs.py` fails on main and now guards it.

Delivery target: Merge
Delivery: Pending — required remote proof.
