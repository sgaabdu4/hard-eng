# Prove old findings after start scripts and show why look refuses

Status: Ready

## Outcome + scope

`look` prints the reason and recovery for each refused picture. The recovery names the noted steps that block proof. A clean branch-point picture with the same bytes and finding keys counts as old. Two captures with the same ordered start-script hashes can prove position. The positional-proof rule stays as strict for every other noted step.
Journeys: N/A — the change affects the text and verdicts of the `look` and `browser` commands; no app screen or message.

## Sources + coverage

Sources: [Issue #1419](https://github.com/sgaabdu4/hard-eng/issues/1419) and its first comment (the design decision for start scripts), read in full.
Reviewer: N/A — one issue and one comment, both short.
Deliverables: None

- Look prints the reason: In scope — `look` prints the reason and recovery that the comparison already has, one time for each refused picture.
- Recovery names the blocking steps: In scope — The recovery text names the noted steps that block the proof and gives the steps that work; the 900 px replay advice appears only when a replay is the route.
- Same bytes count as old: In scope — A picture with the bytes of a clean branch-point capture and equal finding keys counts as old, also when both records hold noted hand steps.
- Start-script hashes: In scope — A capture record keeps the SHA-256 of each start script of the session, in order.
- Equal hashes prove position: In scope — Equal ordered start-script hashes on both records make `init-script` a start step; one side only, different bytes, or a script plus a resize stays a block.
- States capture with a start script: In scope — A states capture with a start script keeps `replay.opening` when its hashes are read; `BROWSER_ARGS` still drops it.
- Old records with no hash: In scope — A record that notes `init-script` with no hashes stays blocked.

## Repository context

Owners: [browser_notes.py](../../.hooks/browser_notes.py) notes `init-script` and keeps route scripts. [browser.py](../../.hooks/browser.py) `checkout_space` runs the environment scripts, then the route scripts, then Hard Eng's own hold script. [ui_measure.py](../../.hooks/ui_measure.py) `write_record` writes the record. [browser_states.py](../../.hooks/browser_states.py) `keep_replay` drops `replay.opening` for custom openings. [ui_regress.py](../../.hooks/ui_regress.py) owns `_needs_replay`, `_same_position_state`, `position_replay_recovery` and `old_finder`. [look_skipped.py](../../.hooks/look_skipped.py) owns `old_findings` and `with_skipped`. [look_ends.py](../../.hooks/look_ends.py) owns `untouched`.
Same cause: #1347 added positional identity and the manual-step block. Searched the callers of `_needs_replay`, `_same_position_state` and `untouched` (`old_finder`, `_base_record`, `retain_comparison_screen`, `old_findings`, `ends_of`). They share these owners, so each fix covers every caller.
Single source: Script hashes come from one helper in `browser_notes.py`, used by the hand measure and the states capture. The hashed set is the one `checkout_space` runs, without Hard Eng's own hold script. The blocking-step list comes from one helper in `ui_regress.py`, used by the proof check and the recovery text.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous. Coordinator brief for rolling branch C, with the order change: Part 3 after Part 1, points 4 and 1 first. The start-script design is the owner's decision in the first comment of #1419. No push and no PR.

## Acceptance + steps

- [ ] Regression: equal start scripts prove the position of old findings → `tests/test_start_script_proof.py::test_start_scripts_prove_position_only_when_equal` fails before the fixes in `.hooks/browser.py`, `.hooks/browser_notes.py`, `.hooks/browser_states.py`, `.hooks/ui_measure.py`, `.hooks/ui_regress.py`, `.hooks/look_skipped.py`, `.hooks/look.py`, `.hooks/look_ends.py` and `tests/test_ui_regress.py`.
- [ ] Equal start scripts prove position. → `tests/test_start_script_proof.py::test_start_scripts_prove_position_only_when_equal` equal case old.
- [ ] Different script bytes stay a block. → `tests/test_start_script_proof.py::test_start_scripts_prove_position_only_when_equal` different case new.
- [ ] Equal scripts plus a resize stay a block. → `tests/test_start_script_proof.py::test_start_scripts_prove_position_only_when_equal` resize case new.
- [ ] A script on one side only stays a block. → `tests/test_ui_faults_browser.py::test_an_adjusted_page_cannot_prove_a_direct_open_state` script case, unchanged.
- [ ] The base capture with equal hashes clears the findings in `old_finder`; an old record with no hash does not. → `tests/test_start_script_proof.py::test_the_old_finder_accepts_equal_start_scripts`.
- [ ] A states capture with a start script keeps `replay.opening` and its hashes; `BROWSER_ARGS` drops it. → `tests/test_start_script_proof.py::test_a_states_capture_keeps_its_opening_with_a_start_script`.
- [ ] `look` prints the reason and recovery for each refused picture. → `tests/test_look_fail_fast.py::test_look_prints_the_reason_for_each_refused_picture`.
- [ ] The recovery names the blocking noted steps and the 900 px advice appears only for a replay. → `tests/test_start_script_proof.py::test_the_recovery_names_the_noted_steps`.
- [ ] Same bytes and equal finding keys count as old with noted hand steps. → `tests/test_start_script_proof.py::test_same_bytes_count_as_old_with_noted_steps`.
- [ ] Existing guards stay green unchanged. → `tests/test_ui_faults_browser.py::test_a_manual_wait_requires_replay_for_positional_proof` and `tests/test_ui_faults_browser.py::test_an_adjusted_page_cannot_prove_a_direct_open_state` passed.
- [ ] Logic: hooks make no more calls than base. → N/A — a measure, not a test: `uv run python hook_work.py --base origin/develop` reads "counts head <= base: yes" for each entry.

## Baseline + execution

Result: Passed
Evidence: Part 1 of this branch passed `check --quick` and `check --static` against origin/develop at 1b54d661e5.
Execution: One builder in its own worktree. Red test then fix, one pair for each point: 4, 1, 2, 3.

## Risks + recovery

A start script that reads outside data could draw a different page with equal bytes. The design accepts that: the owner chose hash equality. A script that cannot be read records no hashes, so it stays a block. Revert a fix commit to restore the old behaviour.

## ux_reference

N/A — no app screen changes; only command output text.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — the real-browser tests run the real `browser` command on local pages.
Real service: N/A — test pages are served locally.
AI calls: N/A — the comparison is deterministic.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
