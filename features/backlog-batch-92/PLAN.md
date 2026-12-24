# Backlog batch 92: names on the Surface line and on plan scope lines (#1714 #1492)

Status: Complete

## Outcome + scope

A brace form that can be read names its paths on a plan scope line, one that cannot be read names nothing and is refused when it may mean a changed screen file, and neither names the folder; a route that the `Surface:` line reader does not read before the first `rendered by` is refused with the accepted form. Non-goals: a new check, option, dependency or module, bracket folders such as `[id]` in a path, and the reading of the text after the first `rendered by`.
Journeys: N/A — no person uses a screen or a message channel here; an agent reads a refusal of a check.

## Sources + coverage

Sources: issue #1714, read in full; issue #1492 with its two comments, read in full; the coordinator's builder brief and start message of this batch, read in full; the batch 92 notes of the batch plan, read in full.
Reviewer: a second reader read the sources and this plan. It found that the plan did not call "names nothing" a departure from the issue, that two rows promised more than the change does (bracket folders, a destination after another verb), that the outcome did not agree with the table, and that the size of the compared sample was no stated limit. Repaired: each is in a row, a line or a limit here.
Deliverables: None

- #1714, "expands a brace form into its paths or refuses it when the plan is checked, with a step": In scope — a brace form on a scope line names its paths and never its folder
- #1714, "or refuses it when the plan is checked, with a step" (only when it may mean a changed screen file that the plan does not name and does not fit): In scope — a brace form that cannot be read is refused with a step
- The coordinator's note of 24 Dec 2026, five faults that a fresh reader found on this branch, finding 3: In scope — many brace groups in one row are not multiplied
- #1714, "No reader may turn a path that it cannot read into its folder" (brace forms only; a path through a folder such as `[id]` is a stated limit): In scope — a brace form on a scope line names its paths and never its folder
- #1492, "`/a, also /b` and `the page /a`": In scope — an unread route in any item before the first `rendered by` is refused
- #1492, comment 2, "every item before the first `rendered by`, in any part": In scope — an unread route in any item before the first `rendered by` is refused
- #1492, "A new refusal must not hit a line that is correct today" (a destination after another verb is refused, a stated limit): In scope — a destination after a listed verb and `to`, a file path, a read route, a parent of a read route and a separator stay accepted
- #1492, comment 1, "the refusal must name the accepted form": In scope — the refusal shows the accepted form
- #1492, "run the old reader and the new reader over real `Surface:` lines" (the plans here hold no such line, and plans of installed projects were not at hand, both stated limits): In scope — the old and the new reader are run over every Surface line in this repository's files

## Repository context

Owners: `.hooks/ui_plan_owner.py` (`_names`, `section_routes`, `_unread_problem`, `_unread_route`); `tests/test_ui_plan_ownership.py`, `tests/test_ui_capture_match.py`.
Same cause: the #1473 fix refused an unread route only after the first `rendered by`; it helped there and left the earlier items. `PLAN_PATH_TOKEN` is the one path reader of a plan scope line; searched `.hooks` for `Owners:` and `PLAN_PATH_TOKEN`, no second reader.
Single source: the paths of a scope line are read only by `_names`; the routes of a `Surface:` line only by `section_routes`. No copy.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the coordinator's start message and builder brief authorize local commits and checks on this branch; the coordinator owns review, push and delivery.

### #1714: brace forms on a scope line

| Form | Names |
| --- | --- |
| `a/{one,two}.tsx`, also with spaces after the commas | each path |
| several groups in one path | each combination |
| a nested group | nothing |
| an unclosed group, or a `}` with no `{` | nothing |
| an empty group `{}` or an empty part `{a,}` | nothing |
| one part and no comma, such as `{id}` | nothing |
| a part with a space in it | nothing |
| a file path written in full in the line | that file, as before |

"Nothing" is the brace word only: other paths on the line are read as before. It is never the folder before the brace. A form that would bring the paths of one line above 100 also names nothing.

With several changed plans, a brace form with a folder before its first brace is refused when all of these hold: it cannot be read and a changed screen file lies in that folder, or it names that file without its ending or its folder without the last `/`; the plan names that file nowhere else; and the plan's reference does not fit that file. The base refused these cases too, through the folder before the brace. The step is: write each path in full, a file with its ending and a folder with `/` at its end. With one changed plan the plan answers for every file, so the form changes nothing and is not refused.

### #1492: items before the first `rendered by`

| Form of a word that starts with `/` | Result |
| --- | --- |
| first word of its item, also in backticks | read, as before |
| a later word of an item that starts with a route, such as `/a also /b` | refused |
| a word of an item with no route first, such as `also /b`, `the page /a` | refused |
| a destination: a listed verb and then `to` come before it, with at most two words after each and none of them a route, such as `redirects back to the /login page` | accepted |
| a file path: a dot in the last segment | accepted |
| a route that the line reads anywhere, also with a `/` more or less at its end | accepted |
| a parent of a read route, not `/` | accepted |
| a `/` alone between two words, as in `list / detail` | accepted |
| the same text after the first `rendered by` | as before, but a `/` more or less at the end of a read route is accepted |

These rules also hold for a line with no `rendered by` at all, such as `/a; also /b`. The separator row and the verb list are this plan's own choices. The destination verbs are a closed list: redirect, redirects, redirected, redirecting, link, links, linked, linking, lead, leads, leading, navigate, navigates, go, goes. The refusal lists them. A word such as `to` alone is not enough, because `the change to /b` names a surface.

## Acceptance + steps

- [x] Regression: a brace form on a scope line names its paths and never its folder (#1714, Problem) → `tests/test_ui_plan_ownership.py::test_a_brace_form_names_its_paths_and_never_its_folder`; fix in `.hooks/ui_plan_owner.py`
- [x] Regression: a brace form that cannot be read is refused with a step (#1714, Problem) → `tests/test_ui_plan_ownership.py::test_a_brace_form_that_cannot_be_read_is_refused_with_a_step`; fix in `.hooks/ui_plan_owner.py`
- [x] Logic: many brace groups in one row are not multiplied (the coordinator's note, finding 3) → `tests/test_ui_plan_ownership.py::test_many_brace_groups_in_one_row_are_not_multiplied`
- [x] Regression: an unread route in any item before the first `rendered by` is refused (#1492, Reproduction) → `tests/test_ui_capture_match.py::test_no_route_before_rendered_by_is_dropped_in_silence`; fix in `.hooks/ui_plan_owner.py`
- [x] Logic: the refusal shows the accepted form (#1492, comment 1) → `tests/test_ui_capture_match.py::test_no_route_before_rendered_by_is_dropped_in_silence`
- [x] Logic: a destination after a listed verb and `to`, a file path, a read route, a parent of a read route and a separator stay accepted (#1492, Suggestion and comment 1) → `tests/test_ui_capture_match.py::test_prose_before_rendered_by_stays_accepted`
- [x] Logic: the old and the new reader are run over every Surface line in this repository's files (#1492, Suggestion) → N/A — a one-time comparison; Verification gives its counts

## Baseline + execution

Result: Passed
Evidence: On the base `39e9b3cc5`, before an edit: `python3 .hooks/hard-eng.py check --base 39e9b3cc5 --static --plan-stage Draft` passed with exit code 0, and it ran the secret scan only, as no package read the change. Both faults were reproduced with `_names` and `surface_routes_or_problem`.
Execution: One builder; all failing tests come first, then the fixes.

## Risks + recovery

A route that is only a destination and follows another verb, such as `takes the user to /x`, is now refused; the refusal names the accepted forms. A brace form that cannot be read, or a folder whose real name holds braces and is written as a folder, names nothing. Recovery: revert the fix commits.
Newly refused: a word that starts with `/` in an item before the first `rendered by`, when the line does not read it. Everything that the base refuses is still refused, except a read route with a `/` more or less at its end, which is the same route.
Stated limit: a path through a folder such as `[id]` can still name its parent folder, as before.
Stated limit: it is not known that the exit 1 of #1714 came from this reader; the reader fault was reproduced by itself.

## ux_reference

N/A — no screen changes; only the reading of plan lines and one refusal text.

## Verification

Result: Passed
Evidence: On 24 Dec 2026: the 3 changed test files gave 234 passed. The 35 test files that name the module or a caller gave 1,300 passed and 1 failed; that test (`test_pr_text_local.py`, a formatter start) also fails on the unchanged base on this machine. The commit order check printed `None`, and the three `Regression:` tests failed on the tree before the first fix. `hook_work.py` gave counts at or under the base and CPU inside the band for the five hook entries.
Old and new reader: the tracked plans hold no real `Surface:` line. The 23 different `Surface:` lines in this repository's files, mostly test inputs, give the same result with both readers. Of 1,632 scope lines in 51 plans, 5 hold a brace; the owned files are the same for each, and none is refused.
Speed: a 17 KB line with 526 brace words and 100 changed files takes 0.03 s, and a 19 KB `Surface:` line 0.01 s.
Readers: a fresh reader of the landing lane found five faults, and a second one found six in the repair. All are repaired, and each has a test case or a corrected sentence.
E2E: N/A — no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: The first repair of #1714 dropped a refusal of the base without a word, so a reader that names nothing must say so. Two faults on the base branch, each with a failing test now: a brace form that named its folder (#1714) → `tests/test_ui_plan_ownership.py::test_a_brace_form_names_its_paths_and_never_its_folder`; a dropped route (#1492) → `tests/test_ui_capture_match.py::test_no_route_before_rendered_by_is_dropped_in_silence`. No new rule or check is needed.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
