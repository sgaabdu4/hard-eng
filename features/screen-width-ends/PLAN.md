# The capture also measures the ends of the screen range (#1764 part 1)

Status: Complete

## Outcome + scope

`browser capture` also measures a page at 320 px and at 3840 px, with no picture, and reports a fault that the nearest captured width does not show. Non-goals: a slow-link pass, slower tiers at night, a second browser engine, a rule for one narrow column on a very wide screen, a page with a `click` step, a new option, a new dependency and any change of the three captured widths.
Journeys: N/A — no person uses a screen or a message here; an agent reads the findings of `browser capture`.

## Sources + coverage

Sources: issue #1764, read in full; the coordinator's ruling on #1764 of 23 Dec 2026, read in full.
Reviewer: One second reader read only the issue, the ruling and this plan. It found: no row for the gate constraint, for the duties of the ruling and for the note on the rebuild; two rows that did not say what they leave out; no place for the measured time; one test line that did not promise each kind of fault; a wrong count of the kinds in the issue; and a limit that spoke against suggestion 5. Repaired: the rows and lines below, and a test page for a cut control.
Deliverables: None

- Issue, suggestion 1, "Add the smallest phone width and a 4K-class width as measure-only passes on changed pages: no picture, no model look.", for a page with no `click` step, as the other added states of a capture: In scope — a fault that only 320 px or 3840 px shows is a finding, and the capture keeps three pictures
- Issue, suggestion 1, "sideways scroll, clipped text, a tap target that is too small, a line that is too long", where clipped text means text cut off by a control, a box, a menu or the page frame, as in the captured widths: In scope — sideways scroll, a cut control and a small tap target at 320 px and a long line at 3840 px are each a finding
- Issue, suggestion 1, "a layout that stays at one narrow column on a very wide screen": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "yes to (a), (b), (c) and (d) for this pull request" (a centred column is normal design, so a machine cannot tell it from a fault)
- Issue, suggestion 1, "Use the page that is already open (resize, no second load) where the result is the same.": Proposal — the page opens again, because the captured page holds boxes of a fixed size in place of its frames, so a resize there measures another page; yes — user, the handover of 23 Dec 2026: "Decide design questions yourself."
- Issue, suggestion 2, the slow-link pass: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "Leave them as the open rest of #1764"
- Issue, suggestion 3, the 2G and 3G tiers in the nightly run: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "Leave them as the open rest of #1764"
- Issue, suggestions 3 and 4, the Safari engine, "A WebKit run in the nightly workflow needs a stated exception there, or it stays out.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "yes to (a), (b), (c) and (d) for this pull request" (#915 sets one browser, and the browser tool drives Safari only on a Mac)
- Issue, suggestion 5, "no finding until the page changes": In scope — an old fault at an end of the range is not new
- Issue, constraint, "The pull request gate must not get slower." and "the slow passes do not run in the pull request gate": In scope — No hook count rises, and no gate takes a capture
- Issue, constraint, "Each new pass states its measured time on a real page before it lands": In scope — The added time of one capture is measured on real pages and stands in the Evidence line
- Issue, last line, "The rebuild takes the same three ranges into its UI lane.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "yes to (a), (b), (c) and (d) for this pull request" (other work, in the rebuild)
- Coordinator ruling, 23 Dec 2026, "with Refs #1764", "do not open a follow-up issue" and "State in the pull request what is not covered yet: late images, fonts and styles.": In scope — The request text says `Refs #1764` and names what is not covered yet
- Coordinator ruling, 23 Dec 2026, "plan that rest as a second small branch on top": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "When part 1 is saved and the real-screen run is done"
- Coordinator ruling, 23 Dec 2026, "Say in the final text on the issue that Safari is left out because of #915.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "Leave them as the open rest of #1764" (the final text comes when the issue closes)

## Repository context

Owners: `state_pages` and `add_states` in `.hooks/ui_load_frames.py` open the page in each state after the loaded capture and put the findings into the record of the width; `compare_findings` in `.hooks/ui_regress.py` compares records by rule, place and `state`.
Same cause: N/A — a new measure, not a bug fix.
Single source: the captured widths stay in `WIDTHS` of `.hooks/browser.py`. `END_WIDTHS` in `.hooks/ui_load_frames.py` is the one owner of the two ends. Searched `.hooks/`, `.agents/skills/` and `tests/` for `320` and `3840`: no other copy that sets a measured width.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "Decide design questions yourself. Ask the owner only for a secret, a payment, an approval of a step that is hard to undo, or a product choice." (the owner's handover of 23 Dec 2026).

- Decision: a finding of an end carries `state: 320 px` or `state: 3840 px` in the record of the nearest captured width, so the comparison with the base needs no change.
- Decision: a fault that the captured width shows by the same rule at the same place is not reported again, whatever its size.
- Decision: seven rules report at the ends: `overflow`, `clipped-control`, `clipped-chrome`, `clipped-box`, `clipped-menu`, `tap-size` and `long-line`. They are the four kinds of fault of the issue that a machine can decide.
- Decision: a page that opens elsewhere at an end, or never reaches its `wait` step there, is named in `states_not_reached` and is not judged.

## Acceptance + steps

- [x] Logic: a fault that only 320 px or 3840 px shows is a finding, and the capture keeps three pictures → `tests/test_ui_width_ends_browser.py::test_a_fault_that_only_an_end_of_the_range_shows_is_a_finding`
- [x] Logic: sideways scroll, a cut control and a small tap target at 320 px and a long line at 3840 px are each a finding → `tests/test_ui_width_ends_browser.py::test_a_fault_that_only_an_end_of_the_range_shows_is_a_finding`
- [x] Logic: a page that opens elsewhere at an end is named and not judged → `tests/test_ui_width_ends_browser.py::test_an_end_that_leaves_the_page_is_named_and_not_judged`
- [x] Logic: a page with a `wait` step is judged at the ends after that part shows → `tests/test_ui_width_ends_browser.py::test_a_page_that_waits_for_a_part_is_judged_at_the_ends_after_the_part`
- [x] Logic: an old fault at an end of the range is not new → `tests/test_ui_width_ends_browser.py::test_an_old_fault_at_an_end_is_not_new_to_the_comparison`
- [x] Logic: two old tests state the added step: the map of states not reached also names `320 px`, and a capture measures one more time → `tests/test_ui_loading_browser.py::test_a_state_page_that_moves_while_it_is_measured_is_not_reached` and `tests/test_ui_loading_browser.py::test_held_open_does_not_tap_or_run_extra_fold_eval`
- [x] The added time of one capture is measured on real pages and stands in the Evidence line → N/A — a measured time on real pages is not a repeatable test
- [x] No hook count rises, and no gate takes a capture → N/A — `hook_work.py` prints it
- [x] The request text says `Refs #1764` and names what is not covered yet → N/A — text
- [x] The guide text names both widths, the rules and how to see such a fault → N/A — text; the Reader compares it
- [x] Logic: an agent case reads the changed rule text and leaves the answer to the judge (`capture-width-ends`) → `tests/test_agent_doc_cases.py::test_a_look_rule_answer_that_read_its_rule_is_left_to_the_judge`

## Baseline + execution

Result: Passed
Evidence: On the starting commit (`80d955e9e`, batch 38 on a local rehearsal of the join): `check --static` and `--quick` passed, and the rest shard passed except `source-freshness`, which gets HTTP 403 on this machine because it reads other GitHub repositories.
Execution: One builder. Order: this plan, the failing tests, the change, the guide text, the record of the results. A fresh reader compares the guide text. The code review runs through `challenge`.

## Risks + recovery

- Limit: a fault that is worse at an end but already reported at the captured width at the same place gives no second finding.
- Limit: a page with a `click` step is not measured at the ends.
- Limit: a base record from an older Hard Eng holds no ends, so on a changed page an old fault there counts as new until the base is captured with this version. An unchanged page needs no capture and gets no finding.
- Limit: only four kinds of fault are judged at the ends. Text that is cut off with no box or control around it is not.
- Not covered yet, open in #1764: late images, fonts and styles on a slow link.
- Recovery: revert the change commit; the records then hold no finding of an end.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: Before the change, 5 of the 7 tests of `tests/test_ui_width_ends_browser.py` that existed then failed; after it, all 9 pass, and the 55 tests of the three touched browser test files that ran together pass. `check --static` and `--quick`: each gate passes. Two old test files then had to follow the change: `tests/test_browser_signin.py` counts 23 page opens instead of 21, and a page of `tests/test_ui_frames_browser.py` was itself too wide for 320 px, a true finding, so the page got a fluid width. The rest shard: each gate passes except `source-freshness`, which gets HTTP 403 on this machine. `hook_work.py`: for stop, pre-push, session, guard and guard-sibling the counts are not higher than on the base, and the CPU difference is inside the control band.
Real pages: 22 screens of three web projects with made-up data, each captured once with this change: 6 findings at the ends (one cut select and one link 43 px wide at 320 px, four lines of about 100 characters at 3840 px), each checked by hand and true; no other finding differs from the capture without this change. `states_not_reached` named no end.
Time of one capture before and after, one page at a time: 14.9 s and 18.6 s, 11.9 s and 13.8 s, 16.4 s and 19.6 s; on one very heavy page 137.4 s and 159.4 s.
Reader: a fresh reader compared the guide text and named three unclear sentences and one missing fact (an end can stand in `states_not_reached`); each is reworded or added.
Agent case: a fresh Claude agent read a finding at 320 px right from the guide alone. Codex is not tested: the owner chose the Claude test only for changed rule text.
Not checked: the review through `challenge`.
E2E: N/A — no user journey changes; the tests drive a real browser on local pages.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Judged case, 24 Dec 2026, on a machine with a signed-in Claude, with `--judge --judge-agent claude`: `PASS     capture-width-ends #1    agent and judge are both claude`. Codex case: not run. The owner decided on 24 Dec 2026: 'No, test with Claude only'.
Retro: the duplicate gate refused the first shape of the change, because the new function took the same four parameters as its caller → it now measures one end and the caller keeps the loop. The rule file gate refused a line over 600 characters → the line is split. No escaped bug.

Delivery target: Merge
Delivery: Pending — required remote proof.
