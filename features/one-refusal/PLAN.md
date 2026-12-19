# One refusal: the local capture check names every problem that code can know in one text

Status: Draft

## Outcome + scope

The local capture check (`ui_needs`, `local_ui_proof`, `ui_proof`, `ui_drift`) names every problem that it can know from the input of the run in one refusal (#1513), where it named one per round. A route group judges only the capture sets on its own routes. `capture_set_problem` lists every failing width and every failing test of a set. The drift, library and regress texts are joined, and they run also when a group still lacks a clean capture. The smaller places of the issue's point 4 that need no new rule do the same. Non-goals: `look_prepare.py` (the model review still runs only after the measured checks are clean); `ui_regress.py` (called as it is); the frame check; any rule, tolerance or finding. This change makes refusal texts longer and nothing else.
Journeys: N/A — command-line tool change (`check`, `ship`, `look prepare`); no user-facing screen journey.

## Sources + coverage

Sources: GitHub issue #1513 (body, no comments), read in full; the coordinator brief of 19 Dec for this build, read in full; each `file:line` of the issue opened again on develop 17f491410 (`local_ui_proof.py`, `ui_needs.py`, `ui_proof.py`, `ui_drift.py`, `look_prepare.py`, `ui_regress.regress_problem`, `ui_plan_owner.plans_reference_problem`).
Reviewer: N/A — the coordinator starts the second reader on this plan's first commit and forwards its list; each point becomes a row, a step or a stated limit here.
Deliverables: None

- #1513 point 1 (a group judges other groups' sets): In scope — A route group names only the problems of its own capture sets
- #1513 point 1, a group whose routes hold no set: In scope — A group with no set on its routes keeps the off-surface sentence for the sets that exist
- #1513 point 1, near-miss rows: In scope — A group with no routes judges every set as today
- #1513 point 2 (`capture_set_problem` stops at the first width and test): In scope — A capture set names every failing width and every failing test
- #1513 point 2, "not taken at the head" hides findings: In scope — A set that was not taken at the head also names its findings
- #1513 point 2, the ship path through `measured_digest_problem`: In scope — The shipped After images name the problem of every set
- #1513 point 3 (families run one after another): In scope — The drift, library and regress texts join the refusal that names the groups without a clean capture
- #1513 point 3, passing path cost: In scope — The passing path makes the same calls as before
- #1513 point 4, `ui_drift.library_problem`: In scope — The library rule names every route that has no capture
- #1513 point 4, `ui_proof.unchanged_problem`: In scope — The unchanged pair names every width that fails
- #1513 point 4, `ui_proof.measured_digest_problem`: In scope — The shipped After images name the problem of every set
- #1513 point 4, `_unchanged_plans_problem`, `_plan_routes`, `_unchanged_plans` (first plan only): In scope — The plan problems of every plan are named together
- #1513 one refusal for every screen in `ui_regress.regress_problem` and `_screen_problem` (the early text returns for no base capture, missing digests, no view facts and a different cover rule; both loops, every width): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the #1442 fix changes the same function now, so this part waits until the #1442 fix merges, and the coordinator sends the go with the new develop commit; `ui_regress.py` is not touched before that
- #1513 point 4, first look problem in `local_ui_proof._local_look_problem`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); it would name the records that a newer clean record replaces, so it needs a choice of which records count; a design choice, left as it is
- #1513 point 4, `_newest_look_problem` first opened-set problem: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the same record choice as the row above
- #1513 point 4, `look_prepare` stops the remaining groups at one capture error: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the brief puts `look_prepare.py` out of scope
- `ui_plan_owner.plans_reference_problem` and `guideline_problem` return the first problem: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); not named by the issue or the brief
- `ui_proof.evidence_problem` joins `measured_problem` and `screens_problem` with `or` on the ship path: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the brief names the local check; `screens_problem` itself joins drift and library for both paths, so the ship text gets the joined drift and library lines; the `or` between the two families stays

## Repository context

Owners: `.hooks/local_ui_proof.py` (`_local_browser_proof`, `_unchanged_plans_problem`), `.hooks/ui_proof.py` (`capture_set_problem`, `measured_digest_problem`, `on_route`, `off_surface`), `.hooks/ui_needs.py` (`_web_evidence`, `_plan_routes`, `_unchanged_plans`, `needs_problem`, `missing_text`), `.hooks/ui_drift.py` (`screens_problem`, `library_problem`), `.hooks/ui_unchanged.py` (new owner of the unchanged pair, moved out of `ui_proof.py` by the first code commit).
Same cause: The checks return at the first problem with `return`, `or` or `first_problem`. Searched `.hooks` with `command grep -n " or screens_problem\|first_problem\|return problem$" .hooks/ui_*.py .hooks/local_ui_proof.py`: the places above are the ones on the local capture path; the rest are in the Later rows. Earlier fixes: #1127 (findings rule) and #1462 did not change how many problems one run names; no effect on this cause.
Single source: "which capture sets a group judges" → `capture_set_problem(..., own_only=True)` in `ui_proof` (one `off_surface` call on the first present record, reused for that width, so a foreign set costs the one call that it costs today); "how several problems print" → one function `problem_text` in `ui_proof` (one problem prints as its old sentence, several print under a count line, identical lines once); the unchanged pair has one owner `ui_unchanged`. Searched `.hooks`, `tests` and `.agents` for the sentences "is of the page", "has no measured record at", "was not taken at the head", "predates the latest UI edit", "has findings (": only `ui_proof.py`, `ui_unchanged.py` (the unchanged variants) and tests read them. No copy found.
Sizes now: `.hooks/ui_proof.py` 1,000 (limit 1,000; the move commit frees about 115 lines), `.hooks/local_ui_proof.py` 584, `.hooks/ui_needs.py` 382, `.hooks/ui_drift.py` 206, `tests/test_local_ui_proof.py` 833 (new tests go in new files that import its helpers).

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Coordinator brief of 19 Dec 2026 for issue #1513 and the owner's words of 19 Dec ("we don't do visual checks in a loop for no reason unless there are visual issues which should be done in parallel using code and fixed instead of every single one being changed"). "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
Decision: one problem prints as today, byte for byte. Several problems print as one text: a first line `N problems with <what>:`, then one line per problem `- <width or set>: <old sentence>`, each old sentence unchanged inside its line, identical lines once. So `startswith("4 items are missing")`, the numbered group lines and every old single-problem assertion stay. A step that two or more lines share (the base-capture step of findings at three widths) is printed once, on its own line after them, and cut from those lines; one finding keeps its step in its sentence. The short step of a capture not taken at the head stays in each sentence. `prepare_command` stays printed once, as the one command that fixes every `browser capture` line (a capture of three widths is one command).
Decision: a set is on a group's routes when its first present record (widths 390, 768, 1280 in that order) is on a route of the group. `capture_set_problem` takes `own_only`; for a set that is not on the routes it returns `(None, set())` at the cost of one `off_surface` call, the call that it makes today. A group with no routes passes `own_only=False` and judges every set as today. A set whose first record has no route is not on the routes of a routed group.
Decision: when a routed group has no set on its routes, it judges every current set and names one line for each (the first problem of the set, the off-surface sentence), never their findings or other widths, because those sets are the only reason that the group has no capture. When it has own sets and one is clean, the group is clean as today; when none is clean, the problem is the joined problems of its own sets only.
Decision: within one set, a missing record ends that width (nothing else can be read). The off-surface, not-current, predates and findings tests all run for a width that has a record. `old_finder` reads `point()`, the record's findings and the base records, never whether the record is current, so a not-current record with findings is safe to pass to it. The tests run in the same order as today; a passing set makes the same calls.
Decision: `_web_evidence` runs `screens_problem` (drift lines, then the library line, joined with a new line instead of `or`) and `regress_problem` also when a group has a problem. `screens_problem` reads the current records, so it needs no clean set. `regress_problem` gets only the groups that have a clean set (a group with a problem has none, since a group is clean when one set is clean), so it makes no call that a passing run does not make. `UiEvidence` keeps its fields and now holds the drift text also next to group problems; `needs_problem` prints the missing groups first (`missing_text`, with one optional last argument, so `look_prepare` calls it as before), then the drift text under them, and the look item stays the last numbered item. `look_prepare` prints only `missing_text` while a group fails, so the drift lines do not show there; that is a stated limit, since `look_prepare.py` is out of scope.
Decision: the drift, library and regress texts that a failing run adds are one more numbered item, "The captures at <head> also show", before the look item, and the first line then says `N items need work` (it says `N items are missing` when there is no such item, as today). `missing_text` keeps its arguments and gets one optional `other`. The library rule skips a route that a failing group already names (`named`), because that group's item says the route has no capture; so a library line shows for a failing run only when it adds a fact, such as the Surface that names fewer than 2 routes.
Decision: the hook entry that does more work on the failing path is the Stop hook and the pre-push hook through `needs_problem` (and `look prepare` through `head_evidence`): when a group fails, `current_records` and `drift_problem` run once more, `library_problem` runs, and `regress_problem` runs when some group is clean. The passing path runs the same calls as today: a call-count test counts `capture_current`, `off_surface`, `on_route`, `new_findings`, `current_records`, `screens_problem`, `regress_problem` and git starts on a fixture with two clean groups, against the numbers that develop 17f491410 gives for the same fixture.
Decision: the move before point 2: `unchanged_problem`, its two helpers and `pair_stems` move to the new module `ui_unchanged.py`, with no behaviour change, as its own commit. Its callers (`ui_proof.ship_problem`, `local_ui_proof._unchanged_plans_problem`) import it inside the function that needs it, so no hook path loads it unless a plan is `N/A — unchanged`. No re-export alias stays in `ui_proof`; the tests that called `ui_proof.unchanged_problem` call `ui_unchanged.unchanged_problem`.
Decision: the plan problems of point 4 print as `<plan>: <problem>` lines, one per plan, under the count line when there are two or more. `_plan_routes` and `_unchanged_plans` return lists of problems; `ui_evidence` joins them.

## Acceptance + steps

Each fix follows a failing test committed first (assertion failures). Commit order: this plan; the move of the unchanged pair; red `tests/test_one_refusal_sets.py` (group, set, ship); fix group and set; red `tests/test_one_refusal_families.py` (families, call count, point 4); fix families; fix point 4. A test that compares an old text and fails is changed in the fix commit, and the message says which words moved.

- [ ] Regression: A route group names only the problems of its own capture sets: a capture set of page A (stale) and a capture set of page B (findings at two widths) for the group of page B give the findings of B and never the sentence "is of the page A" → `tests/test_one_refusal_sets.py::test_a_route_group_names_only_the_problems_of_its_own_capture_sets`, after the fix in `.hooks/local_ui_proof.py` and `.hooks/ui_proof.py`.
- [ ] Logic: A group with no set on its routes keeps the off-surface sentence for the sets that exist → `tests/test_local_ui_proof.py::test_local_complete_check_names_every_listed_route_for_an_unlisted_capture` and `::test_local_complete_check_refuses_a_one_route_surface_capture_of_another_route` pass unchanged, and `tests/test_one_refusal_sets.py::test_a_group_with_no_set_on_its_routes_names_every_set_that_exists` sees two off-surface sentences.
- [ ] Logic: A group with no set on its routes names each set of another page by one line, never the findings or other widths of those sets → `tests/test_one_refusal_sets.py::test_a_group_with_no_set_on_its_routes_names_each_other_set_once`.
- [ ] Logic: A step that several lines of one set share (the base-capture step of findings at three widths) is printed once, and one finding prints its old sentence with its step → `tests/test_one_refusal_sets.py::test_a_step_that_several_lines_share_is_printed_once` and `tests/test_one_refusal_sets.py::test_one_finding_prints_its_old_sentence_with_its_step`.
- [ ] Logic: A record that is not current and has findings is named for both through the real `old_finder` → `tests/test_one_refusal_families.py::test_a_stale_record_with_findings_names_both_through_the_real_finder`.
- [ ] Logic: Two unchanged plans whose Surface lines fail are each named, and two unchanged pairs with the same sentences are each named by their After capture → `tests/test_one_refusal_families.py::test_the_unchanged_plans_name_the_surface_problem_of_each` and `tests/test_one_refusal_families.py::test_two_unchanged_pairs_with_the_same_sentences_are_both_named`.
- [ ] Logic: A group with no routes judges every set as today, and a set whose record has no route is not a set on the routes of a routed group → `tests/test_one_refusal_sets.py::test_a_group_with_no_routes_judges_every_set` and `::test_a_set_with_no_route_is_not_on_the_routes_of_a_group`.
- [ ] Logic: A group is clean when one of its own sets is clean, also when another set of the same routes is stale → `tests/test_one_refusal_sets.py::test_a_group_is_clean_when_one_of_its_own_sets_is_clean`.
- [ ] Regression: A capture set names every failing width and every failing test: findings at 390 and 1280 px and a missing record at 768 px come in one text, each line with its width → `tests/test_one_refusal_sets.py::test_a_capture_set_names_every_failing_width_and_test`, after the fix in `.hooks/ui_proof.py`.
- [ ] Regression: A set that was not taken at the head also names its findings at every width → `tests/test_one_refusal_sets.py::test_a_set_not_taken_at_the_head_also_names_its_findings`, after the fix in `.hooks/ui_proof.py`.
- [ ] Logic: One failing width prints the old sentence byte for byte → `tests/test_one_refusal_sets.py::test_one_problem_prints_its_old_sentence`.
- [ ] Regression: The shipped After images name the problem of every set (`measured_digest_problem`), each set once → `tests/test_one_refusal_sets.py::test_the_shipped_images_name_the_problem_of_every_set`, after the fix in `.hooks/ui_proof.py`.
- [ ] Regression: The drift, library and regress texts join the refusal that names the groups without a clean capture: a failing group, a library change with a one-route Surface and a regress text from a clean group come in one text, with the numbered group lines first → `tests/test_one_refusal_families.py::test_a_failing_group_still_names_the_library_and_regress_problems`, after the fix in `.hooks/ui_needs.py`, `.hooks/ui_drift.py` and `.hooks/local_ui_proof.py`.
- [ ] Logic: A failing group still shows the library rule's own sentence (Surface with one route), and a route that a failing group names is not repeated by the library rule → `tests/test_one_refusal_families.py::test_a_failing_group_still_names_the_library_route_rule` and `tests/test_one_refusal_families.py::test_a_failing_group_still_names_the_library_and_regress_problems`.
- [ ] Logic: `regress_problem` gets only groups with a clean set; with no clean group it is not called → `tests/test_one_refusal_families.py::test_regress_reads_only_the_clean_groups`.
- [ ] Regression: The drift lines and the library line join with a new line, not `or`, in `screens_problem` → `tests/test_one_refusal_families.py::test_screens_problem_joins_drift_and_library`, after the fix in `.hooks/ui_drift.py`.
- [ ] Logic: The passing path makes the same calls as develop 17f491410: with two clean groups, the counts of `capture_current`, `off_surface`, `on_route`, `new_findings`, `current_records`, `screens_problem`, `regress_problem` and git starts are at or below the numbers that the base tree gives for the same fixture → `tests/test_one_refusal_families.py::test_the_passing_path_makes_no_more_calls_than_before`.
- [ ] Regression: The library rule names every route that has no capture → `tests/test_one_refusal_families.py::test_the_library_rule_names_every_route_without_a_capture`, after the fix in `.hooks/ui_drift.py`.
- [ ] Regression: The unchanged pair names every width that fails → `tests/test_one_refusal_families.py::test_the_unchanged_pair_names_every_failing_width`, after the fix in `.hooks/ui_unchanged.py`.
- [ ] Regression: Two plans with a Surface problem each, and two unchanged plans with a problem each, are named together → `tests/test_one_refusal_families.py::test_the_plan_problems_of_every_plan_are_named_together`, and `tests/test_one_refusal_families.py::test_the_unchanged_plans_name_every_failing_pair`, after the fix in `.hooks/ui_needs.py` and `.hooks/local_ui_proof.py`.
- [ ] Logic: The move of the unchanged pair changes no behaviour → N/A — a move; `tests/test_capture_freshness.py`, `tests/test_look_untouched.py` and `tests/test_local_ui_proof.py` run unchanged apart from the module name, and each passes.
- [ ] Logic: No rule, tolerance or finding changes, and `look_prepare.py` and `ui_regress.py` are not touched → N/A — a test cannot prove that a file did not change; proof: `git diff --stat origin/develop -- .hooks/look_prepare.py .hooks/ui_regress.py` is empty.
- [ ] Logic: No hook entry does more imports, file opens, process starts, regex compiles or plain calls on a path where the old code gives the same result → N/A — hook work is a measure; proof: `uv run python hook_work.py --base origin/develop`, run by the coordinator after the last hook change, and the call-count test above for the paths it cannot reach.

Hook work, per changed caller. `capture_set_problem` with `own_only` adds a keyword and one stored result on a passing set; a foreign set makes the one `off_surface` call that it makes today. `problem_text` runs only when a problem exists. `screens_problem` joins with `\n.join` and runs `library_problem` after `drift_problem` as today when the drift list is empty; with drift lines it now also runs `library_problem` (failing path only). `ui_unchanged` loads only when a plan is `N/A — unchanged`.

## Baseline + execution

Result: Passed
Evidence: develop 17f491410 passed CI (see the base-capture plan of the same day for the run numbers); local starting state: clean worktree at 17f491410, `.venv` present.
Execution: one builder, in the commit order above; focused tests after each fix (the new files and every test file that names a changed module), `check --shard rest` after each code commit, `check --quick` before handback; the coordinator runs `challenge`, `hook_work` and the Complete check, and pushes.

## Risks + recovery

- A longer text can hide the one line that an agent needs. The count line and the width on each line make each problem findable, and one problem prints as today. Recovery: cut the repeated lines in a later change.
- A group with own sets judges fewer sets than before, so a set of another page no longer fails a clean-looking group. It cannot make a group clean: a group is clean only when one of its own sets passes every test, as before. The fallback for a group with no own set keeps the old sentences.
- `regress_problem` runs on a failing path now; another builder changes it for #1442. It is called with the same argument types, so the two changes join without a conflict in its body.
- `look_prepare` shows no drift lines while a group fails (stated limit).

## ux_reference

N/A — no screen changes; these are command-line tool changes, and the printed refusal text is the reference (tests read it).

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — no user journey; the flows are proved by real-git fixture tests.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: Pending — written at task end.

Delivery target: Merge
