# Judge one dispute for each element, on its premise

Status: Complete

## Outcome + scope

`look --dispute` now judges every Fail item of the same element in one call. The group is the named item plus each judged item with the same element key under the same rules, in any image of the head's record. The reviewer gets every image and every item of the group, each under its rule name and the reason that opens its Fail line, states the premise the Fails rest on, and judges that premise against the cited lines, the measured facts and the images. One verdict applies to the whole group. A symptom alone ("wraps", "looks off") is not a premise. When no item states a premise, the prompt asks for `stands`, so no rule is lowered. Accepted exception: a reviewer can take the premise from the cited text (1 of 5 live runs did), and the answer is then judged as any other, so it needs a cited line, or the measured fact, that contradicts the claim that the premise is broken: it may show that the premise does not apply, or that the element meets it. A `disproved` answer that names no premise, or an omitted `Premise:` line, is refused. Items that code decided (` — code:`) stay refused when named and never join a group. A head allows one dispute for each element and rule: a second dispute that names an item of a decided group is judged only under the rules that no dispute has decided, and is refused when each rule was decided. Non-goals: a change to which Fails `look` gives, a lowered rule, and a change to the cite checks.

## Sources + coverage

Sources: the maintainer's brief of 2026-11-29, read in full. It carries the replay counts of the fault (the same prompt bytes, 5 runs each, same cites). The fault: the same false item stood or fell with the reviewer's own words for each width. The item that stated the DESIGN.md premise was disproved 5 of 5 at two widths. The item that stated only the symptom was disproved 1 of 5 at one width and 4 of 5 at another. A third item, "still wraps at desktop width", was disproved 0 of 5. One element therefore got split verdicts, and a project paid one dispute for each width.
Reviewer: N/A — one source, one fault with a stated fix and stated near misses.
Deliverables: None

- One call clears every width when disproved: In scope — One dispute clears the same element at every width
- One call keeps every width when it stands: In scope — One dispute leaves the same element at every width when it stands
- The prompt shows every frame and asks for the premise: In scope — The prompt holds every frame and asks for the premise
- A disproved answer without a premise is refused: In scope — A disproved answer that names no premise changes nothing
- Other elements and other rules are not judged: In scope — Another element and the same element under another rule stay
- A second dispute of the element is refused: In scope — A second dispute of the same element at the same head is refused
- Code-decided items stay refused and stay: In scope — A code-decided item is refused when named and stays when its element is disproved

## Repository context

Owners: `.hooks/look_dispute.py` owns the dispute: `locate` (the group), `PROMPT`, `ask`, `decided` and `already_decided`. `.hooks/look.py` owns the findings note; one sentence is added.
Same cause: The dispute judged one item, whose wording the reviewer chose for each frame. The element is the same across frames, so it is the unit of the dispute. The element key and the rule label already exist in the stored line; the group needs no new field except `items` in the dispute entry.
Single source: `locate` is the only place that builds a group, and `already_decided` reads the stored `items`. The `item` field stays for the named item.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator merges through ship; the builder does not ship or merge.
Decision: the old prompt said to answer `stands` when unsure. That sentence is dropped. `disproved` needs a cited line or the measured fact that contradicts the claim that the premise is broken (it may show that the premise does not apply, or that the element meets it), and the code already refuses a `disproved` answer that relies on a line outside the cites. `stands` stays for a claim that no cite or measured fact contradicts and for items that state no premise.
Decision: a reviewer that finds a premise only in the cited text can still answer `disproved`. The code cannot tell where a premise came from, and the cite and line checks decide the answer. The `stands` rule for items with no premise is a prompt rule, not a code check.
Decision: items of one element can rest on different premises. The prompt says to judge each premise and to answer `disproved` only when the cites or the measured fact contradict the claim of every premise, so a true Fail whose claim holds is never cleared with a false one.
Decision: the `Premise:` line is asked first so the reviewer decides the premise before the verdict. A `disproved` answer with no `Premise:` line, or with `none`, is refused (bullets, bold and backticks are ignored). A `stands` answer needs no premise line.
Decision: measured facts are shown for each image that has any; none in all of them is a refusal, as before.

## Acceptance + steps

- [x] One dispute clears the same element at every width → `tests/test_look_dispute.py::test_one_dispute_clears_the_same_element_at_every_width_when_it_is_disproved`
- [x] One dispute leaves the same element at every width when it stands → `tests/test_look_dispute.py::test_one_dispute_leaves_the_same_element_at_every_width_when_it_stands`
- [x] The prompt holds every frame and asks for the premise → `tests/test_look_dispute.py::test_the_dispute_prompt_holds_every_frame_and_asks_for_the_premise`, `tests/test_look_dispute.py::test_the_dispute_prompt_of_one_item_holds_only_the_item_the_image_and_the_cited_bytes`, `tests/test_look_dispute.py::test_the_dispute_prompt_names_each_rule_and_the_reason_that_opens_its_line`
- [x] A disproved answer that names no premise changes nothing → `tests/test_look_dispute.py::test_a_disproved_answer_with_no_premise_changes_nothing`
- [x] Another element and the same element under another rule stay → `tests/test_look_dispute.py::test_a_dispute_judges_each_frame_that_the_item_names_and_no_other_element`, `tests/test_look_part_claims.py::test_a_dispute_clears_the_same_element_in_every_image_and_no_other_element`
- [x] A second dispute of the same element at the same head is refused → `tests/test_look_dispute.py::test_a_second_dispute_of_the_same_element_at_the_same_head_is_refused`, `tests/test_look_dispute.py::test_a_dispute_of_one_rule_leaves_another_rule_open_to_its_own_dispute`
- [x] A code-decided item is refused when named and stays when its element is disproved → `tests/test_look_dispute.py::test_a_dispute_on_a_code_item_or_an_owner_line_is_refused`, `tests/test_look_dispute.py::test_a_code_decided_item_of_the_same_element_stays_when_the_others_are_disproved`, `tests/test_look_align_lock.py::test_size_tap_and_far_stay_decided_by_code_and_refused_by_the_dispute`

## Baseline + execution

Result: Passed
Evidence: On the unchanged code, the existing look tests passed. Of the 7 new cases, 6 failed for the stated reason (one item cleared, no `items` field, one image in the prompt, no premise check, a second sibling dispute allowed). The code-decided sibling case passed, as a guard of behaviour that already held. The log is kept in the builder's scratch folder.
Execution: One builder, test first. The tests went in the first commit; the code followed. One old test said a dispute clears no other image of the same element; it now says the opposite, on purpose.

## Risks + recovery

A group can judge a sibling that the maintainer did not name. This is the intent: the siblings are the same element under the same rule, and the reviewer sees all of their text and images. Elements with an empty key group nothing, and an item that names the element in other words is a separate element, so it keeps its own dispute. A verdict that a group stands is one dispute for the head, so a project that wants to dispute one sibling alone must fix the screen or wait for the next head. Undo is a revert of the change; the stored record keeps `item` and gains `items`, and a record without `items` is still read.
Review declined: .hooks/look_dispute.py:verdict_of accepts a premise that the reviewer takes from the cited text when the items state none :: whether an item states a premise is the reviewer's reading of free text, which code cannot check without parsing the words; the cite and line checks still decide a `disproved` answer, and an answer with no premise is refused.
Review declined: .hooks/look_dispute.py:items_text shows the reason that opens a Fail line, which can also speak of other elements of that line :: the reason is one sentence for the whole line, so it cannot be split by element without parsing it; the prompt asks to judge each premise and to answer `stands` unless every one is contradicted, which errs toward keeping a Fail, never toward clearing a true one.
Not checked: a reviewer on Codex; a replay on a project record made by `look` itself (the replay record was built by hand with the same fields).

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first (see Baseline). After the last code change the focused look files (dispute, facts, cite, align lock, part claims, findings cover) passed, and the static gates (format, lint, complexity, annotations, types, dead code, duplicates, declarations) were clean.
E2E: N/A — the proof is the real look code with a fake reviewer; the real reviewer runs are reported in the pull request.
Real service: Passed — the Claude reviewer CLI through the real `look --dispute` command on a three-image record, 5 runs on the final code: all 5 disproved the whole element (3 items), each citing the DESIGN.md line; a record of two items that word the fault as a symptom but quote the DESIGN.md rule (so they do state a premise) also gave 5 of 5 `disproved`. Two items cut to the bare symptom (no rule quoted, cites still given) gave 4 of 5 `stands` with `Premise: none`; the fifth run took the premise from the cited DESIGN.md line and answered `disproved`, which the code accepts because the cite supports it. Earlier wordings measured worse: a first prompt gave 3 of 5, because it asked whether the premise holds, which reviewers read as whether the rule exists; the final wording asks whether a cite contradicts the claim that the premise is broken. A rule name above the items, with no reason, gave 8 of 15 against 14 of 15 for the plain list on the same cases, so the rule name and the opening reason are shown only when there are several rules or a reason. The live reply had the same fields as the scripted reviewer: a `Premise:` line, a `DISPUTE:` line and a `Relies on:` line, each read by the code, and every run opened all three images, since a run that did not would have been refused, and every run returned a session id, as the scripted reviewer does (checked on the stored session hash of each run).
Retro: Escaped bug on the base branch, one element got split dispute verdicts and one dispute for each width → `tests/test_look_dispute.py::test_one_dispute_clears_the_same_element_at_every_width_when_it_is_disproved`, the dispute of `look`, red before this change.

Delivery target: Merge
Delivery: Pending — required remote proof.
