# First-party names come from the hook folder

Status: Complete

## Outcome + scope

The `declarations` gate passes `.hooks` and `.agents/starters/python` to deptry as extra roots, and the hand-kept `known_first_party` list leaves `pyproject.toml`. Deptry then finds each hook module itself. A new hook module needs no `pyproject.toml` edit, so it no longer causes a rebase conflict, a review rerun or a CI rerun. Non-goals: changing deptry rules, the ignore list, or the gates of installed projects.
Journeys: N/A — gate configuration, no user-facing app UI.

## Sources + coverage

Sources: the Slice 0 row in the speed-harness plan (copied in full to the coordinator's `slice0-row.md`), and the coordinator message of 14 Dec 2026 that starts this task. Both read in full.
Reviewer: N/A — one gate command and one config table; independent review checks the full diff.
Deliverables: None

- Slice 0 row, the gate passes `.hooks` and `.agents/starters/python` as roots: In scope — A new hook module imported by a test and by another hook module passes the declarations gate with no `pyproject.toml` edit
- Slice 0 row, the gate still checks imports inside `.hooks`: In scope — An undeclared third-party import inside `.hooks` still fails the gate
- Slice 0 row, remove the `known_first_party` list: In scope — The list leaves `pyproject.toml` and the gate passes on the repository
- Slice 0 row, projection of no rebase conflict: In scope — Two branches made after this change that each add a hook module rebase together with no `pyproject.toml` conflict
- `AGENTS.override.md:17`, hook-entry work budget (`hook_work.py`): In scope — Pre-push and Stop pass `hook_work.py` (`counts head <= base: yes`)

## Repository context

Owners: `hard-eng.gates.json` owns the `declarations` command. `pyproject.toml` owns the `[tool.deptry]` table. `.hooks/python_dead_code.py` already reads several roots from a deptry command. Installed projects have no hand list: `.hooks/python_setup.py` `known_first_party` writes `--known-first-party` flags from the folder names of a `src` layout, so the root fix has nothing to change there.
Same cause: N/A — the list was never derived from the folder; every new hook module needed a hand edit, and the same one-line list caused the conflicts.
Single source: The hook folder is the one source of hook module names.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — coordinator task of 14 Dec 2026, "remove the hand-kept `known_first_party` list from pyproject.toml".

Decision: Pass the two extra roots in the gate command, because deptry takes every module in a root as first-party. Keep the Python starter's module `main` first-party through its root, so the list has no remaining entry.

## Acceptance + steps

- [x] Logic: A new hook module imported by a test and by another hook module passes the declarations gate with no `pyproject.toml` edit → `tests/test_deptry_roots.py::test_a_new_hooks_module_needs_no_pyproject_edit`
- [x] Logic: An undeclared third-party import inside `.hooks` still fails the gate → `tests/test_deptry_roots.py::test_an_undeclared_import_inside_hooks_fails_the_gate`
- [x] Logic: The list leaves `pyproject.toml` and the gate passes on the repository → N/A — measured by running the real `declarations` command on this checkout
- [x] Logic: Two branches made after this change that each add a hook module rebase together with no `pyproject.toml` conflict → N/A — measured in throwaway clones
- [x] Logic: Pre-push and Stop pass `hook_work.py` (`counts head <= base: yes`) → N/A — measured with `hook_work.py --base origin/develop`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`ca0e91854`), the declarations gate passes and takes 1.40 s and 1.51 s over two runs. The hook modules appear in the hand list in `pyproject.toml`. The new module test fails there with `DEP001 'fresh_hook' imported but missing from the dependency definitions`, and the undeclared-import test passes.
Execution: Single branch `fix/first-party-roots` from `origin/develop` (`ca0e91854`). The red test commit comes before the fix.

Review declined: hard-eng.gates.json:30 Files under `.hooks` and the starter are scanned twice :: Deptry applies its exclude patterns to explicit roots too. Excluding the two folders from the `.` scan dropped the run to 18 files and skipped the roots. Repeat visits cost no measurable time in eight runs each way.

Review declined: tests/test_python_dead_code.py:305 tests/test_deptry_roots.py:52 features/test-speed/PLAN.md:39 Restored test duplicates the behavioral test :: An older plan cites that test by name. Deleting it needs an edit to that plan, and an edit makes the old plan face the Same cause rule, which its weights-file fix cannot meet without a false Regression row. The test stays small, and it also blocks a hand list from returning.

## Risks + recovery

Extra roots could make deptry report new findings in `.hooks` or the starter. Run the real gate on this checkout. Revert the gate command and restore the list if it does.

## ux_reference

N/A — no visual or screen changes; gate configuration only.

## Verification

Result: Passed
Evidence: The new module test failed on the pre-fix tree with `DEP001 'fresh_hook' imported but missing from the dependency definitions`, and passes with the fix. The undeclared-import test passes before and after, so it guards the roots against hiding `.hooks` imports. The real command `deptry . .hooks .agents/starters/python` reports no issue on this checkout and scans 604 files. 271 focused tests passed in the tests for the new gate, dead code, greenfield, gate hygiene, pre-push speed and Python setup. One old test read the removed list. It keeps its name, which an older plan cites, and now checks that the gate names the `.hooks` root and that no hand list returns.
Gate time: Before, eight runs took 1.40 s to 3.49 s with a median near 1.9 s. After, eight runs took 1.41 s to 2.76 s with a median near 1.9 s. The machine was busy, and the change adds no clear time.
Rebase proof: In a throwaway clone of this head, two branches each added a hook module and a test that imports it, with no `pyproject.toml` edit. Rebasing one onto the other gave no conflict, and the real gate passed on the result (608 files). The old workflow on the old base, where each branch adds its name to the list, stopped with a conflict in `pyproject.toml`. A branch made before this change that adds its name to the deleted list still conflicts once on its first rebase; it drops that line and the conflict does not return.
Hook measurement: Against `ca0e91854`, pre-push, session and guard read "counts head <= base: yes" with CPU inside the control band. Stop read the same on a temporary clone with a real change, over four passes. No entry grew in wall time.
Installed projects: `python_setup.known_first_party` writes `--known-first-party` flags from the folder names of a `src` layout, so no hand list exists there and no change is needed.
E2E: N/A — gate configuration.
Real service: N/A — no external service called.
AI calls: N/A — no AI calls.
Retro: The first plan guess said the gate skipped `.hooks` before. It did not: deptry already scanned `.hooks`, and what failed was the missing first-party name. The roots fix that cause.

Delivery target: Merge
Delivery: Pending — required remote proof.
