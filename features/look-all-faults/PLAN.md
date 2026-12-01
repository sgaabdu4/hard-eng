# Report every fault of a rule in one design review, and lose no line

Status: Complete

## Outcome + scope

`look` asks the reviewer for every fault of every rule that the images show, in one reply. Before, the prompt asked for one Fail line per failing rule and never said that a rule can have several faults. When a reviewer wrote two lines for one rule, the reader kept only the last one, with no message, so a fault that the reviewer had named came back only in a later run. The lost line is proved with a real answer; that the old wording alone made a reviewer hold a fault back is not proved, see the real runs below. Now no line is lost: two Fail lines of one rule join into one Fail line that holds every item and every fix, and lines of one rule with different verdicts make the run `not done` with a message that names the rule. Non-goals: the rules, their kinds and the answer form for a rule with one line.

## Sources + coverage

Sources: a report from an installed project, read in full: the design review reported one fault of a rule in each run, over four runs for one form field. The code of `judge`, read in full.
Reviewer: N/A — one source
Deliverables: None

- A rule with two Fail lines keeps every item and every fix: In scope — Two Fail lines of one rule keep every item and every fix
- Lines of one rule with different verdicts stop the run and name the rule: In scope — Lines of one rule with different verdicts are not done and name the rule
- Joining lines lets no unkeyed measured item through: In scope — An unkeyed measured item in any Fail line of a rule is refused
- The prompt asks for every fault in one reply: In scope — The prompt asks for every fault of every rule in one reply
- Joining lines makes no source check weaker: In scope — A quote in one Fail line is no source for the items of another
- Joining lines makes no check stricter than for one line: In scope — Each Fail line of a rule is read on its own before the lines join
- The reason of one line is never shown as the reason of another: In scope — The opening words of each Fail line stay with its own items
- A note is filled only from its own line: In scope — A note takes no claim from another Fail line of its rule
- A line keeps its reason when its first item leaves: In scope — The opening words of a Fail line stay when its first item leaves
- The join drops no line that has no item: In scope — A Fail line with no item cannot join another line of its rule

## Repository context

Owners:
- `.hooks/look.py` (`PROMPT`) holds the words that the reviewer reads.
- `.hooks/look_answer.py` (`judge`) reads the answer into one line for each rule that the reviewer decides. Every later reader takes that one line: the form checks, the item and key checks, the claim of each item, the code decisions, the record and the dispute.

Same cause: `judge` built a map from rule name to line, so a second line of one rule took the place of the first. The prompt asked for "one Fail line that names every frame and element that shows the fault", in the singular, so a reviewer had no word that a second fault of the same rule belongs in the same reply. Searched for other prompts that ask for rule lines: the critique prompt asks for a score, tells and three changes, and the dispute prompt asks for three lines about one item. Neither asks for rule lines, so neither changes.

Decision: the lines join in `judge`, not in `answer_lines`, because only `judge` knows which rules the reviewer decides, and the stored record holds the line that `judge` returns. Every Fail line is first read and checked on its own, exactly as the line of a rule with one line: its images, the claim of each item, its fix, a frame of the run, its keys and, for a Design system line, its source. Then the lines of a rule join: every item in order, joined with `;`, then one `Fix:` part with each fix. The joined line has no opening words. Each item ends with the opening words of its own line in round brackets, because every later reader takes the opening words of a line as the reason for all its items: the code decisions, the recheck list and the dispute. Opening words of two lines before all items would show the reason of one fault as the reason of another. The round brackets keep those words from reading as the claim that opens a note. The line of a rule with one line is stored as before. Lines of one rule that all pass, or that all say the rule does not apply, join their texts.
Single source: the join lives only in `judge`, and every later reader takes the one line that it returns. Every line goes through the same checks (`rule_refusal`) before the join, so the join has no check of its own. `with_opening` in `look_answer.py` puts the opening words of a line back for the three readers that take a part out: the code decisions, the held-frame filter and the dispute.

Escaped bug: the independent review of this change showed a fault that `origin/develop` already has. A Fail line lost its opening words, and with them often its DESIGN.md source, when code decided its first item or when the frame of its first item was held back. The gate that should have caught it is the unit tests of `decide_line` and `_without_held`: none had a line with opening words whose first item leaves. The new case failed first on that code, and the repair is its own commit.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer asked in session for the faults that this report shows to be fixed.

## Acceptance + steps

- [x] Two Fail lines of one rule keep every item and every fix → `tests/test_look_answer.py::test_two_fail_lines_of_one_rule_keep_every_item_and_every_fix`
- [x] Lines of one rule with different verdicts are not done and name the rule → `tests/test_look_answer.py::test_lines_of_one_rule_with_different_verdicts_are_not_done_and_name_the_rule`
- [x] An unkeyed measured item in any Fail line of a rule is refused → `tests/test_look_answer.py::test_an_unkeyed_measured_item_in_any_fail_line_of_a_rule_is_refused`
- [x] The prompt asks for every fault of every rule in one reply → `tests/test_look_answer.py::test_the_prompt_asks_for_every_fault_of_every_rule_in_one_reply`
- [x] A quote in one Fail line is no source for the items of another → `tests/test_look_cite.py::test_a_quote_in_one_fail_line_is_no_source_for_the_items_of_another`
- [x] Each Fail line of a rule is read on its own before the lines join → `tests/test_look_cite.py::test_each_fail_line_of_a_rule_is_read_on_its_own_before_the_lines_join`
- [x] The opening words of each Fail line stay with its own items → `tests/test_look_cite.py::test_the_opening_words_of_each_fail_line_stay_with_its_own_items`
- [x] A note takes no claim from another Fail line of its rule → `tests/test_look_answer.py::test_a_note_takes_no_claim_from_another_fail_line_of_its_rule`
- [x] The opening words of a Fail line stay when its first item leaves → `tests/test_look_cite.py::test_the_opening_words_of_a_fail_line_stay_when_its_first_item_leaves`
- [x] A Fail line with no item cannot join another line of its rule → `tests/test_look_answer.py::test_a_fail_line_with_no_item_cannot_join_another_line_of_its_rule`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`40a867354`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session, test first.

## Risks + recovery

- A reviewer that writes a Pass line and a Fail line for one rule now gets `not done` where it got a result before. The result before could be clean while a Fail was in the answer, so the new refusal is the safe side.
- In a joined line each item repeats the opening words of its own line, so a line with many items and long opening words grows. This holds only for a rule with several Fail lines.
- A `same` note on the first item of a second line has no part before it in its own line, so the run is `not done` and names the item. It takes no claim from another line.
- The count note of each line of a counted rule stays in the Fix part of the joined line, one for each line.
- A Fail line that names its frame only in its fix has no item to join. When its rule has a second Fail line, the run is `not done` and names the line. Alone, such a line reads as before, and no image of its run carries to a later head.
- The prompt is longer by five sentences. A reviewer can still miss a fault; the rule that every run on the same images must find the same set stays.

Recovery: revert the commit on `develop`.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: the four tests failed before the change. The independent review of the first form (`e1b0d3a2d`) gave three findings, all real and all taken: a line with a `same` note or an empty note was refused only because its rule had a second line; the opening words of every line stood before all items, so the code decisions and the held-frame filter dropped them and the dispute showed the reason of one line for the items of another; and an empty note took the claim of another line. Three new tests failed first for these (`lookall-red-r1.log`), and one more for the fault that `origin/develop` already has (`lookall-red-opening.log`). The second review (`b5d73ab99`) found the three repaired and gave one more finding, taken: a Fail line with no item before its fix was dropped from the joined line without a message, and then an image that it failed could carry to a later head as passed. Its test failed first in both orders (`lookall-red-r2.log`). A fifth came from my own read of the first form of the join: a quote in the opening words of one Fail line counted as the source for the items of another line of the rule; its test failed first with `findings`, and each line now cites its own source before the join. The second Fail line took the place of the first, a Fail next to a Pass gave `findings` or `clean`, an unkeyed measured item in the first of two lines was never checked, and the prompt had no word about several faults. After the change they pass, and the 22 look test files except the browser one pass, 420 of 420. An answer with one line for each rule reads as before: `test_look_reads_each_rule_line_form_and_refuses_a_line_with_no_verdict` and the saved real answers in `test_a_real_reviewer_answer_shape_is_read_as_its_file_name_says` still pass, and none of those answers repeats a rule.
E2E: N/A — no interactive journey; the tests call the real `judge` and the real `look` run with a stand-in reviewer.
Real service: Passed — Antigravity CLI 1.5.21: two small local pages, each captured with `browser capture` at 390, 768 and 1280 px, each reviewed three times with the prompt of `origin/develop` and three times with the new prompt. The script called `run_reviewer` with the prompt of `prompt_for` and the measured records of the capture, not the whole `look` run. Codex refused first with a usage limit, so the next reviewer of the `look` order ran. Page A shows two Messages faults, a blaming banner and a raw error code: all 6 runs named both in one line. Page B shows three Mistake-proof faults on one form, a filled Clear form button beside the main button, a free-text date field and a date that is not prefilled though the page shows the next free slot; reviewers also named a fourth, a time that is not prefilled. Old prompt: 2 runs named all 4 as items, 1 named 3 and put the time only in its fix. New prompt: 3 runs named all 4. One new run wrote two Mistake-proof lines, the date and time in the first and Clear form in the second. The new `judge` kept both in one line, with both fixes. The `judge` of `origin/develop` read the same answer as `findings` with only the Clear form item; the date and time fault was lost with no message. That check passed every image as opened and gave no keys. On these pages the old prompt already found most faults, so the runs do not show that the new prompt finds more; they show that a real reviewer writes a second line for one rule and that the old reader lost it.
Retro: A reader that keys lines by rule name hid a second line, because every test answer had one line for each rule. A test of a model's answer should include the forms that a real model writes when the prompt allows more than one.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, local `challenge`, PR to `develop`, CI, then a release to `main` with the next change.
