# A pair of each changed screen, and a full data state (#1712 #1088)

Status: Draft

## Outcome + scope

A plan that says nothing changes on screen is judged on every changed screen file, and a plan can name the `full` data state of a page, which the check then asks for. Non-goals: a reader of a router config such as React Router, the reading of `import` lines in Dart or Swift, the ship stage of a pull request with several plans, and a check that reads how many rows a picture shows.
Journeys: N/A — no person uses a screen or a message channel here; an agent reads a refusal of a check.

## Sources + coverage

Sources: issue #1712, read in full; issue #1088 with its two comments, read in full; the coordinator's builder brief and start message of this batch, read in full; the entries of both issues in the batch plan, read in full.
Reviewer: Pending
Deliverables: None

- #1712, "Ask for a before and after capture of each such screen, or of one screen for each group that shares the changed component, before the review": In scope — an unchanged plan needs a pair of each changed screen
- #1712, "with the same file-to-screen reading that the capture rules use": In scope — one pair is enough for a changed part that several screens share
- #1712, "A plan that says \"no visual change\" is a claim that the comparison proves, not a reason to skip it": In scope — each pair of the unchanged line is compared
- The coordinator's start message, "a screen that can not be mapped is named in the refusal": In scope — a screen with no readable route is named, and the pair line can name its file
- The coordinator's start message, "a project whose routes can not be read must get a clear way on, not a dead end": In scope — a screen with no readable route is named, and the pair line can name its file
- #1088, "let a plan name a \"full\" data state for a page (the largest realistic item counts), and capture that state too": In scope — the full data state that a plan names needs its own capture
- #1712, the screens of a native app that are named one by one, not read from its imports: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- #1088, a proof that the picture shows the largest realistic item counts: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Built before: the measures of #1088 and of its two comments are on the base. The rules `short-scroll-box`, `nested-scroll`, `cut-scroll-area`, `clipped-box` and `row-cue` are in `.hooks/ui_rows.py`, with tests in `tests/test_ui_scroll_box.py`, `tests/test_ui_measure_gaps.py` and `tests/test_ui_row_cue.py`.
Owners: `.hooks/ui_screens.py`, `.hooks/ui_needs.py`, `.hooks/ui_unchanged.py`, `.hooks/local_ui_proof.py`, `.hooks/ship_evidence.py`, `.hooks/ui_exempt.py`, `.hooks/ui_plan_owner.py`, `.hooks/look_prepare.py`; `.agents/skills/he-plan/references/ux.md`; `tests/test_ui_screens.py`, `tests/test_ui_full_state.py`.
Same cause: the needed captures come only from the routes that a plan names, never from the changed files; searched `.hooks` for `UNCHANGED_LINE` and `Capture:`, no other reader asks for a capture.
Single source: the route of a page file comes from `plan_features.feature`; the import forms come from `ui_exempt`, whose import map becomes one function with two callers.
New module: `.hooks/ui_screens.py`, because `ui_needs.py` holds the needed captures of a plan and the reading of a project's page files and imports is its own subject. It loads only for a plan with the unchanged line.

## Decisions + authorization

Handoff: Clarification
Blockers: The second reader of the sources has not run, since this builder may start no agent; the coordinator starts it and then sets the plan to Ready.
Authority: Autonomous — the coordinator's start message and builder brief authorize local commits and checks on this branch; the coordinator owns review, push and delivery.

### #1712: which pair answers for a changed screen file

The unchanged line can hold several pairs, one after the other: `N/A — unchanged: ![Before](a) ![After](b) — /a; ![Before](c) ![After](d) — /b`. Every pair is compared, as the first one was before.

| Changed file, still on disk | A pair answers for it when |
| --- | --- |
| a page file with a readable route | its After capture is of that route, or its text names the file |
| a file that pages with a readable route import, also through other files, or a layout above pages | its After capture is of one of those routes, or its text names the file or its folder |
| a screen file (`Screen` or `Page` name, or a routed file of a screens, views or pages folder) that no such page imports | its text names the file |
| any other file that no such page imports | its text names the file or its folder, or a screen file that imports it |
| the only changed file, when it is no page file with a readable route | as before: any pair |
| a deleted file | not asked |

One pair answers for one page or screen file by name, so one pair cannot name all screens. A pair whose capture is of a changed page answers for no other page or screen by name. Any number of pairs can be added, so there is always a way on.
With several plans, the unchanged plans answer for the files that their scope lines name, unless another visual plan names the file too. When every visual plan is unchanged, they answer for all files. A route on the `Surface:` line of another visual plan needs no pair, since its own capture is compared.
A `[name]` part of a route matches one part of a page address, `[...name]` one or more and `[[...name]]` any number. A page address below a base path or a language part counts when the project has no page at exactly that address.

### #1088: the full data state

The plan writes `full: <route>` on the `Capture:` line, as in `Capture: full: /orders, 400 orders; ...`. Several routes are joined by a comma or `and`. The check then asks for a clean capture set named `<page>-full` of that route at each width, besides a capture of the normal data. A full set whose pictures all equal the normal ones shows the normal data and is refused. A route that the `Surface:` line does not name is refused. `look prepare` stops before its first capture and gives the capture command, because it cannot load the data.
The word `full` without `:` and a route stays prose, so no plan of today asks for more.

## Acceptance + steps

- [x] Regression: an unchanged plan needs a pair of each changed screen (#1712, Problem) → `tests/test_ui_screens.py::test_an_unchanged_plan_needs_a_pair_of_each_changed_screen`; fix in `.hooks/ui_screens.py`
- [x] Regression: each pair of the unchanged line is compared (#1712, Suggestion) → `tests/test_ui_screens.py::test_each_pair_of_the_unchanged_line_is_compared`; fix in `.hooks/ui_unchanged.py`
- [x] Regression: a screen with no readable route is named, and the pair line can name its file (start message) → `tests/test_ui_screens.py::test_a_screen_with_no_readable_route_is_named_and_can_be_named_on_the_pair`; fix in `.hooks/ui_screens.py`
- [x] Logic: one pair is enough for a changed part that several screens share (#1712, Suggestion) → `tests/test_ui_screens.py::test_one_pair_is_enough_for_a_part_that_screens_share`
- [x] Logic: one changed part, one changed screen, a base path, a query and a named page stay accepted → `tests/test_ui_screens.py::test_changes_that_one_pair_proves_stay_accepted`
- [x] Regression: the full data state that a plan names needs its own capture (#1088, Suggestion 2) → `tests/test_ui_full_state.py::test_the_full_state_that_a_plan_names_needs_its_own_capture`; fix in `.hooks/ui_needs.py`
- [x] Logic: prose with the word `full` asks for nothing → `tests/test_ui_full_state.py::test_prose_with_the_word_full_names_no_state`

## Baseline + execution

Result: Passed
Evidence: On the base, before an edit: a branch that changes three page files with an unchanged line and one equal pair passed `local_ui_proof_problem`, and a `Capture:` line with `full: /account` asked for no capture. The tests of the first and the fifth step hold both cases.
Execution: One builder; all failing tests come first, then the fixes.

## Risks + recovery

Newly refused: an unchanged plan with more changed screens than pairs. The refusal lists each file with the pair that it needs, so one round is enough. Recovery: revert the fix commits.
Cost: only a plan with the unchanged line loads the new module; the project's files are read only when more than one file changed and one of them is no page file. All other runs do the same work as before.
Stated limit: a pair that names a file is a claim of the plan, as the check cannot see which file draws a picture.
Stated limit: two apps in one repository with the same route count as one screen.

## ux_reference

N/A — no screen changes; only the reading of plan lines and refusal texts.

## Verification

Result: Passed
Evidence: On 24 Dec 2026: the two new test files gave 28 passed. 30 other test files, picked by caller, gave 1,448 passed and none failed; two more, `test_capture_carry.py` and `test_ui_plan_ownership.py`, passed during the build. Before the fixes, 11 of the 25 tests of that time failed, and the 14 near misses passed. The commit order check printed `None`, and the four `Regression:` tests failed on the tree before the first fix.
Measures of #1088: the three test files of the five rules gave 100 passed in a real browser.
Speed: in a made project of 3,300 script files, the read of its pages and imports took 1.4 s. Only a plan with the unchanged line pays it. `hook_work.py` gave counts at or under the base and CPU inside the band for the Stop, pre-push, session and guard entries.
E2E: N/A — no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: Two gaps on the base branch, each with a failing test now: a pair of one screen that proved many (#1712) → `tests/test_ui_screens.py::test_an_unchanged_plan_needs_a_pair_of_each_changed_screen`; a full data state that no check asked for (#1088) → `tests/test_ui_full_state.py::test_the_full_state_that_a_plan_names_needs_its_own_capture`. No new rule text is needed beyond the two forms in `ux.md`.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
