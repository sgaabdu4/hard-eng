# Review and look side by side; look records with findings and Markdown commits keep their captures

Status: Ready
Hotfix: "fix all issues and prioritise 873" — the person, 2026-12-07 session, standing request covering #995 and #996
Follow-up: None — each cause is fixed at its one owner (`challenge_host.not_ready` and the local start of `host_review`, `look_records.carried_record`, `capture_fresh.screen_neutral`); the failing tests are the prevention.

## Outcome + scope

The user said on 8 Dec that a PR "takes so long". `challenge` waited on a screen-changing branch until `look` had a clean record, so two slow model steps ran one after the other (#995). A look record with findings, and its settled disputes, was lost on any new commit, and a README commit made every capture stale (#996). Now `challenge` starts at once and prints one line that `look` still has to pass for this head; `ship` and the pre-push check still need a clean look record. A record with findings carries to a new head with its disputes when each image has the same key and its captures count at the new head, and `look --dispute` at the new head reads that record. A Markdown file outside every `ui_paths` root folder, other than `DESIGN.md` and `UI-LIBRARY.md`, no longer makes a capture stale. Non-goals: other files outside `ui_paths` that no UI file imports (#996 suggestion 2, second half); `TAKING_FILES` (#989 owns it).
Journeys: N/A — no product user journey; these are agent tool commands and check rules.

## Sources + coverage

Sources: hard-eng issue #995, read in full; hard-eng issue #996, read in full; the task owner's brief for this batch (speed-995-996), read in full
Reviewer: Pending
Deliverables: None

- #995 `challenge` starts no review on a branch that changes screens until `look` has a clean record for HEAD: In scope — A screen-changing branch with no clean look record starts its review and prints that look must still pass
- #995 suggestion 1, start `challenge` at once, at the same time as `look`: In scope — A screen-changing branch with no clean look record starts its review and prints that look must still pass
- #995 suggestion 2, ship still needs a clean look record and a clean review for the final head: In scope — Ship and the pre-push check still refuse a head with no clean look record
- #995 suggestion 3, a look fix commit gets only a delta review round, as today: Proposal — no change; the delta round exists (1c41caf37, daf893e0a) and this change does not touch it; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #995 suggestion 4, print that look still has to pass: In scope — A screen-changing branch with no clean look record starts its review and prints that look must still pass
- #995 suggestion 5, no hook gets slower: In scope — Logic: the Stop hook and the pre-push carry take the same time on paths that did not change
- #995 the code-review rule line says the command starts no review until look is clean: In scope — The challenge and he-ship rule lines state the new order and carry rules
- #996 problem 1, `carried_record` carries only a clean record: In scope — A look record with findings and a settled dispute carries across a README-only commit
- #996 reproduction, `look --dispute` after a README-only commit says "no findings record at this head": In scope — `look --dispute` at the new head reads the carried record
- #996 problem 2, a README or other neutral file voids every capture: In scope — A Markdown file outside every ui_paths root keeps the capture current
- #996 problem 3, `capture_current` needs the same commit or a neutral diff: In scope — A Markdown file outside every ui_paths root keeps the capture current
- #996 suggestion 2, files outside every `ui_paths` root that no UI file imports are neutral: Proposal — only the Markdown half is built (task owner's brief); an import scan would add work to every capture check; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- #996 suggestion 3, the same digest compare runs, so no hook gets slower: In scope — Logic: the Stop hook and the pre-push carry take the same time on paths that did not change
- Brief, a Markdown file inside a `ui_paths` root still voids the capture: In scope — A Markdown file inside a ui_paths root, DESIGN.md and UI-LIBRARY.md still make the capture stale
- Brief, carry a findings record only when the captures are current: In scope — A findings record does not carry when its capture does not count at the new head
- Brief, keep edits inside the three named functions and their tests: Proposal — two more places change: the notice in `ask` and the local start of `host_review` (#995 cannot be met inside `look_first`, which `ship_status` also reads), and the record read of `look_dispute.dispute` (the issue's reproduction step 4); yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)
- Brief, hooks no slower, both sides, two runs each, compiled modules: In scope — Logic: the Stop hook and the pre-push carry take the same time on paths that did not change

## Repository context

Owners: `.hooks/challenge_host.py` (`not_ready`, `ask`, `host_review`, `look_first`); `.hooks/look_records.py` (`carried_record`, `record_files`); `.hooks/look_dispute.py` (`dispute`); `.hooks/capture_fresh.py` (`screen_neutral`, one owner for every reader of a capture's commit).
Same cause: `look_first` is read by `not_ready`, the local start of `host_review` and `ship_status.steps_left` (the look step stays open until look is clean). Every reader of carried look records (`ui_proof.look_problem`, `local_ui_proof._local_look_problem`, `native_ui.backing_record_is_web`, `ship_evidence`) passes only a `clean` record, so a carried findings record never backs a head. Every capture reader goes through `capture_current`, `not_current_reason` or `screen_dirty`, which all ask `screen_neutral`.
Single source: `DESIGN.md` feeds the capture measures (`ui_tokens.design_scale`), so it stays a capture input; `UI-LIBRARY.md` stays one too, as the he-ship rule line states.

## Decisions + authorization

Blockers: None
Decision: the `[findings]` case of `tests/test_look_carry.py::test_a_look_record_does_not_carry_when_one_reviewer_input_changed` asserts the opposite of #996 and is replaced. What it protected, that a findings record never backs a head as clean, is held by the ship and pre-push refusal tests.
Decision: the README cases of `tests/test_capture_freshness.py` (dirty flag and build input) assert the opposite of #996 and move to the new Markdown tests; a Markdown file inside a `ui_paths` root takes their place.
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11)

## Acceptance + steps

- [ ] A Markdown file outside every ui_paths root keeps the capture current
- [ ] A Markdown file inside a ui_paths root, DESIGN.md and UI-LIBRARY.md still make the capture stale
- [ ] A look record with findings and a settled dispute carries across a README-only commit
- [ ] `look --dispute` at the new head reads the carried record
- [ ] A findings record does not carry when its capture does not count at the new head
- [ ] A screen-changing branch with no clean look record starts its review and prints that look must still pass
- [ ] Ship and the pre-push check still refuse a head with no clean look record
- [ ] The challenge and he-ship rule lines state the new order and carry rules
- [ ] Logic: the Stop hook and the pre-push carry take the same time on paths that did not change

## Baseline + execution

Result: Pending
Evidence: Base develop `38e253f67`.
Execution: one builder; plan, then for each fix a failing test commit and the fix commit: `screen_neutral`, then `carried_record` and the dispute read, then the challenge start; then the rule text, its Reader and its agent case.

## Risks + recovery

Markdown that a site renders from a folder outside every `ui_paths` root (a blog's `posts/` folder) now keeps a capture current, so a picture of an older post text can back the PR. `plans.is_documentation` owns the docs-versus-site-content rule, but it needs the owner language from the gate packages, which `screen_neutral` does not have. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — agent tool commands and check rules with no user journey; the tests drive the real commands and refusal paths.
Real service: N/A — the change calls no outside service.

Delivery target: Merge
Delivery: Pending — required remote proof.
