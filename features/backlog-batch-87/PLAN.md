# Backlog batch 87: a yes of a person is read right (#1727 #1742 #1453)

Status: Ready

## Outcome + scope

Quoted words that refuse are no answer of a person. The printed step for a `DESIGN.md` edit passes the plan check in each kind of plan, a placeholder is no yes, and a Draft plan that only rides along gives no yes. A command finds the owner's words in the `Decision:` lines of the tracked plans. Non-goals: a new decisions file, a new module or dependency, a weaker refusal, and work in a hook run.
Journeys: N/A — no person uses a screen or a message channel here; an agent reads printed lines of a command.

## Sources + coverage

Sources: issue #1727, read in full; issue #1742 with its one comment, read in full; issue #1453, read in full; the batch plan section for batch 87, read in full; the builder brief, read in full.
Reviewer: No second reader ran, as the builder starts no agents. The builder read each source again against the rows; the coordinator owns the review.
Deliverables: None

- #1727, "can take a refusal as a yes": In scope — quoted words with no quoted question answer nothing when they hold a refusal word beside the name
- #1727, suggestion 1, "answers only when the quoted words hold a phrase of agreement": Proposal — a refusal word beside the name refuses the line, and no phrase of agreement is required, so an instruction such as "keep Save grey on orders" still answers; yes — user, AGENTS.md, "Reuse settled approvals; ask only if missing info changes result"
- #1742, "Following the printed step word for word passes the plan check": In scope — the printed step for a `DESIGN.md` edit passes the plan check with sources and with a single request
- #1742, "A row with a placeholder place": In scope — a `Proposal` row whose place is a placeholder or a pending word records no yes
- #1742, comment, "read the yes only from a plan that the plan check judges": In scope — a yes in a Draft plan that rides along records nothing
- #1742, "No other plan row changes its verdict": In scope — the old rows of the DESIGN.md tests keep their verdicts
- #1453, "No tool finds the owner's earlier decision words": In scope — the `decisions` command prints each `Decision:` line that holds the asked words
- #1453, suggestion, "in a project decisions file": Proposal — no second record: the command reads the plans, which hold the words; yes — user, AGENTS.md, "Optional improvements + extra infra only on explicit request"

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
Decision: `decisions` reads the lines of the `ux_reference` section, as `scan_decisions` does.

## Acceptance + steps

- [ ] Regression: quoted words with no quoted question answer nothing when they hold a refusal word beside the name (#1727) → `tests/test_decision_lines.py::test_quoted_words_that_refuse_beside_the_name_answer_nothing`; fix in `.hooks/decision_lines.py`
- [ ] Regression: the printed step for a `DESIGN.md` edit passes the plan check with sources and with a single request (#1742) → `tests/test_design_edit.py::test_the_printed_step_followed_word_for_word_passes_the_plan_check`; fix in `.hooks/design_change.py` and `.hooks/plans.py`
- [ ] Regression: a `Proposal` row whose place is a placeholder or a pending word records no yes (#1742) → `tests/test_design_edit.py::test_a_row_with_no_real_place_is_not_a_yes`; fix in `.hooks/plan_coverage.py`
- [ ] Regression: a yes in a Draft plan that rides along records nothing (#1742) → `tests/test_design_edit.py::test_a_yes_in_a_draft_plan_that_rides_along_is_not_a_yes`; fix in `.hooks/design_change.py`
- [ ] Logic: the old rows of the DESIGN.md tests keep their verdicts, and only the closed form counts → `tests/test_design_edit.py::test_only_the_closed_form_is_a_yes_for_design_md`
- [ ] Logic: the `decisions` command prints each `Decision:` line that holds the asked words (#1453) → `tests/test_decision_lines.py::test_the_decisions_command_prints_the_lines_that_hold_the_words`
- [ ] Logic: no hook run does more work → N/A — `hook_work.py` compares the base and the head, no test can

## Baseline + execution

Result: Passed
Evidence: On the unchanged code, `tests/test_decision_lines.py`, `test_design_edit.py`, `test_design_yes.py`, `test_design_change.py` and `test_decision_owner_words.py` passed. The reported line of #1727 gave `{'promospinner'}`.
Execution: one builder. This plan, then for each fault its failing test and its fix, then the command.

## Risks + recovery

Newly refused by look and by the yes of a `DESIGN.md` edit: quoted words with a refusal word outside the names, also where the words agree, such as "no footer here" for the choice "no `footer`". The asked form is the way on. Recovery: revert the fix commit.
Stated limit: words that refuse with none of the listed words, such as "skip it", still answer.
Stated limit: a `DESIGN.md` yes in the closed form needs the full `ux_reference` section.
Stated limit: `decisions` does not read a plan section that was replaced by an `N/A` line, or lines of other sections.

## ux_reference

N/A — no screen changes; only printed lines of a command.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — no user journey.
Real service: N/A — no outside service.
Retro: Pending

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR and lands it.
