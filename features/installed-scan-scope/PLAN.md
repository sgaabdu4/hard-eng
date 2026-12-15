# Scope installed project scans

Status: Ready

## Outcome + scope

Scope whole-project checks to project files in an installed project. Preserve Hard Eng's source checks and the installer’s local-edit refusal.
Journeys: N/A — repository hook scan logic.

## Sources + coverage

Sources: Hard Eng issue #1357, read in full.
Reviewer: N/A — one short issue.
Deliverables: None.

- Installed and source coverage: In scope — Skip installed paths in whole-project scans and preserve source and project coverage
- Shared prefixes: In scope — Keep one owner for the installed prefixes
- Local edit: In scope — An installed file edited locally still triggers the install refusal
- Hook cost: In scope — Stop and pre-push make fewer calls and every entry stays within its budget

## Repository context

Owners: `.hooks/project_files.py` owns project paths. `.hooks/whole_project.py` and `.hooks/requirement_registry.py` own the scans. Setup and update own installed file integrity.
Same cause: #1357. The comment pre-scan speed fix in `features/fold-barriers/PLAN.md` helped each pre-push run, but its file list still includes installed files. The installed standard case also exposed file-name matching and registry ID and copy scans of the same files.
Single source: Move the identical prefix definitions from comments, formal gates, property-test guards, SQL invariants, UI rules and text walls to `.hooks/project_files.py` and update their readers. The existing install record signals an installed project.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Implement and commit locally under the issue #1357 brief. The coordinator owns push, PR and merge.

## Acceptance + steps

- [ ] Regression: Skip installed paths in whole-project scans and preserve source and project coverage (#1357) through `tests/test_strict_refusals.py::test_whole_project_scans_scope_installed_files`, `tests/test_requirements.py::test_registry_scans_scope_installed_files`, `.hooks/whole_project.py` and `.hooks/requirement_registry.py`.
- [ ] Logic: Keep one owner for the installed prefixes (#1357). Inspect the ownership diff and run the affected tests.
- [ ] Logic: An installed file edited locally still triggers the install refusal (#1357). Run `tests/test_update_refusal_steps.py::test_already_differs_names_no_update_commit`.
- [ ] Logic: Stop and pre-push make fewer calls and every entry stays within its budget (#1357). Run `uv run python hook_work.py --base origin/develop`.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop` passed the file and history secret scans on the unchanged branch. The installed standard case profiles counted 281 owner-prefixed requirement lines and 276 owner-prefixed Markdown opens per entry. Pre-push also opened 653 owner-prefixed text files and sent 299 to the comment block pre-scan.
Execution: Run and commit the failing assertions first. Consolidate the prefix definitions in a separate commit, then fix the scan inputs. Run focused checks, the hook measurement, the Complete check and the independent challenge.

## Risks + recovery

Keep the full file list for project links and keep dedicated checks for project skills and plugin settings.

## ux_reference

N/A — no visual interface changes.

## Verification

Result: Pending
Evidence: Pending.
E2E: Required — Run the actual Stop and pre-push hooks on the installed standard case.
Real service: N/A — the changed scans call no outside service.
AI calls: N/A — the scans make no AI calls.

Delivery target: Merge
Delivery: Pending — push and CI review before merge into develop.
