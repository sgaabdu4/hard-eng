# Fewer tokens per design review and per judge run

Status: Ready

## Outcome + scope

`look` sends the reviewer fewer tokens for each UI change, and no rule gets weaker. (1) An image whose `browser measure` record at the head holds findings is not sent to the reviewer. `look` writes the code Fails for it, says so, and gives it no read, so a clean read is still needed after the fix. (2) The prompt no longer holds the parts of the design documents that code owns: the `DESIGN.md` front matter (the full check compares the token values with the token files) and `UI-LIBRARY.md` (the full check keeps screens on library parts and the index current). The reviewer gets the rest of `DESIGN.md`, and both whole files are in its folder, so it can open them to quote a line. The cite check and the design hash still use the whole text. (3) The questions that code already decides stay out of the prompt. The proof-kind table keeps Accessibility, Widths and the test rules away from the reviewer on a measured image; token values move to the full check under (2). (4) `tests/agent_checks.py --judge` keeps each calibration control result that graded as expected, by the hash of its full prompt and the client, model and effort, so a rerun with the same rubric text asks the judge only the cases whose inputs changed. (5) `browser measure` records the critique tells that computed styles show: a default sans font, a purple gradient, a coloured button glow, an italic serif headline word and four equal cards in one row. `look --critique` reports them from code and stops before the model when a target image shows one; a target with no such record keeps the tells in the prompt. Non-goals: new measure findings (another branch adds them), the measured-values section, dispute changes, non-text contrast, clipping and width parity (no recorded fact holds them).

## Sources + coverage

Sources: N/A — the request is the maintainer's builder brief for research items 4 and 10 (data: the measured look and judge costs); no other source.

## Repository context

Owners: `.hooks/look.py` (`look_command`, `review`, `prompt_for`, `design_text`), `.hooks/look_records.py` (`combined`, `owner_lines`, `code_fails`), `.hooks/ui_proof.py` (`measure_found`), `.hooks/look_critique.py`, `.hooks/ui_measure.py` (`measure_script`), `tests/agent_checks.py` (`judge_rubric`, `judge_grade`). New: `.hooks/look_design.py` (prompt excerpt), `.hooks/ui_tells.py` (tell facts and checks), `tests/judge_cache.py`.

## Decisions + authorization

- Authorization: the maintainer's builder brief; build, no push.
- Decision: the fail-fast test is the existing owner, `measure_found` findings at the head; no second rule.
- Decision: the token values and the library index leave the prompt because the full check owns them (`ui_tokens.token_findings`, `ui_whole.ui_findings_whole`); the rest of `DESIGN.md` stays because the reviewer judges it.
- Decision: a critique tell from code stops the critique before the model, as (1) does for look; the no-tell path still runs the model.

## Acceptance + steps

- [ ] An image with measure findings is not sent to the reviewer, gets the code Fails and no read; the other images are still reviewed.
- [ ] A skipped image never gets a counted pass and is not held back at a later head; an earlier reviewer Fail on that picture is still rechecked after the fix.
- [ ] A judgement item on a clean-measured image still reaches the reviewer.
- [ ] The prompt holds the `DESIGN.md` prose without front matter and no `UI-LIBRARY.md` text; the folder holds both files; the cite check accepts a quote of the front matter.
- [ ] A cached calibration control is not asked again; a changed rubric reruns its control; a misgrade and a report grade are never cached.
- [ ] A recorded tell stops the critique before the model; a target with no tells record keeps the tells in the prompt.
- [ ] Tokens before and after on the same images: one `look`, one `look --dispute`, one `look --critique`.

## Baseline + execution

Result: Passed
Evidence: 2026-12-06, on the branch base 93725ec78 in its own checkout: `uv run pytest -q tests/test_look*.py tests/test_agent_checks.py tests/test_pre_push_look.py`, 615 passed in 814 s.
Execution: One builder, this session, in one checkout.

## Risks + recovery

A reviewer that opens the whole design file on every run gives back part of the saving; the token runs measure it. Revert a commit to undo its change.

## ux_reference

N/A — no visible UI; hook and rule text only.

## Verification

Result: Pending
Evidence: Pending
