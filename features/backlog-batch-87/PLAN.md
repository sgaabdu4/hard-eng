# Backlog batch 87: a yes of a person is read right (#1727 #1742 #1453)

Status: Complete

## Outcome + scope

Quoted words that hold a refusal word are no answer of a person. The printed step for a `DESIGN.md` edit passes the plan check in each kind of plan, a placeholder is no yes, and a Draft plan that only rides along gives no yes. A command finds the owner's words in the `Decision:` lines of the `ux_reference` sections of the tracked plans. Non-goals: a new decisions file, a new module or dependency, a weaker refusal, and work in a hook run.
Journeys: N/A — no person uses a screen or a message channel here; an agent reads printed lines of a command.

## Sources + coverage

Sources: issue #1727, read in full; issue #1742 with its one comment, read in full; issue #1453, read in full; the batch plan section for batch 87, read in full; the builder brief, read in full.
Reviewer: a second reader read the sources and this plan. It found that two proposals had a general rule and no real yes, that two asks of #1453 had no row, that the open parts of #1727 and #1453 stood only in the limits, and that the list of new refusals was not complete. Repaired: each is a row, a limit or a corrected line here.
Deliverables: None

- #1727, "can take a refusal as a yes" (words that refuse with no listed word, such as "skip it", stay open): In scope — quoted words with no quoted question answer nothing when they hold a refusal word beside the name
- #1727, suggestion 1, "answers only when the quoted words hold a phrase of agreement": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); a required phrase would refuse plain instructions such as "keep Save grey on orders", so this part of #1727 stays open
- #1742, "Following the printed step word for word passes the plan check" (the printed step names the section that takes the line): In scope — the printed step for a `DESIGN.md` edit passes the plan check with sources and with a single request
- #1742, "A row with a placeholder place": In scope — a `Proposal` row whose place is a placeholder or a pending word records no yes
- #1742, comment, "read the yes only from a plan that the plan check judges": In scope — a yes in a Draft plan that rides along records nothing
- #1742, "No other plan row changes its verdict": In scope — the old rows of the DESIGN.md tests keep their verdicts
- #1453, "No tool finds the owner's earlier decision words" (lines of the `ux_reference` sections only; it prints the plan, the line number and the whole line, so the words, the date and the session where the line holds them): In scope — the `decisions` command prints each `Decision:` line that holds the asked words
- #1453, suggestion, "in a project decisions file": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the command reads the plans, which hold the words already; a separate file stays open in #1453
- #1453, suggestion, `look` and the plan check read that file, and each decision is recorded when it is given: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); it needs that file, so it stays open in #1453

## Repository context

Owners: `.hooks/decision_lines.py` (`answered_names`, the parser of the lines), `.hooks/design_change.py` (the one closed form of a yes and `changed_plans`), `.hooks/plan_coverage.py` (`records_yes`), `.hooks/deliver.py` (the commands).
Same cause: the form of #1718 was made for library parts only, and the `DESIGN.md` step kept its own reader. `edit_refusals` moves to `.hooks/design_change.py`, so one reader serves both.
Single source: the closed form of a yes has one owner, `yes_line` with `asked_names` in `.hooks/design_change.py`. The lines of a plan have one parser, `scan_decisions`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the builder brief authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

Decision: #1727 uses refusal words, not a required phrase of agreement. The words are `no`, `not`, `never`, `nope`, `nah`, `cannot`, `dont` and each `n't`, outside the names of the choice. A required phrase of agreement would refuse plain instructions, which many tests of `look` hold today.
Decision: the tracked plans hold no line that `answered_names` accepted before, so no line turns red and no rule for old lines is needed.
Decision: the `DESIGN.md` question is closed, `Change DESIGN.md?`. A `Proposal` row with a real place still counts, so no old row changes its verdict.
Decision: the typed colour, size and faint text messages say `in the plan first`, not `in a plan row first`, because a row fails in a single-request plan. Two expected strings in `tests/test_ui_exempt_server_image.py` change with them, and the quoted rule sentence in `tests/agent_doc_text.py` changes with the rule. The strings of `tests/agent_doc_text.py` that quote the rule text change in the change of the rule texts.
Decision: `decisions` reads the lines of the `ux_reference` section, as `scan_decisions` does.

## Acceptance + steps

- [x] Regression: quoted words with no quoted question answer nothing when they hold a refusal word beside the name (#1727) → `tests/test_decision_lines.py::test_quoted_words_that_refuse_beside_the_name_answer_nothing`; fix in `.hooks/decision_lines.py`
- [x] Regression: the printed step for a `DESIGN.md` edit passes the plan check with sources and with a single request (#1742) → `tests/test_design_edit.py::test_the_printed_step_followed_word_for_word_passes_the_plan_check`; fix in `.hooks/design_change.py` and `.hooks/plans.py`
- [x] Regression: a `Proposal` row whose place is a placeholder or a pending word records no yes (#1742) → `tests/test_design_edit.py::test_a_row_with_no_real_place_is_not_a_yes`; fix in `.hooks/plan_coverage.py`
- [x] Regression: a yes in a Draft plan that rides along records nothing (#1742) → `tests/test_design_edit.py::test_a_yes_in_a_draft_plan_that_rides_along_is_not_a_yes`; fix in `.hooks/design_change.py`
- [x] Logic: the old rows of the DESIGN.md tests keep their verdicts, and a changed word in the closed line is no yes → `tests/test_design_edit.py::test_only_the_closed_form_is_a_yes_for_design_md`
- [x] Logic: the `decisions` command prints each `Decision:` line that holds the asked words (#1453) → `tests/test_decision_lines.py::test_the_decisions_command_prints_the_lines_that_hold_the_words`
- [x] Logic: the names of a choice are cut out longest first, so a name inside a longer name does not change the answer (a reader's finding on this branch) → `tests/test_decision_lines.py::test_a_name_inside_a_longer_name_does_not_change_the_answer`
- [x] Logic: a link in angle brackets is judged as the same link without brackets, so a placeholder or a pending word in it is no place, and other text in angle brackets stays a placeholder (a reader's findings on this branch) → `tests/test_design_edit.py::test_a_link_in_angle_brackets_is_a_real_place` and `tests/test_design_edit.py::test_a_row_with_no_real_place_is_not_a_yes`
- [x] Logic: no hook run does more work → N/A — `hook_work.py` compares the base and the head, no test can

## Baseline + execution

Result: Passed
Evidence: On the unchanged code, `tests/test_decision_lines.py`, `test_design_edit.py`, `test_design_yes.py`, `test_design_change.py` and `test_decision_owner_words.py` passed. The reported line of #1727 gave `{'promospinner'}`.
Execution: one builder. This plan, then for each fault its failing test and its fix, then the command. The rule texts of this batch land as a change of their own, so this code does not wait for them; the plan of that change names the Reader and the judged agent case.

## Risks + recovery

Newly refused by look and by the yes of a `DESIGN.md` edit: quoted words with a refusal word outside the names, also where the words agree, such as "no footer here" for the choice "no `footer`". The asked form is the way on. Also newly refused for a `DESIGN.md` edit: a `Proposal` row whose place is a placeholder, `TBD`, `TODO` or a pending word, also as a word of a link such as `.../pending-orders`, and a yes in a Draft plan beside a Ready or Complete plan of the branch. Recovery: revert the fix commit.
Stated limit: words that refuse with none of the listed words, such as "skip it", still answer.
Stated limit: a `DESIGN.md` yes in the closed form needs the full `ux_reference` section.
Stated limit: `decisions` does not read a plan section that was replaced by an `N/A` line, or lines of other sections.

## ux_reference

N/A — no screen changes; only printed lines of a command.

## Verification

Result: Passed
Evidence: After the repair of the later finding on a placeholder inside a link in angle brackets, `test_design_edit.py`, `test_design_change.py` and `test_design_yes.py` gave 227 passed, `test_plan_coverage.py` and `test_pr_text_local.py` gave 337 passed and 1 failed, which also fails on the head before the repair, and static and quick passed. Before that: on 24 Dec 2026, on `60ac003be` as the base, with batches 91 and 90 below it: the changed test files of the three batches gave 383 passed; static and quick passed; rest failed only at `source-freshness` (HTTP 403); the commit order check printed `None` and the red proof `bad: 0`; `hook_work.py` gave counts at or under the base and CPU inside the band for five entries. Before the move to that base, on `4707ee6db`: the changed test files passed; static and quick passed; rest passed 21 gates, and `source-freshness` cannot reach its hosts here. The changed rule text had one read by a new session, whose points are repaired, and one agent case, whose answers follow the rules. Before that rebase: On 23 Dec 2026 the 51 test files that name a changed module or function gave 3,270 passed and 8 failed; the same 8 tests failed on the unchanged base, run as root in this container. The static gates passed. The commit order check printed `order: None`, and each of the 4 `Regression:` tests failed on the tree before its fix. `hook_work.py` against the base gave counts at or under the base and a CPU difference inside the control band for stop, pre-push, session, guard and guard-sibling. Over the 50 tracked plans of the base, `answered_names` accepted no line before and accepts none now, and no `DESIGN.md` yes row changed its verdict. After the repair of two faults that a reader found, the 14 test files that name `decision_lines`, `plan_coverage` or `design_change` gave 1,085 passed and 1 failed; that one test also fails on the head before the repair.
E2E: N/A — no user journey.
Real service: N/A — no outside service.
Retro: Four faults on the base branch, each with a failing test now, as the four Regression rows say (#1727, #1742). The complexity gate refused the new command branch only after its commit; run the static gates after the first commit of each hook change. No new rule and no new check came from the retro.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR and lands it.
