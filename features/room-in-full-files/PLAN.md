# Room in three files that are at their size limit

Status: Draft

## Outcome + scope

`requirements.md`, `checks.md` and `.hooks/project_files.py` have room again for the batches that follow, with no rule lost, no limit raised and no hook slower. Non-goals: a new rule, a changed rule, a new check or option, and shorter wording of a rule.
Journeys: N/A — agents and maintainers read these files; no person uses a screen or a message channel here.

## Sources + coverage

Sources: the coordinator's message of 23 Dec 2026 that asks for this change, read in full.
Reviewer: N/A — one short source.
Deliverables: None

- "removing repeated text": In scope — each moved sentence stays word for word, and the one repeated sentence of `requirements.md` keeps its fuller copy
- "splitting the code file along a real boundary": In scope — the code that writes JSON in a project's layout has its own module, and each caller gives the same result
- "with no rule lost and no limit raised": In scope — each moved sentence stays word for word, and the one repeated sentence of `requirements.md` keeps its fuller copy

## Repository context

Owners: `.agents/skills/he/references/requirements.md`, new `real-service-run.md` beside it; `.agents/skills/he-ship/references/checks.md`, new `push-checks.md` beside it; `.hooks/project_files.py`, new `.hooks/json_layout.py`; callers `.hooks/gate_config.py`, `.hooks/untrusted_input.py` and `.hooks/update_gates.py`.
Same cause: N/A — no fault is fixed. The registry already keeps three long rules in their own files (`switch-offs.md`, `ui-source.md`, `env-config.md`); this change uses the same form.
Single source: the rule text of HE-REAL-SERVICE-RUN lives only in `real-service-run.md`, and the text on `shipping.pre_push_checks` only in `push-checks.md`; each old place holds one link. `.hooks/untrusted_input.py` held a second copy of the trailing comma pattern; it is removed.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the coordinator's message authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

- Boundary in the code: `project_files.py` reads project files. Its last part, about 70 lines, writes JSON in the layout of the project's Biome config. Only a write needs it, so each caller loads it at that point, and no hook loads one more module.
- Order: this branch stands on batches 91, 90 and 87, because they change the same two texts.

## Acceptance + steps

- [ ] Logic: each moved sentence stays word for word, and the one repeated sentence of `requirements.md` keeps its fuller copy → N/A — a one-time comparison of the old and the new text; Verification gives its result
- [ ] Logic: the code that writes JSON in a project's layout has its own module, and each caller gives the same result → `tests/test_biome_entries.py::test_jsonc_config_reads_comments_and_commas`, `tests/test_untrusted_input.py`
- [ ] Logic: each hook does no more work than before → N/A — `hook_work.py` against the base; Verification gives its counts

## Baseline + execution

Result: Passed
Evidence: On the start commit, `requirements.md` has 36,000 of 36,000 bytes, `checks.md` 35,975 of 36,000 and `project_files.py` 973 of 1,000 lines. The static, quick and rest runs of that commit passed, but for `source-freshness`, which cannot reach its hosts from this machine.
Execution: One builder; one commit for the code, one for the texts.

## Risks + recovery

A reader of HE-REAL-SERVICE-RUN opens one more file. The entry says when, and links it. An open branch that edits a moved sentence gets a merge conflict there; its edit goes into the new file. Recovery: revert the two commits.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR and lands it.
