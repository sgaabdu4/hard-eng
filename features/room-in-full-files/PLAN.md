# Room in the reader of project files

Status: Complete

## Outcome + scope

`.hooks/project_files.py` has room again for the batches that follow, with no result changed, no limit raised and no hook slower. Non-goals: a new check or option, and the two full rule texts, which get room in the change of the rule texts.
Journeys: N/A — agents and maintainers read these files; no person uses a screen or a message channel here.

## Sources + coverage

Sources: the coordinator's message of 23 Dec 2026 that asks for this change, read in full.
Reviewer: N/A — one short source.
Deliverables: None

- "splitting the code file along a real boundary": In scope — the code that writes JSON in a project's layout has its own module, and each caller gives the same result

## Repository context

Owners: `.hooks/project_files.py`, new `.hooks/json_layout.py`; the import in `tests/test_json_layout.py`, callers `.hooks/gate_config.py`, `.hooks/untrusted_input.py` and `.hooks/update_gates.py`.
Same cause: N/A — no fault is fixed.
Single source: the JSON layout writer lives only in `.hooks/json_layout.py`. `.hooks/untrusted_input.py` held a second copy of the trailing comma pattern; it is removed.

## Decisions + authorization

Blockers: None
Authority: Autonomous — the coordinator's message authorizes local commits and checks on this branch; the coordinator owns review, push and delivery.

- Boundary in the code: `project_files.py` reads project files. Its last part, about 70 lines, writes JSON in the layout of the project's Biome config. Only a write needs it, so each caller loads it at that point, and no hook loads one more module.
- Order: this branch stands on batches 91, 90 and 87, so the rule texts can follow on one line of history.

## Acceptance + steps

- [x] Logic: the code that writes JSON in a project's layout has its own module, and each caller gives the same result → `tests/test_json_layout.py::test_the_root_formatter_overrides_the_extended_one` and `tests/test_biome_entries.py::test_the_biome_edit_takes_its_layout_from_the_extended_file`
- [x] Logic: each hook does no more work than before → N/A — `hook_work.py` against the base; Verification gives its counts

## Baseline + execution

Result: Passed
Evidence: On the start commit, `project_files.py` has 973 of 1,000 lines. The static, quick and rest runs of that commit passed, but for `source-freshness`, which cannot reach its hosts from this machine.
Execution: One builder; one commit for the code.

## Risks + recovery

An open branch that edits a moved function gets a merge conflict there; its edit goes into the new module. Recovery: revert the commit.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On 24 Dec 2026, on `60ac003be` as the base, with batches 91, 90 and 87 below it: the 35 test files that name the moved functions or the rule files gave 1,977 passed and 4 failed. Three of the 4 fail on `develop` on this machine too (one in `tests/test_pr_text_local.py`, two in `tests/test_push_text_checks.py`); the fourth quoted a rule text that lands later, and passes now. Static and quick passed; rest failed only at `source-freshness` (HTTP 403). `hook_work.py` gave counts at or under the base and CPU inside the band for five entries. `project_files.py` has 905 lines.
E2E: N/A — no user journey.
Real service: N/A — no outside service is called.
AI calls: N/A — no model call.
Retro: No fault on the base branch; the file limit asked for the split. No rule text and no new check.

Delivery target: Merge
Delivery: Pending — the coordinator pushes the branch, opens the PR and lands it.
