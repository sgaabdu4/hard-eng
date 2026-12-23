# Backlog batch 92: names on the Surface line and on plan scope lines (#1714 #1492)

Status: Draft

## Outcome + scope

A brace form on a plan scope line names its paths and never its folder, and a route that the `Surface:` line reader does not read before the first `rendered by` is refused with the accepted form. Non-goals: a new check, option, dependency or module, bracket folders such as `[id]` in a path, and the reading of the text after the first `rendered by`.
Journeys: N/A — no person uses a screen or a message channel here; an agent reads a refusal of a check.

## Sources + coverage

Sources: issue #1714, read in full; issue #1492 with its two comments, read in full; the coordinator's builder brief and start message of this batch, read in full; the batch 92 notes of the batch plan, read in full.
Reviewer: Pending
Deliverables: None

- #1714, "expands a brace form into its paths or refuses it": In scope — a brace form on a scope line names its paths and never its folder
- #1714, "No reader may turn a path that it cannot read into its folder": In scope — a brace form on a scope line names its paths and never its folder
- #1492, "`/a, also /b` and `the page /a`": In scope — an unread route in any item before the first `rendered by` is refused
- #1492, comment 2, "every item before the first `rendered by`, in any part": In scope — an unread route in any item before the first `rendered by` is refused
- #1492, "A new refusal must not hit a line that is correct today": In scope — a destination, a file path, a read route, a parent of a read route and a separator stay accepted
- #1492, comment 1, "the refusal must name the accepted form": In scope — the refusal shows the accepted form
- #1492, "run the old reader and the new reader over real `Surface:` lines": In scope — the old and the new reader are run over every Surface line of the tracked plans

## Repository context

Owners: `.hooks/ui_plan_owner.py` (`_names`, `section_routes`, `_unread_problem`, `_unread_route`); `tests/test_ui_plan_ownership.py`, `tests/test_ui_capture_match.py`.
Same cause: the #1473 fix refused an unread route only after the first `rendered by`; it helped there and left the earlier items. `PLAN_PATH_TOKEN` is the one path reader of a plan scope line; searched `.hooks` for `Owners:` and `PLAN_PATH_TOKEN`, no second reader.
Single source: the paths of a scope line are read only by `_names`; the routes of a `Surface:` line only by `section_routes`. No copy.

## Decisions + authorization

Blockers: The second reader of HE-SOURCE-COVERAGE has not run; the builder can start no reader. The coordinator starts one, gives it only the sources and this plan, and writes its result on the Reviewer line.
Handoff: Clarification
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

"Nothing" is the brace word only: other paths on the line are read as before. It is never the folder before the brace. A brace form is expanded, not refused, as the start message says.

### #1492: items before the first `rendered by`

| Form of a word that starts with `/` | Result |
| --- | --- |
| first word of its item, also in backticks | read, as before |
| a later word of an item that starts with a route, such as `/a also /b` | refused |
| a word of an item with no route first, such as `also /b`, `the page /a` | refused |
| a destination: the two words before are a redirect or link verb and `to`, such as `redirects to /login` | accepted |
| a file path: a dot in the last segment | accepted |
| a route that the line reads anywhere | accepted |
| a parent of a read route, not `/` | accepted |
| a `/` alone between two words, as in `list / detail` | accepted |
| the same text after the first `rendered by` | as before |

The destination verbs are a closed list: redirect, redirects, redirected, redirecting, link, links, linked, linking, navigate, navigates, goes. A word such as `to` alone is not enough, because `the change to /b` names a surface.

## Acceptance + steps

- [ ] Regression: a brace form on a scope line names its paths and never its folder (#1714, Problem) → `tests/test_ui_plan_ownership.py::test_a_brace_form_names_its_paths_and_never_its_folder`; fix in `.hooks/ui_plan_owner.py`
- [ ] Regression: an unread route in any item before the first `rendered by` is refused (#1492, Reproduction) → `tests/test_ui_capture_match.py::test_no_route_before_rendered_by_is_dropped_in_silence`; fix in `.hooks/ui_plan_owner.py`
- [ ] Logic: the refusal shows the accepted form (#1492, comment 1) → `tests/test_ui_capture_match.py::test_no_route_before_rendered_by_is_dropped_in_silence`
- [ ] Logic: a destination, a file path, a read route, a parent of a read route and a separator stay accepted (#1492, Suggestion) → `tests/test_ui_capture_match.py::test_prose_before_rendered_by_stays_accepted`
- [ ] Logic: the old and the new reader are run over every Surface line of the tracked plans (#1492, Suggestion) → N/A — a one-time comparison; Verification gives its counts

## Baseline + execution

Result: Passed
Evidence: On the base `39e9b3cc5`, before an edit: `python3 .hooks/hard-eng.py check --base 39e9b3cc5 --static --plan-stage Draft` passed with exit code 0, and it ran the secret scan only, as no package read the change. Both faults were reproduced with `_names` and `surface_routes_or_problem`.
Execution: One builder; each fault gets its failing test commit, then its fix commit.

## Risks + recovery

A route that is only a destination and follows another verb, such as `takes the user to /x`, is now refused; the refusal names the accepted forms. A brace form that cannot be read, or a folder whose real name holds braces and is written as a folder, names nothing. Each change is one commit; revert it.

## ux_reference

N/A — no screen changes; only the reading of plan lines and one refusal text.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR, runs the ship stages and lands it.
