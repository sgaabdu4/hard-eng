# A pair of each changed screen, and a full data state (#1712 #1088)

Status: Complete

## Outcome + scope

A plan that says nothing changes on screen is judged on every changed screen file. A plan with real captures is refused when it misses a changed page at a fixed address. A plan can name the `full` data state of a page, which the check then asks for. Non-goals: a reader of a router config such as React Router, the reading of `import` lines in Dart or Swift, the ship stage of a pull request with several plans, and a check that reads how many rows a picture shows.
Journeys: N/A — no person uses a screen or a message channel here; an agent reads a refusal of a check.

## Sources + coverage

Sources: issue #1712, read in full; issue #1088 with its two comments, read in full; the coordinator's builder brief and start message of this batch, read in full; the entries of both issues in the batch plan, read in full.
Reviewer: A second reader compared the plan with both sources, and the points that the reader found are repaired.
Deliverables: None

- #1712, "Ask for a before and after capture of each such screen, or of one screen for each group that shares the changed component, before the review": In scope — an unchanged plan needs a pair of each changed screen
- #1712, title and Problem, the changed screens of any plan, also one with real captures: In scope — a changed page that no Surface route shows is refused by name
- #1712, "of one screen for each group that shares the changed component": In scope — one pair is enough for a changed part that several screens share
- #1712, "with the same file-to-screen reading that the capture rules use": In scope — one owner reads the screens for both kinds of plan
- #1712, the first step is a fixture that shows the fault: In scope — an unchanged plan needs a pair of each changed screen
- #1088, Suggestions 1 and 3, a measure of a box or list that scrolls too early or is cut off: In scope — the measures of the base still find the scroll and row faults
- #1088, both comments (a row cue, a nested scroll, the last item, a cut scroll area): In scope — the measures of the base still find the scroll and row faults
- #1712, "A plan that says \"no visual change\" is a claim that the comparison proves, not a reason to skip it": In scope — each pair of the unchanged line is compared
- The coordinator's start message, "a screen that can not be mapped is named in the refusal": In scope — a screen with no readable route is named, and the pair line can name its file
- The coordinator's start message, "a project whose routes can not be read must get a clear way on, not a dead end": In scope — a screen with no readable route is named, and the pair line can name its file
- #1088, "let a plan name a \"full\" data state for a page (the largest realistic item counts), and capture that state too": In scope — the full data state that a plan names needs its own capture
- #1712, the screens of a native app that are named one by one: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the point is open because no reader of the repository follows Dart or Swift imports to a screen
- #1088, a proof that the picture shows the largest realistic item counts: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the point is open because a check cannot count the rows in a picture

## Repository context

Built before: the measures of #1088 and of its two comments are on the base. The rules `short-scroll-box`, `nested-scroll`, `cut-scroll-area`, `clipped-box` and `row-cue` are in `.hooks/ui_rows.py`, with tests in `tests/test_ui_scroll_box.py`, `tests/test_ui_measure_gaps.py` and `tests/test_ui_row_cue.py`.
Owners: `.hooks/ui_screens.py`, `.hooks/ui_needs.py`, `.hooks/ui_unchanged.py`, `.hooks/local_ui_proof.py`, `.hooks/ship_evidence.py`, `.hooks/ui_exempt.py`, `.hooks/bloat_alias.py`, `.hooks/ui_plan_owner.py`, `.hooks/look_prepare.py`; `.agents/skills/he-plan/references/ux.md`, `.agents/skills/he-ship/references/checks.md`; `tests/test_ui_screens.py`, `tests/test_ui_screen_names.py`, `tests/test_ui_full_state.py`.
Same cause: the needed captures come only from the routes that a plan names, never from the changed files; searched `.hooks` for `UNCHANGED_LINE` and `Capture:`, no other reader asks for a capture.
Single source: the route of a page file comes from `plan_features.feature`; the import forms come from `ui_exempt`, whose import map becomes one function with two callers. The `paths` of a tsconfig come from `bloat_alias`, which already read them for the bloat audit.
New module: `.hooks/ui_screens.py`, because `ui_needs.py` holds the needed captures of a plan and the reading of a project's page files and imports is its own subject. It loads only for a plan with the unchanged line or with a Surface route.

## Decisions + authorization

Handoff: Approval
Blockers: None
Authority: Autonomous — the coordinator's start message and builder brief authorize local commits and checks on this branch; the coordinator owns review, push and delivery.

### #1712: which pair answers for a changed screen file

The unchanged line can hold several pairs, one after the other, or on lines of their own: `N/A — unchanged: ![Before](a) ![After](b) — /a; ![Before](c) ![After](d) — /b`. Every pair is compared, as the first one was before.

| Changed file, still on disk | A pair answers for it when |
| --- | --- |
| a page file with a readable route | its After capture is of that route, or its text names the file |
| a file that pages with a readable route import, also through other files, or a layout above pages | its After capture is of one of those routes, or its text names the file or its folder |
| a screen file (`Screen` or `Page` name, or a routed file of a screens, views or pages folder) that no such page imports | its text names the file |
| any other file that no such page imports | its text names the file or its folder, or a file that imports it, changed or not |
| a script file that draws something and that no page and no changed file imports | as the row above, but a pair that shows no screen file shows only one such file, and a folder with more of them shows none |
| a story, a route handler, or e-mail, PDF, image or server code | not asked, as no picture of a page shows it |
| the only changed file, when it is no page file with a readable route | as before: any pair |
| a deleted file | not asked |

One pair answers for one page or screen file. When its text names a page or screen file, that file counts, and the page that its address would open does not. So a page that opens at another address, such as after a redirect or a host rewrite, has a way on. One case stays refused: the address is the own route of another changed page, and that is the home page or the route of the named page does not end with it.
One capture set counts for one pair, also when the plan links it at three widths. Any number of pairs can be added.
Imports are followed by a relative path, by `@/` and `~/`, by the `paths` of a tsconfig and by the `$lib` folder of SvelteKit.
With several plans, the unchanged plans answer for the files that their scope lines name, unless another visual plan names the file too. When every visual plan is unchanged, they answer for all files. A route on the `Surface:` line of another visual plan needs no pair, since its own capture is compared.
A `[name]` part of a route matches one part of a page address, `[...name]` one or more and `[[...name]]` any number. A page address below a base path or a language part counts when the project has no page at exactly that address.

### #1712: a plan with real captures

A changed page file whose route has no `[name]` part is refused by name when no route of a Surface line and no capture shows it. Nothing is refused when the address is in doubt: a route with a `[name]` part, a page that only sends the visitor on, and one page for each Surface route that no page file has. The way on is to add the route to the Surface line.
Decision: only page files are asked for, because the reader knows no address of other files.

### #1088: the full data state

The plan writes `full: <route>` on the `Capture:` line, as in `Capture: full: /orders, 400 orders; ...`. Several routes are joined by a comma or `and`. The check then asks for a clean capture set named `<page>-full` of that route at each width, besides a capture of the normal data. A full set whose pictures all equal the normal ones shows the normal data and is refused. A route that the `Surface:` line does not name is refused. `look prepare` stops before its first capture and gives the capture command, because it cannot load the data.
The word `full` without `:` and a route stays prose, so no plan of today asks for more.

## Acceptance + steps

- [x] Regression: an unchanged plan needs a pair of each changed screen (#1712, Problem) → `tests/test_ui_screens.py::test_an_unchanged_plan_needs_a_pair_of_each_changed_screen`; fix in `.hooks/ui_screens.py`
- [x] Regression: each pair of the unchanged line is compared (#1712, Suggestion) → `tests/test_ui_screens.py::test_each_pair_of_the_unchanged_line_is_compared`; fix in `.hooks/ui_unchanged.py`
- [x] Regression: a pair that an editor wrapped over two lines is compared, a pair in a list is read, and a line with no readable pair is refused (second reader) → `tests/test_ui_screens.py::test_a_pair_that_an_editor_wrapped_is_compared`, `tests/test_ui_screens.py::test_an_unchanged_line_with_no_readable_pair_is_refused`, `tests/test_ui_screen_names.py::test_pairs_on_more_lines_are_all_read`; fix in `.hooks/ui_unchanged.py`
- [x] Regression: a screen with no readable route is named, and the pair line can name its file (start message) → `tests/test_ui_screens.py::test_a_screen_with_no_readable_route_is_named_and_can_be_named_on_the_pair`; fix in `.hooks/ui_screens.py`
- [x] Logic: one pair is enough for a changed part that several screens share (#1712, Suggestion) → `tests/test_ui_screens.py::test_one_pair_is_enough_for_a_part_that_screens_share`
- [x] Logic: one changed part, one changed screen, a base path, a query and a named page stay accepted → `tests/test_ui_screens.py::test_changes_that_one_pair_proves_stay_accepted`
- [x] Regression: the full data state that a plan names needs its own capture (#1088, Suggestion 2) → `tests/test_ui_full_state.py::test_the_full_state_that_a_plan_names_needs_its_own_capture`; fix in `.hooks/ui_needs.py`
- [x] Logic: prose with the word `full` asks for nothing → `tests/test_ui_full_state.py::test_prose_with_the_word_full_names_no_state`

- [x] Logic: a changed page that no Surface route shows is refused by name, and a page in doubt is not (#1712, title) → `tests/test_ui_screen_names.py::test_a_changed_page_that_no_surface_route_shows_is_refused_by_name`; fix in `.hooks/ui_screens.py`
- [x] Logic: one owner reads the screens for both kinds of plan (#1712, Suggestion) → `tests/test_ui_screen_names.py::test_a_page_in_doubt_or_on_the_surface_line_is_not_refused`; both checks are in `.hooks/ui_screens.py`
- [x] Logic: the measures of the base still find the scroll and row faults (#1088, Suggestions 1 and 3, both comments) → `tests/test_ui_scroll_box.py::test_a_scroll_box_shows_at_least_one_whole_row`, `tests/test_ui_row_cue.py::test_a_row_that_opens_other_content_shows_a_cue`; `tests/test_ui_measure_gaps.py` holds the other measures

## Baseline + execution

Result: Passed
Evidence: On the base, before an edit: a branch that changes three page files with an unchanged line and one equal pair passed `local_ui_proof_problem`, and a `Capture:` line with `full: /account` asked for no capture. The tests of the first and the fifth step hold both cases.
Execution: One builder; all failing tests come first, then the fixes.

## Risks + recovery

Newly refused: an unchanged plan with more changed screens than pairs, and a plan with real captures that misses a changed page at a fixed address. The refusal lists each file with the pair that it needs, so one round is enough. Recovery: revert the fix commits.
Cost: a plan with real captures starts no new process, except one list of the files just before a refusal. For a plan with the unchanged line, the project's files are read only when more than one file changed and one of them is no page file. All other runs do the same work as before.
Stated limit: a pair that names a file is a claim of the plan, as the check cannot see which file draws a picture.
Stated limit: a pair that names a screen file can add a folder with loose files, and each counts as a part of that screen. A file that nobody imports looks the same whether it is a part or a screen.
Stated limit: a pair whose text names the source folder and an unchanged file of it, such as a router, counts for all loose files of that folder.
Stated limit: a plan with real captures is never asked for a page with a `[name]` part in its route, so not for any page below a language folder such as `app/[locale]/`.
Stated limit: a file that imports many screens, such as a router or a barrel file (`src/ui/index.ts`), makes a pair that names it, or a page that imports it, count for all of them.
Stated limit: a changed `error`, `loading` or `not-found` file is proved by a normal picture of a page below it, which does not show that state.
Stated limit: an import by the package name of a workspace, or by `paths` that stand only in another config than `tsconfig.json` and its `extends` chain, is not followed. The pair must then name the file.
Stated limit: the Surface line needs each changed page, but one clean capture set still counts for all routes of that line. A changed file that is no page is not asked for in such a plan, and any capture record in the checkout counts as a capture of its page.
Stated limit: with several plans, a changed screen file that no unchanged plan names on a scope line is not asked for a pair.
Stated limit: `full:/orders` with no space, and `Full:` with a capital letter, are read as prose with no word about it.
Stated limit: a changed stylesheet or file of texts, a script or Dart file with no markup, a file that only starts the app, or a file of a mail folder, for which no page can be read, asks for no pair of its own. So does a stylesheet that only another stylesheet or a screen file with no page imports, and each such file of an app with no page files. A replay of this rule on 44 landed changes of real projects showed that such files (global styles, mockup styles, helpers) were most of the wrong refusals.
Stated limit: two apps in one repository with the same route count as one screen.

## ux_reference

N/A — no screen changes; only the reading of plan lines and refusal texts.

## Verification

Result: Passed
Evidence: On 24 Dec 2026: the two new test files gave 28 passed. 30 other test files, picked by caller, gave 1,448 passed and none failed; two more, `test_capture_carry.py` and `test_ui_plan_ownership.py`, passed during the build. Before the fixes, 11 of the 25 tests of that time failed, and the 14 near misses passed. The commit order check printed `None`, and the four `Regression:` tests failed on the tree before the first fix.
Repair after the second reader: `tests/test_ui_screen_names.py` gave 19 passed; without the repair, 14 of them failed and the 5 near misses passed. That file and 30 others, picked by the changed modules and rule texts, gave 1,480 passed and none failed.
Repair after the replay on real projects: `tests/test_ui_screen_names.py` holds a case with style and helper files, red before the repair, and a case of a script file that draws a screen, which is still refused. Two cases more, a start file with its HTML shell and Dart styles with a file of texts, were red before their repair; with it the two files of the screen check gave 44 passed.
Measures of #1088: the three test files of the five rules gave 100 passed in a real browser.
Speed: in a made project of 3,300 script files, the read of its pages and imports took 1.4 s. Only a plan with the unchanged line pays it; this was measured before the repair. `hook_work.py` gave counts at or under the base and CPU inside the band for the Stop, pre-push, session and guard entries.
E2E: N/A — no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: Two gaps on the base branch, each with a failing test now: a pair of one screen that proved many (#1712) → `tests/test_ui_screens.py::test_an_unchanged_plan_needs_a_pair_of_each_changed_screen`; a full data state that no check asked for (#1088) → `tests/test_ui_full_state.py::test_the_full_state_that_a_plan_names_needs_its_own_capture`. No new rule text is needed beyond the two forms in `ux.md`.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
