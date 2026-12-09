# Drift key: largest text size and a leading picture

Status: Complete

## Outcome + scope

The drift check (`ui_drift.drift_problem`) no longer takes two different parts for one part. A stats strip with large figures and a strip of boxed fact cells with small values are two parts. A bar that starts with a logo picture and a bar that starts with a back link are two parts. Link rows that start with an icon inside the link and plain text link rows are two parts. The measured part key gets two facts: the largest shown text size of the part, and the width of a picture that comes before the part's first shown text. Real drift between copies of one part is still found. Non-goals: the shape of a box (its radius stays a compared length); a guard for records made by the old measure script (see Risks).

## Sources + coverage

Sources: N/A — the drift check's own false output on an installed project (7 lines, 9 Dec) is the only source; Baseline lists how each line was judged.

## Repository context

Owners: the part key in the browser script of `.hooks/ui_spacing.py` (`screenParts`); the drift text in `.hooks/ui_drift.py`. The look input key reads measured facts by kind (`look_facts.FACTS`), not parts, so a new part key makes no picture be read again.
Same cause: #1064 (empty boxes) and #1067 (child tags, own border or background) were earlier key rounds for the same kind of false match.
Single source: the key is built in one place; `ui_drift` compares it as one JSON value.

## Decisions + authorization

Blockers: None.
Authority: Autonomous. The false lines block an installed project's release, and the maintainer asked why that release is not finished (9 Dec).

## Acceptance + steps

- [x] A stats strip and boxed fact cells on two routes are not one part → `tests/test_ui_drift.py::test_unrelated_parts_on_two_routes_are_not_one_part[stats-strip-and-boxed-fact-cells]`
- [x] A logo bar and a back-link bar on two routes are not one part → `tests/test_ui_drift.py::test_unrelated_parts_on_two_routes_are_not_one_part[logo-bar-and-back-link-bar]`
- [x] Link rows that start with an icon inside the link and plain text link rows are not one part → `tests/test_ui_drift.py::test_unrelated_parts_on_two_routes_are_not_one_part[icon-link-and-text-link-rows]`
- [x] One part with different padding on two routes still fails → `tests/test_ui_drift.py::test_one_card_with_different_padding_on_two_routes_is_still_one_part`, `test_one_row_with_more_chips_on_another_route_is_still_one_part`, `test_filled_cells_and_inputs_with_different_padding_on_two_routes_fail`
- [x] The earlier unrelated pairs stay apart → `tests/test_ui_drift.py::test_unrelated_parts_on_two_routes_are_not_one_part` (the three earlier cases), `test_empty_repeated_boxes_with_different_padding_on_two_routes_pass`
- [x] Real pages: one capture of the installed project's routes with these hooks gives no false part match → N/A — a capture run, not a test: 75 records, 0 drift lines, 0 groups with differing values, 49 part keys on 2 or more pictures.

## Baseline + execution

Result: Passed
Evidence: develop f30768a5c plus the red commit; the three new cases fail there (padding 0 against 12 for the boxed cells; offset 32 against 0 for the icon link rows; offset 593 against 44 for the logo bar).
The 7 lines, judged from their pictures, capture records and the project's `DESIGN.md`: 5 of the 7 lines compare a stats strip (figures 26 px) with listing figures or boxed fact cells (values 15 to 17 px), which the project's `DESIGN.md` names as different parts; 1 line compares a bar whose first shown item is a logo picture with a bar that starts with text (text offset 647 against 44); 1 line compares a page bar with a notice card, which the project fixes itself with a breadcrumb landmark, so it is out of scope here.
Execution: One builder, this session; failing tests first.

## Risks + recovery

- One part drawn with a different largest text size on two screens becomes two parts, so its spacing is no longer compared. Text size drift is a type fault, not a spacing fault, so this is accepted.
- A record made by the old script shares no key with a new record, so mixed records are not compared. Each project captures once after this update.

## ux_reference

N/A — a check change; no project screen changes.

## Verification

Result: Passed
Evidence: at 51d6550f3: `tests/test_ui_drift.py` 50 passed on Python 3.15 and 50 passed on Python 3.12; the 3 new cases fail at 915569330; the reader tests (capture freshness, look prepare, plan, text, alignment, react-doctor, GitLab CI, email) 276 passed; Semgrep performance rules clean on the 2 changed hooks; static gates all pass. An installed project's 75-record capture with these hooks: 0 drift lines, 0 groups with differing values, 0 measure findings; 49 part keys still sit on 2 or more pictures (626 picture pairs compared).
Review: a fresh Claude session at 6b49ceb11: clean (Codex and Antigravity out of quota).
E2E: N/A — no user journey changes.
Real service: N/A — the change calls no outside service.
Retro: third false-match round for the part key after #1064 and #1067; each earlier fix was proved on small fixtures only. This fix ran on an installed project's real records before the push. Making that run a release step is a separate change.
Delivery target: Merge
Delivery: Pending.
