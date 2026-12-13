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

Owners: `.hooks/ui_drag.py` (`MOTION`, `_without_spinners`, `_variable_timed`, `motion_files`), called by `.hooks/ship_evidence.py::motion_problem`. The Stop check also loads `ui_drag.py` for drag rules, so `MOTION` keeps develop's exact text and the variable-duration test reads plain text: a Stop check of a drag edit builds no extra pattern, and no new module is added.
Same cause: both faults sit in the one motion pattern owner, `ui_drag.py`. Searched it for every duration and spinner test: the `animation:` shorthand needed a number duration, `animation-duration` had no pattern, and the spinner rule covered `animation:` values and Tailwind classes but not `@keyframes`; no other file holds a motion pattern. The Stop check refused this plan once for a source entry without "read in full", and the review then found that two sources need a second reader; the one source is the coordinator's message, and #1202 is only named as the parent issue.
Single source: spinner names live in `ui_drag.py`: `SPINNER_NAMES` for `animation:` values, `SPINNER_FRAMES` and `LOADING_WORDS` for `@keyframes` names.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief for this builder in this session: confirm both faults with a failing test, fix them on one branch from develop `c6239c58c`, one PR into develop; do not watch or merge.

Decision: spinner keyframes = an `@keyframes` name that is `spin` or `spinner`, or whose hyphen parts hold `spin` or `spinner` and `loader` or `loading`, such as `loader-spin`; `@keyframes logo-spin`, `spinner-exit`, `pulse` and `loader-exit` stay motion, since a turning logo, a spinner's exit, a live dot or an overlay exit is not a loading loop. The `animation:` value rule is unchanged: a looping animation whose whole name is `spin`, `spinner`, `loader`, `loading`, `pulse` or `ping` (so `logo-spin` stays motion).
Decision: a CSS variable counts as a duration in an `animation:` value (spaces inside `var( )` allowed), and an `animation-duration:` list with a variable anywhere is motion, as a written time in the shorthand is. A written `animation-duration` alone stays as before (no video), so a reduced-motion `0s` override needs none. A custom property such as `--toast-animation` is not an animation. The `-webkit-` forms and the React `animationDuration` key count the same way; a quoted value is read only up to its closing quote, so a variable in a later key does not count.

## Acceptance + steps

- [x] Regression: An animation timed by a CSS variable needs a video → `tests/test_ui_drag.py::test_a_motion_line_needs_a_recording` (fails before the fix in `.hooks/ui_drag.py`)
- [x] Regression: Spinner keyframes need no video → `tests/test_ui_drag.py::test_a_line_without_new_motion_needs_no_recording` (fails before the fix in `.hooks/ui_drag.py`)
- [x] Logic: No added hook work → N/A — measured, not tested: `hook_work.py` gives one verdict line per hook entry, each "counts head <= base: yes"

## Baseline + execution

Result: Passed
Evidence: on develop `c6239c58c` the four new cases fail (log `gaps-red1.log` in the scratch log folder): the two variable-duration lines need no video, and the two spinner keyframes lines need one.
Execution: one builder (this session) on fix/motion-rule-gaps.

## Risks + recovery

A broader motion pattern asks more PRs for a video → the variable form needs `var(--` in an `animation:` value or in an `animation-duration:` list, both real motion.

Review declined: .hooks/ui_drag.py:364 an `animation:` value split over several added lines, with each variable on its own line, passes :: every motion pattern reads one added line, as every HE-UI-SOURCE check does; one-line declarations are the form in the fixtures and the replay of 1,839 UI commits. Stated limit.
Review declined: .hooks/motion_lines.py:29 tests/test_ui_drag.py:450 a styled-components value with a `${...}` part before its time or variable passes :: develop's motion pattern stops at that brace for written times too, the two faults name plain CSS, and the interpolation handling made `${fadeIn} 200ms` need a video that develop does not ask for; the handling and its rows are removed. Stated limit.
Review declined: .hooks/motion_lines.py:1 .hooks/ship_actions.py:467 .hooks/gate_cache.py:134 hook_work.py:182 a new module adds a file to the full check :: fixed: the module is gone, and the code is back in `ui_drag.py` with develop's motion pattern.
Review declined: features/motion-rule-gaps/PLAN.md:40 hook_work.py:727 the Stop entry was idle :: measured on a scratch case whose commit adds a `useSortable` line: equal counts on both sides; that case has no project setup, so its Stop check fails verification and the log does not show whether the drag rule ran. The added Stop-path work is nil by construction: `MOTION` is develop's text, and the new module-level values are tuples, which make no calls.
Review declined: .hooks/ui_drag.py:348 .hooks/ui_drag.py:346 `loading-spinner-exit` keyframes skip the video, and `spinner-rotate` keyframes ask for one :: a name that joins a loading word, a spinner and an exit is contrived; a spinner name with no loading word asks for a video it may not need, which is the safe side. Stated limit.
Review declined: .hooks/ui_drag.py:73 `--toast-animation: fade-in var(--motion-fast, 200ms)` asks for a video :: develop's own motion pattern matches the written `200ms` in a custom property; this change keeps that pattern as it is.
Review declined: .hooks/ui_drag.py:377 `animation: none var(--motion-fast)` asks for a video :: a declaration that names no keyframes but keeps a duration is contrived; the cost is one needless video.
Review declined: .hooks/ui_drag.py:373 .hooks/ui_drag.py:375 a quoted keyframe name before the variable in CSS, and a React duration built by joining an array, pass :: both forms are rare; the quoted-value read is what keeps a variable in a later React key from counting. Stated limit.

## ux_reference

N/A — no screen changes; a ship refusal only.

## Verification

Result: Passed
Evidence: On develop `c6239c58c` the first four cases fail (`gaps-red1.log` in the scratch log folder), so both faults are real; the review's eight further cases fail on the first fix (`gaps-red2.log`). At `8faf3b79d`: the drag, probe and ship UI evidence tests, 176 passed; ruff, ruff format and pyrefly on the changed files and Semgrep `performance.yaml` on `.hooks/ui_drag.py` give 0 findings. Hook work on an installed project over `c6239c58c`: counts head <= base: yes for pre-push, session and guard, with equal regex compiles; the stop hook had nothing to check. Reviews: at `6991a46cf` 7 findings, 5 fixed with a red test each, 1 declined (line in Risks + recovery), 1 the plan's second source (now one source); clean at `8faf3b79d`. After the rebase onto `20d054fd6`, the review at `89b9a28c4` gave 5: four fixed with red cases (`gaps-red3.log`: `logo-spin` keyframes, two `-webkit-` lines, a React `animationDuration`), and the Stop parse work fixed. The review at `d0721793b` gave 6: the split module added a file to the full check, so `MOTION` went back to develop's exact text and the variable duration is read as plain text in `ui_drag.py`; `spinner-exit` keyframes and a React color variable beside `animationDuration` fail on the old code (`gaps-red4.log`) and pass now; the styled-components rows went (declined below). At `892ec86ae`: 116 drag tests pass; ruff and Semgrep `performance.yaml` give 0 findings. Stop entry on a scratch case whose commit adds a `useSortable` line (`gaps-hookwork-stop.log`): calls, imports, file opens and regex compiles are equal on both sides; the CPU band said no on one run, where the control copy of develop moved by the same amount.
E2E: N/A — no user journey; the rule runs as a Python function on patch text.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: (1) Escaped bug, both faults passed #1230's gates; the gate that should catch them is `tests/test_ui_drag.py`, whose motion cases held only written times and `animation:` spinner values → the new cases there fail on develop `c6239c58c` and pass now. (2) Procedure, a plan commit during the review moved HEAD and voided the run → step: no commits while a review runs; this round kept to it.

Delivery target: Merge
Delivery: Pending — required remote proof.
