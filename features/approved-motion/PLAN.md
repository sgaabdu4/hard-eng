# Approved movement in DESIGN.md is judged against its own limit

Status: Complete
Hotfix: "use the hotfix way: branch `hotfix/approved-motion` from `main`, pull request to `main`" — the task of this session, 23 Dec 2026
Follow-up: None — the change adds one declaration; the search under `Same cause:` found no other fixed movement limit that needs one

## Outcome + scope

An owner can approve movement that is longer than 500 ms or endless in the `approved-motion` group of `DESIGN.md`, and `browser measure` and `capture` judge the page against that declaration. Non-goals: the other gaps of issue #1024, a new command, a switch, a settings file, and any change of `motion-guard`, `enter-motion`, `pressed-shift`, `hidden-size` or layout shift.
Journeys: N/A — Hard Eng has no app screens; the change is a rule of the browser check.

## Sources + coverage

Sources: N/A — the request of this session is the only source; `AGENTS.md` and `AGENTS.override.md` are project rules.
Deliverables: None

## Repository context

Owners: `design_scale` in `.hooks/ui_scale.py` reads the design front matter; `.hooks/ui_motion.py` holds the movement rules and the form of the group; `measure_page` in `.hooks/browser.py` gives the values to the page.
Same cause: N/A — a new capability, not a bug fix. Searched `.hooks/` for `max_ms`, `endless` and `prefers-reduced-motion`: only `.hooks/ui_motion.py` holds a movement time limit, and `.hooks/ui_drag_probe.py` judges a drop, not a time.
Single source: the list of layout properties was only in the page script of `.hooks/ui_motion.py`; it becomes one constant there that the page script and the reader of the group both use. The owner's yes for a new design value stays with `edit_refusals` in `.hooks/plan_coverage.py`, which already refuses an edit of `DESIGN.md` with no recorded yes; no second way is added.

## Decisions + authorization

Blockers: None
Authority: Autonomous — "Do not wait for anybody's answer in the middle; decide small things yourself and write them down." (the task of this session). Scope: one pull request to `main`; no merge, no release.

- Decision: a declared time replaces the 500 ms limit for that name, also when it is shorter.
- Decision: a declared animation with a finite count is judged by its time multiplied by its count, so that a very high count cannot stand in for `endless`.
- Decision: the declaration does not count while the browser asks for reduced motion. After the measure, the tool turns that setting on in the real browser and reports each declared animation that still runs over 500 ms or without end. The tool then restores the setting and ends the restarted movement before the picture. A read of the CSS text cannot tell which rule wins, so it is not used.
- Decision: a declared animation gets no allowance when its `@keyframes` cannot be read, or when they change a property that can move layout, such as `font-size` or `inset`; it is then judged as before.
- Decision: in `animations`, a name that starts like a layout property, such as `left-in`, is a valid name; only `all`, a wildcard and an unclear name are errors there.
- Decision: a declared transition is not tested under reduced motion in a normal measure, because the request names animations only.

## Acceptance + steps

- [x] Logic: with no group, each result is as before → `tests/test_ui_motion_browser.py::test_movement_is_judged_against_its_declaration`
- [x] Logic: a declared 1400 ms arrival, an endless drift and a 1600 ms scale transition pass → `tests/test_ui_motion_browser.py::test_movement_is_judged_against_its_declaration`
- [x] Logic: 1 ms over the declared time, an endless run of a name with no `endless`, and a repeated run over the time are findings that hold the declared limit → `tests/test_ui_motion_browser.py::test_movement_is_judged_against_its_declaration`
- [x] Logic: `transition: all`, a layout property and `ease-in` on an overlay stay findings when declared → `tests/test_ui_motion_browser.py::test_movement_is_judged_against_its_declaration`
- [x] Logic: `all`, a layout property, a wildcard, a value with no unit and an unreadable value or group are errors → `tests/test_ui_motion_browser.py::test_an_unclear_declaration_is_an_error`
- [x] Logic: a declared animation that still runs under reduced motion is a finding, and `motion-guard` works as before → `tests/test_ui_motion_browser.py::test_a_declared_animation_that_runs_under_reduced_motion_is_found`
- [x] The files of the change are `.hooks/ui_motion.py`, `.hooks/ui_scale.py`, `.hooks/browser.py`, `tests/test_ui_motion_browser.py`, `.agents/skills/he-plan/references/craft.md` and `.agents/skills/e2e/references/browser.md`; the two references state the group, who approves it and that it never silences a finding → N/A — the diff shows it

## Baseline + execution

Result: Passed
Evidence: On `035ac8c`, `uv run pytest tests/test_ui_motion_browser.py tests/test_ui_design_scale.py`: 31 passed. The required checks of that commit passed in CI.
Execution: One builder. Order: this plan, the failing tests, the change, the record of the results. One reader compares the changed rule text. The code review runs through `challenge`.

## Risks + recovery

- Limit: a page that reads the reduced-motion setting only once, in a script at load, still runs its movement when the setting changes later, so it gets a finding. A CSS rule is the fix.
- Limit: a name that a build tool changes, such as a hashed `@keyframes` name, must be declared as the page shows it.
- Cost: a measure of a project that declares an animation makes at most 5 more browser calls; a project with no such name makes none.
- Join: `develop` did not change the files of this change on 23 Dec 2026, so the join has no conflict there.
- Recovery: revert the change commit; the group is then ignored and each long movement is a finding again.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On `b4e46fe`, `tests/test_ui_motion_browser.py`: 34 passed. On `2e18e54`, which holds only the plan and the tests, 14 of the new cases failed and the case with no group passed. By hand on a made-up page: the picture has the same bytes with and without the group, the page gets its color scheme and motion setting back, a project with no group makes no extra browser call, and a value with no unit stops `measure` and `capture` with exit 1 and no image.
CI: on `1aae783`, all 21 gates of the check job passed, `security` included. That job refused the old long lines of `browser.md`; `7f29c1a` breaks them and changes no word.
Hook work: not finished when this plan was completed; the run of `hook_work.py --base origin/main` goes on, and its result goes into the pull request text.
Review: independent review not finished when this plan was completed; the maintainer asked for the push first. Its result goes into the pull request text, and a real finding gets its own fix.
Reader: one reader compared the changed rule text and named four unclear points; each is reworded.
Not checked: the Claude and the Codex judge case for the rule text, because Codex is not installed where this was built and each judge needs the other client.
E2E: Passed — a made-up page in a real browser through `browser measure`, in `tests/test_ui_motion_browser.py`: 34 passed.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.
Retro: The security scan found three patterns that were compiled at each call → the existing rule found them; they are compiled once now. `check` refused old long lines in a file that this change edits → HE-LEAN-RULE-FILES; the lines are broken. The import order failed the lint gate at the Stop check → the existing gate found it. No escaped bug.

Delivery target: PR
Delivery: Pending — the checks of the pull request.
