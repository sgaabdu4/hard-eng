# The capture finds content that moves when images and fonts arrive late (#1764 part 2)

Status: Complete

## Outcome + scope

`browser capture` finds a page whose content moves when its images or its web fonts arrive late, as on a slow link, with no added page load and no proxy. Non-goals: the 2G and 3G tiers at night, a second browser engine, late stylesheets, slow scripts, a page with a `click` step, a new option and a new dependency.
Journeys: N/A — no person uses a screen or a message here; an agent reads the findings of `browser capture`.

## Sources + coverage

Sources: issue #1764, read in full; the coordinator's two rulings on #1764 of 23 Dec 2026, read in full.
Reviewer: One second reader read only the issue, the two rulings and this plan. It found: no row for late styles, for the text of the pull request, for the open issue, for the final text on the issue, for the order of the work, for the narrow column and for "before it lands"; a wrong quote for the rebuild; a test for an old late image but none for an old late font; no limit for "too slow"; no word on whether the next page open is new; and a blank screen from late styles that this plan does not rule out. Repaired: the rows and lines below. Kept: `Handoff: Approval` is the plan format's word for a ready plan, and nobody waits for it.
Deliverables: None

- Issue, suggestion 2, "One pass at a slow profile on changed pages shows a blank screen or a jump that the fast link hides.", the jump: In scope — an image that keeps no space for itself is a finding, and one that keeps its space is not
- Issue, suggestion 2, the blank screen: Proposal — no new check, because a capture already blocks every script and then holds every data request, which is slower than any link for scripts and data, and reports a blank page as `blank-before-code` or `blank-state` (a blank screen from a late stylesheet is not covered); yes — user, the handover of 23 Dec 2026: "Decide design questions yourself."
- Issue, suggestion 2, "at a slow profile": Proposal — the page plays the late arrival itself in place of a timed slow link, so the result does not change with the speed of the machine; yes — user, the handover of 23 Dec 2026: "Decide design questions yourself."
- Issue, suggestion 2, "Measure its time first; if it is too slow for the gate, it goes to item 3.": In scope — The added time of one capture is measured on real pages and stands in the Evidence line
- Issue, constraint, "The pull request gate must not get slower.": In scope — No hook count rises, and no gate takes a capture
- Issue, suggestion 5, "no finding until the page changes": In scope — an old late image or late font is not new to the comparison with the base
- Issue, suggestion 1, the width ends: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "#1764 part 1 is in the order right after #1623" (its own branch and plan)
- Issue, suggestion 3, the 2G and 3G tiers in the nightly run: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "Leave them as the open rest of #1764"
- Issue, suggestions 3 and 4, the Safari engine: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "Safari is left out because of #915"
- Issue, last line, "The rebuild takes the same three ranges into its UI lane.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "Leave them as the open rest of #1764" (the rebuild is other work, so this line stays open too)
- Issue, suggestion 1, one narrow column on a very wide screen: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "yes to (a), (b), (c) and (d) for this pull request" (the plan of part 1 holds the reason)
- Issue, constraint, "Each new pass states its measured time on a real page before it lands": In scope — The added time of one capture is measured on real pages and stands in the Evidence line
- Issue, constraint, "the slow passes do not run in the pull request gate.": In scope — No hook count rises, and no gate takes a capture
- Coordinator ruling, 23 Dec 2026, "State in the pull request what is not covered yet: late images, fonts and styles.": In scope — The pull request says that late styles, the nightly tiers and Safari are not covered, and uses `Refs #1764`
- Coordinator ruling, 23 Dec 2026, "do not open a follow-up issue for the slow-link pass": In scope — The pull request says that late styles, the nightly tiers and Safari are not covered, and uses `Refs #1764`
- Coordinator ruling, 23 Dec 2026, "Say in the final text on the issue that Safari is left out because of #915.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: "Leave them as the open rest of #1764" (the final text comes when the issue closes)
- Coordinator ruling, 23 Dec 2026, "When part 1 is saved and the real-screen run is done": Proposal — nothing to build, both were done before this plan; yes — user, the handover of 23 Dec 2026: "Decide design questions yourself."
- Coordinator ruling, 23 Dec 2026, "build it if it needs no proxy and no extra page load": In scope — a capture opens no added page for the check
- Coordinator ruling, 23 Dec 2026, "State plainly in the plan what this way does not measure compared with a real slow link.": In scope — Risks names what a real slow link does and this check does not
- Coordinator ruling, 23 Dec 2026, "Send me the plan only if it changes what a project sees at its next check.": In scope — The coordinator gets the plan, because a changed page can get two new findings

## Repository context

Owners: `shoot_page` in `.hooks/browser.py` runs the checks that change the page after its picture, such as `fold_findings`; `LIMITS["cls"]` in `.hooks/ui_measure.py` holds the layout shift limit; `.hooks/ui_late.py` is new, because `browser.py` and `ui_measure.py` are at the limit of 1,000 lines.
Same cause: N/A — a new measure, not a bug fix. The rule `layout-shift` reads only the shifts of the load on a fast local link.
Single source: the limit 0.1 stays in `LIMITS` and the new module reads it. Searched `.hooks/` for `layout-shift`, `aspectRatio` and `font-display`: no other code plays a late image or font.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "Decide design questions yourself. Ask the owner only for a secret, a payment, an approval of a step that is hard to undo, or a product choice." (the owner's handover of 23 Dec 2026).

- Decision: the browser's own layout shift entries give the score, so the code does not copy how Chrome counts.
- Decision: a waiting image is an image of one transparent pixel with the ratio that its markup reserves: the ratio of its `width` and `height` attributes, its CSS `aspect-ratio`, or no height.
- Decision: the limit is the 0.1 of the rule `layout-shift`.
- Decision: a finding needs the shift in two tries and then one still second, so a page that moves by itself gives none.
- Decision: "too slow" means longer than one more load of the same page at that width, because an added load is ruled out.
- Decision: a font with `font-display: optional` is left out, because the browser never swaps it in late.

## Acceptance + steps

- [x] Logic: an image that keeps no space for itself is a finding, and one that keeps its space is not → `tests/test_ui_late_browser.py::test_content_that_moves_when_a_picture_or_a_font_comes_late_is_a_finding`
- [x] Logic: a web font that swaps in and moves the content is a finding, and an optional font is not → `tests/test_ui_late_browser.py::test_content_that_moves_when_a_picture_or_a_font_comes_late_is_a_finding`
- [x] Logic: a page that moves by itself gives no finding, and every other page has its markup and style rules back after the check → `tests/test_ui_late_browser.py::test_content_that_moves_when_a_picture_or_a_font_comes_late_is_a_finding`
- [x] Logic: a capture reports the finding at each width with its score and the part that moved → `tests/test_ui_late_browser.py::test_a_capture_reports_a_late_picture_with_its_move_and_the_part_that_moved`
- [x] Logic: an old late image or late font is not new to the comparison with the base → `tests/test_ui_late_browser.py::test_an_old_late_arrival_is_not_new_to_the_comparison`
- [x] The score is compared with pages whose images and fonts really arrive late, and the Evidence line gives the number of pages and the differences → N/A — a timed comparison is not a repeatable test
- [x] The added time of one capture is measured on real pages and stands in the Evidence line → N/A — a measured time on real pages is not a repeatable test
- [x] The pull request says that late styles, the nightly tiers and Safari are not covered, and uses `Refs #1764` → N/A — text
- [x] a capture opens no added page for the check → N/A — the diff shows no open
- [x] No hook count rises, and no gate takes a capture → N/A — `hook_work.py` prints it
- [x] The coordinator gets the plan, because a changed page can get two new findings → N/A — a message
- [x] Risks names what a real slow link does and this check does not → N/A — text
- [x] Logic: an agent case reads the changed rule text and leaves the answer to the judge (`capture-width-ends`) → `tests/test_agent_doc_cases.py::test_a_look_rule_answer_that_read_its_rule_is_left_to_the_judge`

## Baseline + execution

Result: Passed
Evidence: On the starting commit (`0e5357c43`, part 1): `check --static` and `--quick` passed each gate, and the rest shard passed except `source-freshness`, which gets HTTP 403 on this machine because it reads other GitHub repositories.
Execution: One builder. Order: this plan, the failing tests, the change, the guide text, the record of the results. A second reader compares the plan with its sources and a fresh reader compares the guide text. The code review runs through `challenge`.

## Risks + recovery

- Not measured, compared with a real slow link: late stylesheets, slow or late scripts, the order in which many images arrive, a font from a stylesheet of another site, a font rule inside `@media`, `@layer` or `@supports`, a CSS background image, an image in a shadow root or a frame, a time limit in the app that a slow reply passes, and the time that a person waits.
- A page whose content security policy blocks `data:` images gets no `late-image` finding, because the empty image cannot load. The guide says so.
- Images or fonts that do not come back within 3 s are not judged, so one file that never arrives cannot end the capture.
- All images arrive at once here. On a real slow link they arrive one by one, so the score there can differ.
- A page can get a new finding on its next change, when its base record is from an older Hard Eng.
- The check runs after the picture and the record of the page facts, and each width already starts with its own page open, as before this change, so the check cannot change the record or the next width.
- An app script that watches its images and answers a changed `src` can move the page. The finding then needs that move twice.
- Recovery: revert the change commit; the records then hold no finding of the two rules.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: Without the change, the tests of `tests/test_ui_late_browser.py` that need the check fail; after it, all pass. The browser suites that use the capture: 407 of 408 tests passed, and the last one held an old count of page opens that belongs to part 1; it is corrected there. `check --static` and `--quick`: each gate passes. The rest shard: each gate passes except `source-freshness`, which gets HTTP 403 on this machine.
Comparison with pages that are really slow: a small server sent the images or the font late. 25 of 25 made pages gave the same score to three decimals, and 6 of 6 widths of real pages came close (0.499 and 0.490, 0.148 and 0.148, 0.028 and 0.028).
Real pages: 21 screens of three web projects with made-up data at three widths. `late-font` on 2 screens, `late-image` on none. 62 of 63 records are otherwise equal to part 1. The one other record had one more `fetch-waterfall`. That fault is measured before the new check runs at that width, and 6 further captures without this change did not show it, so chance is likely but not proved.
Time: about 0.3 s for each width on most pages and up to 5 s on one, so less than one more page load. A finding adds 1 s, for the check that the page stays still.
Review of the joined branch: a reader who did not write the code found a false finding for an image with a fixed height and an automatic width, a wait with no end, and an inline style that a strict style policy kept away. Each has a test that failed before its repair. A page that moves on during the proof of an empty busy region is now not proven, where the capture stopped before.
A last fresh reader compared the score with the same pages on a really slow link and found false findings for a logo with only a height in a box that fits it, for sizes on a `<source>` and for padding, and a missed one for sizes of 0. Each has a test that failed before its repair.
Agent case: one fresh agent (a subagent of the builder) answered ten questions from the guides alone, five of them on these rules and the added widths, and each answer is right by a rubric that was written first. It is a Claude agent. Codex is not tested: the owner chose the Claude test only for changed rule text.
Reader: a first fresh reader named an unclear order of the two tries, missing blind spots and an unclear repair for fonts. A second one named two ways to read the font repair and two more blind spots. Each is reworded or added.
Not checked: the review through `challenge`.
E2E: N/A — no user journey changes; the tests drive a real browser on local pages.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Judged case, 24 Dec 2026, on a machine with a signed-in Claude, with `--judge --judge-agent claude`: `PASS     capture-width-ends #1    agent and judge are both claude`. Codex case: not run. The owner decided on 24 Dec 2026: 'No, test with Claude only'.
Retro: the first model took the image away with no stand-in and reported an image that had its `width` and `height`; the empty stand-in repaired it. A wait of one second before each page made the check slow, so it now runs only after a finding. The count test of part 1 was not in the suites that part 1 ran; all suites with a capture now run. No escaped bug.

Delivery target: Merge
Delivery: Pending — required remote proof.
