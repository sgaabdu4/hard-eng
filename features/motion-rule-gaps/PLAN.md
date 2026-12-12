# Motion rule gaps: a variable duration needs a video, spinner keyframes do not

Status: Complete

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

Owners: `.hooks/motion_lines.py` (`MOTION`, `_spinner`, `_without_spinners`, `motion_files`), loaded only by `.hooks/ship_evidence.py::motion_problem`. They moved out of `ui_drag.py`, which the Stop check loads for drag rules, so a Stop check of a drag edit no longer builds the motion patterns.
Same cause: both faults sit in the one motion pattern owner, `ui_drag.py`. Searched it for every duration and spinner test: the `animation:` shorthand needed a number duration, `animation-duration` had no pattern, and the spinner rule covered `animation:` values and Tailwind classes but not `@keyframes`; no other file holds a motion pattern. The Stop check refused this plan once for a source entry without "read in full", and the review then found that two sources need a second reader; the one source is the coordinator's message, and #1202 is only named as the parent issue.
Single source: spinner names live in `motion_lines.py`: `SPINNER_NAMES` for `animation:` values, `SPINNER_FRAMES` and `LOADING_WORDS` for `@keyframes` names.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief for this builder in this session: confirm both faults with a failing test, fix them on one branch from develop `c6239c58c`, one PR into develop; do not watch or merge.

Decision: spinner keyframes = an `@keyframes` name that is `spin` or `spinner`, or whose hyphen parts hold `spin` or `spinner` and a loading word (`spinner`, `loader`, `loading`), such as `loader-spin`; `@keyframes logo-spin`, `pulse` and `loader-exit` stay motion, since a turning logo, a live dot or an overlay exit is not a loading spinner. The `animation:` value rule is unchanged: a looping animation whose whole name is `spin`, `spinner`, `loader`, `loading`, `pulse` or `ping` (so `logo-spin` stays motion).
Decision: a CSS variable counts as a duration in an `animation:` value (spaces inside `var( )` allowed), and an `animation-duration:` list with a variable anywhere is motion, as a written time in the shorthand is. A written `animation-duration` alone stays as before (no video), so a reduced-motion `0s` override needs none. A custom property such as `--toast-animation` is not an animation. The `-webkit-` forms, the React `animationDuration` key and a styled-components `${...}` part inside the value count the same way.

## Acceptance + steps

- [x] Regression: An animation timed by a CSS variable needs a video → `tests/test_ui_drag.py::test_a_motion_line_needs_a_recording` (fails before the fix in `.hooks/ui_drag.py`, now in `.hooks/motion_lines.py`)
- [x] Regression: Spinner keyframes need no video → `tests/test_ui_drag.py::test_a_line_without_new_motion_needs_no_recording` (fails before the fix in `.hooks/ui_drag.py`, now in `.hooks/motion_lines.py`)
- [x] Logic: No added hook work → N/A — measured, not tested: `hook_work.py` gives one verdict line per hook entry, each "counts head <= base: yes"

## Baseline + execution

Result: Passed
Evidence: on develop `c6239c58c` the four new cases fail (log `gaps-red1.log` in the scratch log folder): the two variable-duration lines need no video, and the two spinner keyframes lines need one.
Execution: one builder (this session) on fix/motion-rule-gaps.

## Risks + recovery

A broader motion pattern asks more PRs for a video → the variable form needs `var(--` in an `animation:` value or in an `animation-duration:` list, both real motion.

Review declined: .hooks/ui_drag.py:364 an `animation:` value split over several added lines, with each variable on its own line, passes :: every motion pattern reads one added line, as every HE-UI-SOURCE check does; one-line declarations are the form in the fixtures and the replay of 1,839 UI commits. Stated limit.

## ux_reference

N/A — no screen changes; a ship refusal only.

## Verification

Result: Passed
Evidence: On develop `c6239c58c` the first four cases fail (`gaps-red1.log` in the scratch log folder), so both faults are real; the review's eight further cases fail on the first fix (`gaps-red2.log`). At `8faf3b79d`: the drag, probe and ship UI evidence tests, 176 passed; ruff, ruff format and pyrefly on the changed files and Semgrep `performance.yaml` on `.hooks/ui_drag.py` give 0 findings. Hook work on an installed project over `c6239c58c`: counts head <= base: yes for pre-push, session and guard, with equal regex compiles; the stop hook had nothing to check. Reviews: at `6991a46cf` 7 findings, 5 fixed with a red test each, 1 declined (line in Risks + recovery), 1 the plan's second source (now one source); clean at `8faf3b79d`. After the rebase onto `20d054fd6`, the review at `89b9a28c4` gave 5: four fixed with six red cases (`gaps-red3.log`: `logo-spin` keyframes, two `-webkit-` lines, a React `animationDuration`, two styled-components values), and the parse work on the Stop path fixed by moving the motion code to `motion_lines.py`. After them: the drag, probe and ship UI evidence tests, 182 passed; ruff and Semgrep `performance.yaml` on the changed hook files give 0 findings.
E2E: N/A — no user journey; the rule runs as a Python function on patch text.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: (1) Escaped bug, both faults passed #1230's gates; the gate that should catch them is `tests/test_ui_drag.py`, whose motion cases held only written times and `animation:` spinner values → the new cases there fail on develop `c6239c58c` and pass now. (2) Procedure, a plan commit during the review moved HEAD and voided the run → step: no commits while a review runs; this round kept to it.

Delivery target: Merge
Delivery: Pending — required remote proof.
