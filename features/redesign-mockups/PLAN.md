# A redesign mockup may be free of the real components, and normal screen work may not (#1813)

Status: Ready

## Outcome + scope

A page that shows a redesign which the person asked for may be a free mockup, and normal screen work keeps the real app captures. Plain code checks that the person's words on the page were typed by the person. Non-goals: a second model that judges the page, any change of a rule for product code, a new option and a new dependency.
Journeys: N/A — no person uses a screen here; an agent reads the text of the hook.

## Sources + coverage

Sources: issue #1813, read in full; the owner's request of 23 Dec 2026, read in full.
Reviewer: One second reader read only the issue with the owner's words and this plan. It found: no row for the owner's wish that the rule must hold by a check, for a canvas and for the design tokens; a row that did not promise the count for each side; one test line that seemed to promise more than its test; and no word that real words which ask for something else can pass. Repaired: the rows, lines and risks below.
Deliverables: None

- Issue, "A redesign that the person asked for may be shown as a free mockup, with other components, colours and layout.": In scope — a page with the person's own words for a redesign passes
- Issue, "Normal screen work keeps today's rule.": In scope — a page with no such line gets the rule and the one exception
- Issue, "An agent cannot get out of the rule by calling its own change a redesign.": In scope — a page whose quoted words the person did not type is refused
- Issue, "The build that follows a redesign falls under every rule again": In scope — the text for a free mockup says that the build uses the real components, the tokens and the captures
- Issue, "The guides also disagree.": In scope — `HE-REAL-APP-PREVIEW`, the planning guide, the new design guide and the hook say the same
- Issue, "Rules to compare": In scope — the Evidence line gives the number of right answers for each rule, for redesigns and for normal changes
- Issue, "Cases on both sides": In scope — the Evidence line gives the number of right answers for each rule, for redesigns and for normal changes
- Issue, "A test that no rule for product code gets weaker.": Proposal — no new test, because the change edits only the hook for artifact pages and guide text, and the present tests of the product code rules run unchanged; yes — user, the handover of 23 Dec 2026: "Decide design questions yourself."
- Owner's request, "if we don't enforce this, then it might regress as well": In scope — a page whose quoted words the person did not type is refused
- Owner's request, "we can actually use the artifacts and canvas": In scope — `HE-REAL-APP-PREVIEW`, the planning guide, the new design guide and the hook say the same
- Owner's request, "do evals and think about what would be the best solution here": In scope — the Evidence line gives the number of right answers for each rule, for redesigns and for normal changes

## Repository context

Owners: `.hooks/previews.py` holds the hook for artifact pages; `.hooks/person_words.py` reads what the person typed; `.hooks/question_answers.py` reads the answers of a question dialog.
Same cause: N/A — a new exception, not a bug fix.
Single source: `HE-REAL-APP-PREVIEW` in `requirements.md` owns the rule, and the other guides link to it.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "Decide design questions yourself. Ask the owner only for a secret, a payment, an approval of a step that is hard to undo, or a product choice." (the owner's handover of 23 Dec 2026).

- Decision: the agent finds the words that ask for a redesign, and code proves that they are real. A word list in code was right in only 27 of 60 cases.
- Decision: the quote has at least three words, so one common word does not pass.
- Decision: an answer that the person gave in a question dialog counts as the person's words.
- Decision: a yes to the question "Do you want a free redesign mockup?" also counts, because a yes has no three words.
- Decision: with no readable session log, the page goes on with the rule text, because nothing can be proved.

## Acceptance + steps

- [ ] Logic: a page with the person's own words for a redesign passes → `tests/test_previews.py::test_words_that_the_person_typed_allow_a_free_mockup`
- [ ] Logic: a page whose quoted words the person did not type is refused → `tests/test_previews.py::test_a_redesign_that_the_person_did_not_ask_for_is_refused`
- [ ] Logic: a page with no such line gets the rule and the one exception → `tests/test_previews.py::test_notes_artifact_page_calls`
- [ ] Logic: the text for a free mockup says that the build uses the real components, the tokens and the captures → `tests/test_previews.py::test_words_that_the_person_typed_allow_a_free_mockup`
- [ ] `HE-REAL-APP-PREVIEW`, the planning guide, the new design guide and the hook say the same → N/A — text
- [ ] the Evidence line gives the number of right answers for each rule, for redesigns and for normal changes → N/A — a comparison with test agents is not a repeatable test

## Baseline + execution

Result: Passed
Evidence: On the starting commit (`adc93c13c`), `tests/test_previews.py` passes.
Execution: One builder. Order: this plan, the failing tests, the change, the guide text, the record of the results. A second reader compares the plan with its sources and a fresh reader compares the guide text. The code review runs through `challenge`.

## Risks + recovery

- The code proves that the words are real, not that they ask for a redesign. An agent can quote real words that ask for something else. In the comparison, no test agent did so.
- A worker that gets the person's words through another agent has no typed words in its log. It is refused and must ask the person.
- Only the `Artifact` tool of Claude Code has this hook. A canvas made with another tool may be used by the same rule, but no code checks it.
- Recovery: revert the change commit; every page then gets the old text.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending — the runs after the change.
E2E: N/A — no user journey changes; the tests run the real hook command.
Real service: N/A — no outside service is called.
AI calls: N/A — none in the product.
Retro: Pending — written at the end of the task.

Delivery target: Merge
Delivery: Pending — required remote proof.
