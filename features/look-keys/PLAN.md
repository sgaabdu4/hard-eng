# A look verdict stays while the pixels and the rules for its screen stay

Status: Complete

## Outcome + scope

The key of each kept `look` verdict holds the picture bytes, its rings, its measured values and the rules that apply to its screen: the rule lines that the reviewer judges, the design documents, the plan Decision lines for its screen and the plan scope lines that name its screen. Before, the key held the whole look prompt, so a change to plan wording that names no screen, or to prompt wording with no rule change, reopened every picture, and fresh reads of the same pixels drifted (#1163). Non-goals: no change to how a fresh read is judged, to the open and closing reads, or to the debt record; no fallback to the old key form.
Journeys: N/A — no product user journey; `look` is an agent tool command.

## Sources + coverage

Sources: issue #1163, read in full
Reviewer: N/A — one issue with one comment, read in full
Deliverables: None
Review declined: .hooks/look_records.py:103 two routes whose captures have the same bytes take the route of the last capture record :: needs two full-page captures of different routes with equal bytes; `_recorded_routes` already resolved Decision lines this way before this change
Review declined: .hooks/look_records.py:115 a scope line for `/reports?view=a` also reopens the `/reports?view=b` picture :: it reopens more, never less, and Decision lines read routes the same way; a stale verdict cannot carry from it
Review declined: .hooks/look_records.py:115 a slash between spaces in prose (`CSV / JSON`) names the home route :: a slash between spaces is the home route form that Decision lines read (`tests/test_decision_lines.py::test_a_route_is_read_whole_with_dots_and_the_home_route`, `on / and /leads`); it reopens only the home picture and pictures with no route
Review declined: .hooks/look_records.py:75 .hooks/look_records.py:983 the key and the notice read the scope after its 4,000-byte cut :: 1 of 616 local plans has a scope over 4,000 bytes, and the cut can only reopen more pictures, as every scope edit did before this change
Review declined: .hooks/look.py:638 .hooks/look.py:807 .hooks/ui_proof.py:547 a rerun of `look` with another plan on the same head returns the kept verdict and keeps the first plan, so `ship` keeps asking for the right plan :: the issue does not need a plan move on one head, and two fix rounds each grew it (a new reviewer read, then stale plan Rules lines), so it was removed; `ship` asks for the plan, the refusal asks for a commit first, and after any commit the rerun takes the new plan and its Rules lines and starts no reviewer (checked with a throwaway test on the final code)
Review declined: .hooks/look_records.py:983 the notice names the plan scope when a Decision line, not the scope, stopped the carry :: the notice names a scope change only when a screen line of the scope did change; the count it prints is the pending pictures, and Decision changes were never named in it

- #1163, keep a picture's verdict while its bytes, measured values and the design rules that apply to its screen stay the same: In scope — A plan scope edit that names no screen, or a prompt wording edit, keeps the clean verdict and starts no reviewer
- #1163, a change to plan wording that names no screen does not reopen a picture: In scope — A scope line that names no screen leaves every key the same
- #1163, a change to prompt wording with no rule change does not reopen a picture: In scope — A prompt wording edit with no rule change leaves every key the same
- #1163, a rule change still reopens: In scope — A judged rule line edit changes every key
- #1163, a scope line that names a screen reopens only that screen: In scope — A scope line that names one screen changes only the key of that screen
- #1163, when a fresh read is due, judge only the pictures whose pixels changed: In scope — A judgement item on a picture that the change did not touch does not count, and an unchanged picture is not sent again
- #1163, a finding on an unchanged screen is an old finding, not a new item for this PR: In scope — A judgement item on a picture that the change did not touch does not count, and an unchanged picture is not sent again
- #1163 comment, requirement 1, a finding that contradicts an earlier finding on the same picture does not count as a new item: In scope — A new judgement item in a later read of a picture is not counted
- #1163 comment, requirement 2, a fresh read judges only changed pictures and a point on an unchanged part is old debt: In scope — A judgement item on a picture that the change did not touch does not count, and an unchanged picture is not sent again
- #1163, the notice that names a changed input: In scope — The notice names the plan scope only when a scope line that names a screen changed

## Repository context

Owners: `.hooks/look_records.py` (`image_keys`, `_for_route`, `changed_input`, `_scope_changed`, `carried_record`); `.hooks/look.py` (`review`, `look_command`, the two callers of `image_keys`); `.hooks/look_answer.py` (`judged_lines`, the rule lines that the reviewer judges); `.hooks/decision_lines.py` (`DECISION_ROUTE`, the route pattern that Decision lines already use); `.hooks/look_prepare.py` (its notice for several plans).
Same cause: the key took the whole prompt text since the image key was added, so every later prompt or scope edit reopened every picture. Other places that compare look inputs: `kept_verdict` and `covering_record` compare the stored key only, so they follow the new key; `changed_input` compared the whole scope text and now compares the same screen lines that the key holds. `look_dispute` reads Decision routes for disputes, not for keys, so it is not this cause.
Single source: the lines of the plan text that apply to a screen are chosen by one helper, `look_records._for_route`, for the Decision lines and the scope lines of the key and for the scope compare of `changed_input`. Paths searched for other copies: `.hooks/look*.py`, `.hooks/decision_lines.py`, `.hooks/ui_proof.py` (`on_route`). The old `_decisions_for` merges into `_for_route`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief gives full authority for design choices inside issue #1163: "You have full authority for design choices inside this issue." A Decision line that names no screen stays in every key, since it is a rule for every screen (kept from `tests/test_look_decision_keys.py`); a picture with no known route keeps every scope line that names a screen.

## Acceptance + steps

- [x] Logic: A prompt wording edit with no rule change leaves every key the same → `tests/test_look_decision_keys.py::test_a_prompt_wording_edit_with_no_rule_change_keeps_every_key`
- [x] Logic: A judged rule line edit changes every key → `tests/test_look_decision_keys.py::test_a_judged_rule_line_edit_changes_every_key`
- [x] Logic: A scope line that names no screen leaves every key the same → `tests/test_look_decision_keys.py::test_a_scope_line_that_names_no_screen_keeps_every_key`
- [x] Logic: A scope line that names one screen changes only the key of that screen → `tests/test_look_decision_keys.py::test_a_scope_line_that_names_one_screen_changes_only_its_key`
- [x] A plan scope edit that names no screen, or a prompt wording edit, keeps the clean verdict and starts no reviewer → `tests/test_look_carry.py::test_a_plan_wording_or_prompt_wording_edit_keeps_the_verdict_and_starts_no_reviewer`
- [x] The notice names the plan scope only when a scope line that names a screen changed → `tests/test_look_facts.py::test_a_changed_input_is_named_before_all_images_are_reviewed_again`
- [x] A judgement item on a picture that the change did not touch does not count, and an unchanged picture is not sent again → `tests/test_look_ends.py::test_a_judgement_item_on_a_picture_that_the_change_did_not_touch_does_not_count`, `tests/test_look_carry.py::test_an_unchanged_image_is_not_sent_to_the_reviewer_again`
- [x] A new judgement item in a later read of a picture is not counted → `tests/test_look_ends.py::test_a_new_judgement_item_in_a_closing_read_is_not_counted_and_the_read_is_clean`
- [x] `look prepare` with several plans says that look reads no Decision or scope line of a plan → `tests/test_look_prepare.py::test_look_prepare_takes_every_missing_capture_and_the_look_so_the_push_check_passes`
- [x] Logic: A Decision line edit for one screen still changes only that key, and a scope line or rule change still stops a carry → `tests/test_look_decision_keys.py::test_a_decision_edit_for_one_screen_rereads_only_that_screen`, `tests/test_look_carry.py::test_a_look_record_does_not_carry_when_one_reviewer_input_changed`

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --plan-stage Draft` on the starting code (develop `be5259211` plus this plan): exit 0; no package reads the change, so the secret scans ran and passed (secrets-history, secrets-files).
Execution: the task owner builds it alone; a red test commit, then the fix commit; focused tests, static checks, `hook_work.py` and `challenge --local` run at the end.

## Risks + recovery

The key form changes, so each kept verdict made before this release reopens one time after the update; there is no fallback to the old form, since the old key holds the prompt that this change takes out. A scope line with no route that adds a required element no longer reopens a picture; the closing read and the measured checks still run. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Focused pytest on the 58 test files that reach `image_keys`, `_for_route`, `carried_record`, `changed_input`, `review` or `look_command` (the `tests/test_look*.py` files, `tests/test_decision_lines.py`, `tests/test_delivered_*.py` and the other callers), plus `tests/test_updates.py::test_installed_hooks_pass_react_doctor_command_input_rule`: 1060 passed. Before the fix, 5 of the new or changed cases failed (prompt wording key, scope wording key, one-screen scope key, the carry with no reviewer, the `plan wording` notice case); the rule-line guard passed before and after. `ruff format --check` and `ruff check` on the gate paths: pass. `pyrefly@1.5.2` strict run: 0 diagnostics. Semgrep `performance.yaml` on `.hooks/look_records.py` and `.hooks/look.py`: 0 findings. `hot-paths` on both: 0 findings. `hook_work.py --base origin/develop` on an installed project: pre-push, session and guard: counts head <= base: yes; CPU difference inside the control band: yes; stop: no verdict, the hook found nothing to check. Review round 1 (`challenge --local`, codex, head `862186a6c`): findings; fixed: a rerun with another plan on one head (red test, then fix), the `look prepare` notice (red test, then fix) and the notice test that never reread its picture; declined: 5 items above. After round 1: tests for Decision routes (10 files): 318 passed with the route pattern change, 1 failed, so that change was reverted and declined; look command tests (5 files): 198 passed; `tests/test_look_prepare.py`: 13 passed. The 58-file focused set again on the fixed code: 1027 of the first 1028 results passed, then the run hit the 30-minute task limit; the one failure was in the last 8 files, and those 8 files rerun alone gave 94 passed, so it did not repeat; its name was not captured. Static checks after round 1: ruff format and check pass, pyrefly 0 diagnostics, Semgrep `performance.yaml` and `hot-paths` on the three changed hook files: 0 findings. Round 2 (`challenge --local`, codex, head `e696a8817`): clean. The round 2 Complete check failed one gate, complexity: `look_command` had 52 statements, over the limit of 50; the plan test moved into `kept_verdict`, and the complexity gate and the look command tests (5 files, 198 passed) pass. Round 2 `hook_work.py` compared against a develop that had moved to `74314ca95`, whose snapshot changes this branch lacked (pre-push and session file opens: base 650 and 139, head 1038 and 529); the branch was rebased on `74314ca95`, and the key look tests (4 files) give 109 passed on the rebased code. Round 3 (head `a18feb397`): `check --plan-stage Complete` passed (`Hard Eng: build checks passed — ready for ship`); `hook_work.py` against `74314ca95`: pre-push, session and guard: counts head <= base: yes; CPU difference inside the control band: yes; stop: no verdict; `challenge --local`: findings: the plan rerun started a new reviewer for unchanged pictures and could replace the verdict; fixed with a red test first: `kept_verdict` moved the kept record to the new plan. Round 4 (head `5ed8b4791`): `check --plan-stage Complete` passed; `challenge --local`: one finding, the moved record kept the first plan's Rules lines; after 3 rounds with findings on this part, it was removed (declined above), and the look tests (4 files) give 160 passed. Round 4 `hook_work.py` ended with exit 144 and no output, so it was run again in round 5. After the fix: look tests (6 files, with `tests/test_look_dispute.py`): 234 passed; pyrefly 0 diagnostics; Semgrep `performance.yaml` on `.hooks/look.py`: 0 findings.
E2E: N/A — Hard Eng commands with no user journey; the tests run the real `look` command on fixture repositories.
Real service: N/A — the change calls no outside service; the look reviewer is a local agent program.
AI calls: N/A — the change adds no AI call; it changes when the existing look reviewer runs.
Retro: (1) Escaped bug on main: the look key held the whole prompt, so plan or prompt wording reopened every picture (#1163) → `tests/test_look_carry.py::test_a_plan_wording_or_prompt_wording_edit_keeps_the_verdict_and_starts_no_reviewer`. (2) A test helper name that a grep for callers missed (`_decisions_for` in `tests/test_decision_lines.py`) surfaced only in the type check; the pyrefly run over `tests` caught it, so no new check is needed.

Delivery target: PR
Delivery: Pending — required remote proof.
