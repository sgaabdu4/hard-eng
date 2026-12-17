# Prove old findings after start scripts and show why look refuses

Status: Complete

## Outcome + scope

`look` prints the reason and recovery for each refused picture. The recovery names the noted steps that block proof. A clean branch-point picture with the same bytes and finding keys counts as old. Two captures with the same ordered start-script hashes can prove position. The positional-proof rule stays as strict for every other noted step.
Journeys: N/A — the change affects the text and verdicts of the `look` and `browser` commands; no app screen or message.

## Sources + coverage

Sources: [Issue #1419](https://github.com/sgaabdu4/hard-eng/issues/1419) and its first comment (the design decision for start scripts), read in full.
Reviewer: N/A — one issue and one comment, both short.
Deliverables: None

- Look prints the reason: In scope — `look` prints the reason and recovery for each refused picture.
- Recovery names the blocking steps: In scope — The recovery names the blocking noted steps and the 900 px advice appears only for a replay.
- Same bytes count as old: In scope — Same bytes and equal finding keys count as old with noted hand steps.
- Equal start scripts: In scope — Equal start scripts prove position.
- Different script bytes: In scope — Different script bytes stay a block.
- Script plus a resize: In scope — Equal scripts plus a resize stay a block.
- Script on one side only: In scope — A script on one side only stays a block.
- States capture with a start script: In scope — A states capture with a start script keeps `replay.opening` and its hashes; `BROWSER_ARGS` drops it.
- Old records with no hash: In scope — The base capture with equal hashes clears the findings in `old_finder`; an old record with no hash does not.
- Base steps name the start scripts: In scope — When the head capture holds start scripts, the base steps say to take the base with the same start scripts; a capture with no start script keeps the same steps as before.

## Repository context

Owners: [browser_notes.py](../../.hooks/browser_notes.py) notes `init-script` and keeps route scripts. [browser.py](../../.hooks/browser.py) `checkout_space` runs the environment scripts, then the route scripts, then Hard Eng's own hold script. [ui_measure.py](../../.hooks/ui_measure.py) `write_record` writes the record. [browser_states.py](../../.hooks/browser_states.py) `keep_replay` drops `replay.opening` for custom openings. [ui_regress.py](../../.hooks/ui_regress.py) owns `_needs_replay`, `_same_position_state`, `position_replay_recovery` and `old_finder`. [look_skipped.py](../../.hooks/look_skipped.py) owns `old_findings` and `with_skipped`. [look_ends.py](../../.hooks/look_ends.py) owns `untouched`.
Same cause: #1347 added positional identity and the manual-step block. Searched the callers of `_needs_replay`, `_same_position_state` and `untouched` (`old_finder`, `_base_record`, `retain_comparison_screen`, `old_findings`, `ends_of`). They share these owners, so each fix covers every caller.
Single source: Script hashes come from one helper in `browser_notes.py`, used by the hand measure and the states capture. The hashed set is the one `checkout_space` runs, without Hard Eng's own hold script. The blocking-step list comes from one helper in `ui_regress.py`, used by the proof check and the recovery text.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous. Coordinator brief for rolling branch C, with the order change: Part 3 after Part 1, points 4 and 1 first. The start-script design is the owner's decision in the first comment of #1419. No push and no PR.

## Acceptance + steps

- [x] Regression: equal start scripts prove the position of old findings → `tests/test_start_script_proof.py::test_start_scripts_prove_position_only_when_equal` fails before the fixes in `.hooks/browser.py`, `.hooks/browser_notes.py`, `.hooks/browser_states.py`, `.hooks/ui_measure.py`, `.hooks/ui_regress.py`, `.hooks/look_skipped.py`, `.hooks/look.py`, `.hooks/look_ends.py` and `tests/test_ui_regress.py`.
- [x] Equal start scripts prove position. → `tests/test_start_script_proof.py::test_start_scripts_prove_position_only_when_equal` equal case old.
- [x] Different script bytes stay a block. → `tests/test_start_script_proof.py::test_start_scripts_prove_position_only_when_equal` different case new.
- [x] Equal scripts plus a resize stay a block. → `tests/test_start_script_proof.py::test_start_scripts_prove_position_only_when_equal` resize case new.
- [x] A script on one side only stays a block. → `tests/test_ui_faults_browser.py::test_an_adjusted_page_cannot_prove_a_direct_open_state` script case, unchanged.
- [x] The base capture with equal hashes clears the findings in `old_finder`; an old record with no hash does not. → `tests/test_start_script_proof.py::test_the_old_finder_accepts_equal_start_scripts`.
- [x] When the head capture holds start scripts, the base steps say to take the base with the same start scripts; a capture with no start script keeps the same steps as before. → `tests/test_start_script_proof.py::test_the_base_steps_name_the_start_scripts_of_the_head`.
- [x] A states capture with a start script keeps `replay.opening` and its hashes; `BROWSER_ARGS` drops it. → `tests/test_start_script_proof.py::test_a_states_capture_keeps_its_opening_with_a_start_script`.
- [x] `look` prints the reason and recovery for each refused picture. → `tests/test_look_fail_fast.py::test_look_prints_the_reason_for_each_refused_picture`.
- [x] The recovery names the blocking noted steps and the 900 px advice appears only for a replay. → `tests/test_start_script_proof.py::test_the_recovery_names_the_noted_steps`.
- [x] Same bytes and equal finding keys count as old with noted hand steps. → `tests/test_start_script_proof.py::test_same_bytes_count_as_old_with_noted_steps`.
- [x] Existing guards stay green unchanged. → `tests/test_ui_faults_browser.py::test_a_manual_wait_requires_replay_for_positional_proof` and `tests/test_ui_faults_browser.py::test_an_adjusted_page_cannot_prove_a_direct_open_state` passed.
- [x] Logic: hooks make no more calls than base. → N/A — a measure, not a test: `uv run python hook_work.py --base origin/develop` reads "counts head <= base: yes" for each entry.

## Baseline + execution

Result: Passed
Evidence: Part 1 of this branch passed `check --quick` and `check --static` against origin/develop at 1b54d661e5.
Execution: One builder in its own worktree. Red test then fix, one pair for each point: 4, 1, 2, 3.

## Risks + recovery

A start script that reads outside data could draw a different page with equal bytes. The design accepts that: the owner chose hash equality. A script that cannot be read records no hashes, so it stays a block. Revert a fix commit to restore the old behaviour.

## ux_reference

N/A — no app screen changes; only command output text.

## Verification

Result: Passed
Evidence: Red then green for each point. Point 4: 3 failed, 5 near misses passed; then 8 passed. Point 1: 1 failed, the no-branch-point near miss passed; then passed. Point 2: 2 failed, the replay near miss passed; then 3 passed. Point 3: 1 failed, the other-element near miss passed; then 2 passed. The first point 3 fix let equal bytes carry findings across routes; `tests/test_ui_regress.py::test_an_identical_image_cannot_carry_findings_between_routes` caught it, and equal bytes now count only at the same route, width and height. The two guard tests passed unchanged. Base steps: the 2 start-script cases failed, the 2 no-script near misses passed; then 4 passed. On the code at 0a8322b546: the focused files `tests/test_start_script_proof.py`, `tests/test_look_fail_fast.py`, `tests/test_ui_regress.py` and `tests/test_browser_capture_states.py` passed 185 tests; `check --quick` and `check --static` against origin/develop passed; `hook_work.py --base origin/develop` on stop, pre-push, session, guard and guard-sibling: counts head <= base: yes and CPU inside the control band for each. Limit: a states capture hashes the environment start scripts only; a states session takes no route scripts.
E2E: N/A — the real-browser tests run the real `browser` command on local pages.
Real service: N/A — test pages are served locally.
AI calls: N/A — the comparison is deterministic.
Retro: An empty list with no type and a cast → the types gate and the brief caught them locally. Scope rows that did not quote acceptance lines → the plan check caught it locally. An existing route test caught the first point 3 fix. The plan rows were first committed with their tests and had no Regression row → the plan-first check caught it locally in a gate run; the branch was rebuilt so each plan commit comes first. The Stop check failed while plans were Ready → expected during the build; the plans close Complete only after their checks.

Delivery target: Merge
Delivery: Pending — required remote proof.
