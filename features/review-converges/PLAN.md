# Make the independent review end in few rounds

Status: Complete

## Outcome + scope

The independent review (`challenge`) now asks its reviewer for every fault in one pass and for each kind of fault once, asks which parts of a change the outcome does not need, and tells the working session to fix the kind of fault and to add no machinery for a fix. Before, a review named two or three places per round, the working session fixed those places, each fix added code, and the next round found faults in the new code. One change in this session went through eleven rounds that way. The rules are taken from the review loop of the public project `kunchenguid/no-mistakes`, whose source describes the same spiral in two reviews (one of thirteen rounds, `review.go` lines 125 and 311, and one of ten, line 874) and holds the rules written against it; the wording here is Hard Eng's own, and one part is Hard Eng's own rule: the question that the command asks from the third round. Non-goals: who reviews, the host route, what a clean review proves, the merge check that reads findings, and the `look` review of screens. No rule is looser: a change still needs a clean review of its final commit, every finding still starts with its file:line, as does each further place or fault that a finding lists, and each of those lines is still fixed or declined with a written reason.

## Sources + coverage

Sources: the maintainer's request in session, after an eleven-round review of one change: "do we need to enforce in hard-eng so we don't go and do like a 1000 rounds", then "look online and check how kun chen did in his no-mistakes repo", then "yes do what he did then so ours is better". The repository `kunchenguid/no-mistakes` at commit `21e8997` (2026-11-30), read in these files: `AGENTS.md`, `internal/pipeline/steps/review.go` (the review prompt, the fix prompt, the comment above each and `fixRoundProvenanceClause`), `docs/src/content/docs/concepts/auto-fix.md` and the `review.max_fix_rounds` entry of `docs/src/content/docs/reference/repo-config.md`. Hard Eng's own review prompt and guide, read in full.
Reviewer: a second reader (Opus) read only the sources and this plan, with the change, and gave 27 points; each is answered. Repaired in the texts: a weight written before the file:line hid a finding from the merge check, so the prompt now asks for the file:line first, and a test proves that the merge check reads that form (points 18 to 21); a fault inside a part that is not needed, or inside a fix to cut back, is still given, on its own line that begins with its file:line (20, 23); the rule against over-removal is taken, "cannot tell whether the outcome needs a part, keep it and ask the user" (6); three more rules of that project are taken: trace the failing case and the normal path again after a fix, a test written in the same round as its fix is a claim, and a narrower form as a remedy (13, 14, 16); "only nice to have" is gone, because the old text already keeps optional points out (15, 22); "real" again means that real use can reach the fault (24). Repaired in this plan: the rounds that the source names, with their lines (7), how that project bounds its fix rounds (9), that the third-round question is Hard Eng's own (12), and that Hard Eng's working session decides where that project waits for a person (4, 5). Kept on purpose: each further place of a mistake starts its own line with its file:line, where that project keeps one anchor for a finding and lists the other places inside its text, because Hard Eng's merge check reads a file:line only at the start of a line (17); a rule to list every unchecked input field is not taken, because it is that project's answer to one class of fault and the rule for one mistake in several places covers it (3). A confirming pass by a second reader gave 8 points, each repaired: the two incidents and their lines, "prose", rule 4 and the third-round text here, and in the texts the line of its own for each listed fault, without which a decline of one bundled finding would have answered every fault inside it, and the step for a fault in a part that is needed.
Deliverables: None

- The reviewer reads the whole change, proves each finding by a sequence that real use can reach, and reports one mistake in several places once: In scope — The reviewer reads the whole change and reports one mistake in several places once
- The reviewer asks which parts the outcome does not need, with removal as the remedy: In scope — The reviewer asks which parts the outcome does not need
- A later review names what a fix left behind and can ask to cut a fix back: In scope — A re-review names what a fix left behind and can ask to cut a fix back
- The working session checks a finding first, fixes every place of the mistake and adds no machinery: In scope — Findings tell the working session to fix every place and add no machinery
- A weight on each finding: Proposal — two weights, `must fix` and `worth fixing`, written after the file:line so that the merge check still reads the finding, and both still need a fix or a `Review declined:` line, because Hard Eng has no person at the gate who could approve a finding as a follow-up, as that project has; yes — user, answer "yes do what he did then so ours is better" in session, 2026-12-01, to the list of rules that named the weight
- A limit on the number of rounds: Proposal — no hard limit. That project stops its own fix rounds at a count per run and then waits for a person (the count for review is 0 by default), sets no default limit on rounds that a person asks for, and lets a repository turn on a limit that parks a change and never approves it. Hard Eng has no person in the loop to wait for, so its own rule stands in: from the third round with findings the command prints a question to ask of each real finding, whether the intended outcome needs the part that holds the fault; yes — user, answer "yes do what he did then so ours is better" in session, 2026-12-01, to the summary that named its default as no limit
- Findings that wait for a person: Proposal — not taken; in that project a review finding waits for a person by default, and so do its findings about a part that is not needed and about a fix to cut back. Hard Eng's working session acts on a finding itself: it removes the part or asks the user, and when it cannot tell whether the outcome needs a part it keeps the part and asks the user; yes — user, answer "yes do what he did then so ours is better" in session, 2026-12-01

## Repository context

Owners:
- `.hooks/challenge.py` holds the review prompt (`PROMPT`), the text for a later round (`HISTORY`), and what the command prints after findings (`announce`). `.hooks/challenge_host.py` shows a finished review to the session that asked.
- `.agents/skills/code-review/references/challenge.md` is the guide for both sides of the review.

Same cause: the prompt asked for "concrete failures under realistic inputs" and nothing more about how to report. So a reviewer stopped after a few findings, named one place of a fault that sat in several, and never asked whether the faulty part was needed. The text after findings told the working session to fix realistic defects, and nothing about the kind of fault or about machinery. The guide already had one stop rule, for two rounds whose findings all fail verification; it does not cover findings that are real.

Decision: six rules, each in the prompt or in the text after findings, and all in the guide.
1. A finding needs a sequence of calls or inputs that real use can reach, through a caller in the code, a public interface or a documented use. A rare one counts. One that none of these reaches is the "contrived edge case" that the old text already told the reviewer to skip.
2. The reviewer reads the whole change and lists every fault it can prove, not only the first. Each finding starts with its file:line, then its weight.
3. One mistake in several places that one kind of fix closes is one finding, with every place on its own line that begins with its file:line. Faults that need different fixes are separate findings.
4. A part that the change adds and the outcome does not need is its own finding, even when it works, and its remedy is removal, or a narrower form when the outcome needs some of it. A fault inside such a part is still given, with the removal as the remedy.
5. A later review says of a fault in fixed code whether the fix caused it, missed this place or moved it here, and lists every place that remains. On a later round the reviewer lists every fault of its focus, which is the whole change when the last review was cut for size; one more place of an earlier mistake is new evidence and counts in an older line too, as does a fault in code that an earlier fix added. A test written in the same round as its fix is a claim. Faults in code that a fix added beyond its finding give one finding that lists each fault on its own line: cut that fix back.
6. The working session checks a finding first, fixes every place of the mistake in one round, each place or once in the code they share, and fixes a fault in a needed part with the smallest correct change: a check in the faulty code and a test are fine, and a new mode, option, fallback or stored state is not. When the smallest correct fix would need one of those, or the part is not needed, it removes the part that holds the fault or asks the user; when it cannot tell, it keeps the part and asks. After a fix it traces the failing case and the normal path again and removes what the fix left unused.
The text after findings goes to the working session only: the local command prints it, and the host route prints it when it shows a finished review to the session that asked, never at the hand-in of the reviewing session. Hard Eng's own: from the third round with findings the command prints one question, to be asked of each real finding. It counts the reviews of the branch that ended with findings; it does not know which findings are open, and it stops nothing.
Single source: the prompt texts in `.hooks/challenge.py`; the guide says the same in its own form.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Explicit: the maintainer asked for it in session with the words under Sources.

## Acceptance + steps

- [x] The reviewer reads the whole change and reports one mistake in several places once → `tests/test_challenge_rules.py::test_the_reviewer_reads_the_whole_change_and_reports_one_mistake_in_several_places_once`
- [x] The reviewer asks which parts the outcome does not need → `tests/test_challenge_rules.py::test_the_reviewer_asks_which_parts_the_outcome_does_not_need`
- [x] A re-review names what a fix left behind and can ask to cut a fix back → `tests/test_challenge_rules.py::test_a_re_review_names_what_a_fix_left_behind_and_can_ask_to_cut_a_fix_back`
- [x] Findings tell the working session to fix every place and add no machinery → `tests/test_challenge_rules.py::test_findings_tell_the_working_session_to_fix_every_place_and_add_no_machinery`
- [x] The reviewing session gets no fix rules and the working session does → `tests/test_challenge_rules.py::test_the_reviewing_session_gets_no_fix_rules_and_the_working_session_does`
- [x] Each place of a weighted finding needs its own answer before ship → `tests/test_challenge_rules.py::test_each_place_of_a_weighted_finding_needs_its_own_answer_before_ship`
- [x] The third round with findings asks whether the part is needed → `tests/test_challenge_rules.py::test_the_third_round_with_findings_asks_whether_the_part_is_needed`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`0b69f8021`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session, tests first.

## Risks + recovery

- The rules are words to a reviewer and to a working session. A test can prove that the words are sent and printed, and not that an agent obeys them. The proof of the effect is the number of rounds that later changes need, which this change cannot show.
- A longer prompt can crowd out other parts of it. The rules add about 1,240 characters to the first prompt and about 930 more on a later round, to a prompt that also carries up to 24,000 bytes of earlier reviews.
- "The outcome does not need this part" is a judgement. A reviewer can name a part that the plan does need; the working session then declines the finding with the line of the plan that needs it. A working session can also remove a part that is needed; the rule to keep a part and ask the user when it cannot tell is the guard, and the next review sees the removal.
- A finding that lists every place of a mistake is longer, and each earlier review is cut at 8,000 bytes on the next round, so the last places of a very long finding can be missing from that block. The reviewer still checks the source again.
- The merge check passes a review with findings when no finding line starts with a file:line and the plan holds any `Review declined:` line. That is the base branch's tested rule for a review that names no place, and this change does not touch it. A weight written before the file:line would have put located findings under that rule, so the prompt asks for the file:line first and a test holds the form.
- The question from the third round is advice. It stops no round. A session that ignores it can still go on.

Recovery: revert the commit on `develop`.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: the five first tests failed on the code before (5 of 5), and the case for a review that the host route shows failed again with its one line taken out. After the change the seven tests pass, and the test files of `challenge` and of the merge check for findings pass with them, 116 of 116. Review round 1 gave five findings in the new form (the place first, then the weight, each further place on its own line), and all five were taken in one round: the text for the working session was also printed to a reviewing host session at hand-in, so it now goes only to the working session (1 test, failed first); the tests read the printed step and never took it, so one test now takes a weighted finding with three places through the merge check and the decline line (new); the later-round text said "not of the whole change" also when the focus is the whole change, so those words are gone; "real" left out a broken project rule; and the third-round test now has a clean round before the findings, so a count of all rounds would fail it. Review round 2 gave one finding, a place that round 1 left: a test that read the pattern of the merge check and not the merge check. It is removed; its two lines about the prompt moved to the prompt test, and the test that takes a weighted finding through the merge check is the proof of that form. Writing Great Skills Reader check: a reader (Opus) that did not write the texts played a first reviewer, a later reviewer and a working session, and quoted each sentence it stumbled on; each is reworded. "Only concrete failures" against a part that works: the part that is not needed is named as the one finding that needs no failure. "Contrived" against "rare": the new sentence says what a contrived case is. "Rule" and "kind of fault": now "one mistake in several places that one kind of fix closes". "Name the removal, and no repair": now "still give the fault and its trigger". "Left this place": now "missed this place". "Report no further repairs": now "list each fault with its file:line". "That part" in the fix text: now "the part that holds the fault", with "remove" for "cut back". The third-round question had no step for a part that is needed: "Yes: fix the fault as usual". The decline line in the fix text and in the guide now has the form that the merge check asks for, and its third reason. "The outcome of the plan" and "the intended use" are now "the intended outcome" everywhere. The guide's "this" now names the question. A second, fresh reader then gave 8 points, each reworded: "a finding needs a sequence" is now "a fault in behaviour needs", so a part that is not needed and a broken project rule are not dropped as contrived; a part that is not needed has its weight; a later round lists the faults of its focus; "add no new part" could forbid a plain check, and now names what is fine and what is not; "that part" is "the part that holds the fault"; "real" covers a part that is not needed; a decline names every file:line of its finding; the third-round question is asked of each real finding.
E2E: N/A — no interactive journey; the tests run the command with a stand-in for the reviewer program and read the prompt that it got.
Real service: N/A — the change calls no outside service; it changes words that the command sends to a local reviewer program and prints.
Retro: I fixed each finding of a long review at the place it named, and each fix gave the next round new code to attack. The cure was known and written down by someone who had been through it. For a loop that does not end: look for the kind of fault and for the part that is not needed before the next fix, and look for who has solved it before building a limit.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, `challenge`, PR to `develop`, CI, then a release to `main`.
