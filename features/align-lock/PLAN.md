# Let code disprove an align claim and never fail a text for its alignment

Status: Complete

## Outcome + scope

`look` no longer stamps an `[align]` item that has no claim as a code Fail. Code now only disproves an align claim: an item with no claim (`not centred`) on a text measured as centred is a Pass, and a text that is not centred stays with the reviewer, so a Design system align Fail needs its DESIGN.md quote and can be disputed. The `centred` claim keeps its rule. Size, tap and far keep their fixed limits and stay decided by code. A stored record that holds an old `[align] — code:` Fail is not carried by the next `look` run, and it no longer blocks a dispute. Non-goals: a new align limit, a change to size, tap or far, and a change to the measure step.

## Sources + coverage

Sources: the maintainer's brief of 2026-11-28, read in full. The fault was seen in a real `look` run: a two-line intro that is left-aligned, where the project's DESIGN.md asks a longer intro to be left-aligned, was put under a Design system Fail by code. The dispute was refused (`code decides this item`), and the fix that the record named changed a correct screen.
Reviewer: N/A — one fault with a stated cause and a stated fix.
Deliverables: None

- A no-claim align item on a left text is no code Fail: In scope — A no-claim align item on a left text is no code Fail
- A no-claim align Design system Fail needs a quote and then stands and can be disputed: In scope — A no-claim align Design system Fail needs a quote and then stands and can be disputed
- A no-claim align item on a centred text is a Pass: In scope — A no-claim align item on a centred text is a Pass
- A `centred` claim keeps its rule: In scope — A `centred` claim keeps its rule
- Size, tap and far stay decided by code and refused by the dispute: In scope — Size, tap and far stay decided by code and refused by the dispute
- No other kind gives a code Fail without a fixed limit: In scope — No other kind gives a code Fail without a fixed limit
- A stored align code Fail no longer blocks a dispute: In scope — A stored align code Fail no longer blocks a dispute
- A stored align code Fail is not listed or carried, also on the next look run: In scope — A stored align code Fail is not listed or carried, also on the next look run
- The coverage sentence and the kind text say that code only disproves an align claim: In scope — The coverage sentence and the kind text say that code only disproves an align claim

## Repository context

Owners: `.hooks/look_facts.py` owns the verdicts (`verdict`, `decided_by_code`, `NOTES`, the coverage sentences); `.hooks/look_records.py` owns the stamp (`CODE_STAMP`) and the carry of earlier Fails (`earlier_split`); `.hooks/look_dispute.py` owns the dispute route; `.hooks/look_answer.py` and `.hooks/ui_measure.py` own the two prompt texts for `[align]`.

Kinds in `FACTS`, and whether code can give a Fail:

| Kind | Code Fail | Fixed limit |
| --- | --- | --- |
| size | yes | `LIMITS["text_px"]` |
| tap | yes | the control floor in each fact |
| far | yes | `wide_row_px` and `far_gap_share` |
| align | no (was yes) | none; the reviewer reads DESIGN.md |
| radius | no | none; only a `square` claim is disproved |
| gap | no | none; only a `touch` claim is disproved |
| weight | no | none; only a `bolder` or `lighter` claim is disproved |
| colour | no | none; no fact |

Same cause: searched every kind in `FACTS`. Only align gave a Fail with no fixed limit. Radius, gap and weight give a Pass or no verdict, never a Fail, and colour has no fact, so no other kind needed a change.
Single source: a kind is decided by code exactly when it is in `NOTES` (size, tap, far). `decided_by_code` reads that one table, and the generic verdict path uses it.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator merges through ship; the builder does not ship or merge.

## Acceptance + steps

- [x] A no-claim align item on a left text is no code Fail → `tests/test_look_align_lock.py::test_a_no_claim_align_item_on_a_left_text_is_no_code_fail`
- [x] A no-claim align Design system Fail needs a quote and then stands and can be disputed → `tests/test_look_align_lock.py::test_a_no_claim_align_design_fail_needs_a_quote_and_then_stands`
- [x] A no-claim align item on a centred text is a Pass → `tests/test_look_align_lock.py::test_a_no_claim_align_item_on_a_centred_text_is_a_code_pass`
- [x] A `centred` claim keeps its rule → `tests/test_look_align_lock.py::test_a_centred_claim_is_still_disproved_by_a_text_that_is_not_centred`
- [x] Size, tap and far stay decided by code and refused by the dispute → `tests/test_look_align_lock.py::test_size_tap_and_far_stay_decided_by_code_and_refused_by_the_dispute`
- [x] No other kind gives a code Fail without a fixed limit → `tests/test_look_align_lock.py::test_no_other_kind_gives_a_code_fail_without_a_fixed_limit`
- [x] A stored align code Fail no longer blocks a dispute → `tests/test_look_align_lock.py::test_a_stored_align_code_fail_no_longer_blocks_a_dispute`
- [x] A stored align code Fail is not listed or carried, also on the next look run → `tests/test_look_align_lock.py::test_a_stored_align_code_fail_is_not_listed_or_carried`, `tests/test_look_align_lock.py::test_the_next_look_run_does_not_carry_a_stored_align_code_fail`
- [x] The coverage sentence and the kind text say that code only disproves an align claim → `tests/test_look_keys.py::test_code_decides_text_alignment`, `tests/test_look_facts.py::test_the_prompt_lists_the_kinds_from_the_one_table`

## Baseline + execution

Result: Passed
Evidence: Before any fix, the new test file ran against the `origin/develop` code: 7 of 12 cases failed (the left text got a code Fail, the dispute refused it, the cite rule did not ask for a quote, and the next run carried the old Fail). The log is kept in the builder's scratch folder.
Execution: One builder, test first. The code and the tests go in one commit, and the plan in a second.

## Risks + recovery

A reviewer who writes a no-claim `[align]` item on a left text now needs a DESIGN.md quote for a Design system Fail, as for any other judgement item; before, code stamped it with no quote. A true `not centred` claim now reaches the reviewer's Fail line unchanged, so a wrong one is no longer caught by code, which the maintainer accepted: whether a text must be centred is a reading of DESIGN.md. A stored record with `[align] — code:` keeps its text until a new run; the new run drops that part, and a dispute of it is allowed. A stamped size, tap or far Fail is unchanged. Undo is a revert of the change; no stored record changes form.
Review declined: .hooks/look_answer.py:210 a Design system `[align]` item with no quote is refused before code can disprove it on a centred text :: the brief fixes this order, so an align Fail needs its DESIGN.md quote like a radius or gap claim; the refusal names the quote to add or the item to drop, and nothing is locked.
Review declined: .hooks/look_records.py:439 an old align Fail whose line opens with a separate sentence keeps that sentence as a recheck :: the sentence is the reviewer's own text, not a code stamp, and the next reviewer judges it from the image; it cannot lock a dispute or add a code Fail.
Not checked: a real reviewer run on a real project; a real dispute reviewer run on an old record.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first for the new cases (see Baseline). After the last change: 427 tests in the look, record store and UI audit files passed, with six older expectations of the old align Fail updated; static gates (format, lint, complexity, annotations, types, dead code, semgrep) and the change rules were clean.
E2E: N/A — the proof is the real look code with a fake reviewer and fake measured records, no app journey changes.
Real service: N/A — no outside service is called.
Retro: Escaped bug, found on the base branch: code locked a true fact as a Fail. Named gate: the look tests. Red case: `tests/test_look_align_lock.py::test_the_next_look_run_does_not_carry_a_stored_align_code_fail` and `tests/test_look_align_lock.py::test_a_no_claim_align_design_fail_needs_a_quote_and_then_stands`.

Delivery target: Merge
Delivery: Pending — required remote proof.
