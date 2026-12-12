# Motion rule gaps: a variable duration needs a video, spinner keyframes do not

Status: Ready

## Outcome + scope

Ship's motion rule (`ui_drag.motion_files`, from #1230) asks for an After video when a patch adds an animation whose duration comes from a CSS variable (`animation: fade var(--x)`, `animation-duration: var(--x)`), and no longer asks for one when the patch adds only the keyframes of a loading spinner (`@keyframes spin`, `@keyframes loader-spin`). Non-goals: any other motion pattern, the drag source check and the browser probe.
Journeys: N/A — no user-facing journey; the ship refusal changes.

## Sources + coverage

Sources: the coordinator's message of 12 Dec 2026 with the two faults that the #1181 review found on develop `c6239c58c`, read in full.
Reviewer: N/A — one small source, two narrow pattern fixes with a failing case each; the challenge review reads the change.
Deliverables: None

- Fault 1, an animation timed by a CSS variable passes without an After video: In scope — An animation timed by a CSS variable needs a video
- Fault 2, spinner keyframes ask for an After video: In scope — Spinner keyframes need no video
- Coordinator rule, confirm each fault on develop with a failing test first: In scope — An animation timed by a CSS variable needs a video
- Coordinator rule, no added hook work: In scope — No added hook work

## Repository context

Owners: `.hooks/ui_drag.py` (`MOTION`, `_spinner`, `_without_spinners`, `motion_files`), called by `.hooks/ship_evidence.py::motion_problem`.
Same cause: both faults sit in the one motion pattern owner, `ui_drag.py`. Searched it for every duration and spinner test: the `animation:` shorthand needed a number duration, `animation-duration` had no pattern, and the spinner rule covered `animation:` values and Tailwind classes but not `@keyframes`; no other file holds a motion pattern. The Stop check refused this plan once for a source entry without "read in full", and the review then found that two sources need a second reader; the one source is the coordinator's message, and #1202 is only named as the parent issue.
Single source: spinner names have one home, `_spinner_name` in `ui_drag.py`, used for both `animation:` values and `@keyframes`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief for this builder in this session: confirm both faults with a failing test, fix them on one branch from develop `c6239c58c`, one PR into develop; do not watch or merge.

Decision: spinner keyframes = an `@keyframes` name with a hyphen part `spin` or `spinner` (`spin`, `loader-spin`); `@keyframes pulse` and `loader-exit` stay motion, since a live dot or an overlay exit is not a spinner. The `animation:` value rule is unchanged: a looping animation whose whole name is `spin`, `spinner`, `loader`, `loading`, `pulse` or `ping` (so `logo-spin` stays motion).
Decision: a CSS variable counts as a duration in an `animation:` value (spaces inside `var( )` allowed), and an `animation-duration:` list with a variable anywhere is motion, as a written time in the shorthand is. A written `animation-duration` alone stays as before (no video), so a reduced-motion `0s` override needs none. A custom property such as `--toast-animation` is not an animation.

## Acceptance + steps

- [ ] Logic: An animation timed by a CSS variable needs a video → `tests/test_ui_drag.py::test_a_motion_line_needs_a_recording`
- [ ] Logic: Spinner keyframes need no video → `tests/test_ui_drag.py::test_a_line_without_new_motion_needs_no_recording`
- [ ] Logic: No added hook work → N/A — measured, not tested: `hook_work.py` gives one verdict line per hook entry, each "counts head <= base: yes"

## Baseline + execution

Result: Passed
Evidence: on develop `c6239c58c` the four new cases fail (log `gaps-red1.log` in the scratch log folder): the two variable-duration lines need no video, and the two spinner keyframes lines need one.
Execution: one builder (this session) on fix/motion-rule-gaps.

## Risks + recovery

A broader motion pattern asks more PRs for a video → the variable form needs `var(--` in an `animation:` value or an `animation-duration:` line, both real motion.

Review declined: .hooks/ui_drag.py:364 an `animation:` value split over several added lines, with each variable on its own line, passes :: every motion pattern reads one added line, as every HE-UI-SOURCE check does; one-line declarations are the form in the fixtures and the replay of 1,839 UI commits. Stated limit.
Review declined: .hooks/ui_drag.py:18 .hooks/comments.py:707 features/motion-rule-gaps/PLAN.md:40 a new module-level regex adds a compile when the drag module loads :: fixed: the keyframes name is read with string methods, and the change adds no `re.compile` (`git diff c6239c58c -- .hooks/ui_drag.py`).

## ux_reference

N/A — no screen changes; a ship refusal only.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the rule runs as a Python function on patch text.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
