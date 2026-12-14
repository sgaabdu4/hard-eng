# First-party names come from the hook folder

Status: Building

## Outcome + scope

The `declarations` gate passes `.hooks` and `.agents/starters/python` to deptry as extra roots, and the hand-kept `known_first_party` list leaves `pyproject.toml`. Deptry then finds each hook module itself. A new hook module needs no `pyproject.toml` edit, so it no longer causes a rebase conflict, a review rerun or a CI rerun. Non-goals: changing deptry rules, the ignore list, or the gates of installed projects.
Journeys: N/A — gate configuration, no user-facing app UI.

## Sources + coverage

Sources: the Slice 0 row in the speed-harness plan (copied in full to the coordinator's `slice0-row.md`), and the coordinator message of 14 Dec 2026 that starts this task. Both read in full.
Reviewer: N/A — one gate command and one config table; independent review checks the full diff.
Deliverables: None

- Slice 0 row, the gate passes `.hooks` and `.agents/starters/python` as roots: In scope — A new hook module imported by a test and by another hook module passes the declarations gate with no `pyproject.toml` edit
- Slice 0 row, the gate still checks imports inside `.hooks`: In scope — An undeclared third-party import inside `.hooks` still fails the gate
- Slice 0 row, remove the `known_first_party` list: In scope — The list leaves `pyproject.toml` and the gate still passes on the repository
- Slice 0 row, projection of no rebase conflict: In scope — Two recent branches that each added a hook module rebase onto this head with no `pyproject.toml` conflict
- Message of 14 Dec, installed projects get the same list: Later — coordinator — Authority: "Keep external or unsupported acceptance gaps explicit." (AGENTS.override.md) `python_setup.known_first_party` writes `--known-first-party` flags for installed `src` layouts from the folder names, with no hand list, so the root fix does not apply to it.
- `AGENTS.override.md:17`, hook-entry work budget (`hook_work.py`): In scope — Pre-push and Stop pass `hook_work.py` (`counts head <= base: yes`)

## Repository context

Owners: `hard-eng.gates.json` owns the `declarations` command. `pyproject.toml` owns the `[tool.deptry]` table. `.hooks/python_dead_code.py` already reads several roots from a deptry command.
Same cause: N/A — the list was never derived from the folder; every new hook module needed a hand edit, and the same one-line list caused the conflicts.
Single source: The hook folder is the one source of hook module names.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — coordinator task of 14 Dec 2026, "remove the hand-kept `known_first_party` list from pyproject.toml".

Decision: Pass the two extra roots in the gate command, because deptry takes every module in a root as first-party. Keep the Python starter's module `main` first-party through its root, so the list has no remaining entry.

## Acceptance + steps

- [ ] Logic: A new hook module imported by a test and by another hook module passes the declarations gate with no `pyproject.toml` edit → `tests/test_deptry_roots.py::test_a_new_hooks_module_needs_no_pyproject_edit`
- [ ] Logic: An undeclared third-party import inside `.hooks` still fails the gate → `tests/test_deptry_roots.py::test_an_undeclared_import_inside_hooks_fails_the_gate`
- [ ] Logic: The list leaves `pyproject.toml` and the gate passes on the repository → N/A — measured by running the real `declarations` command on this checkout
- [ ] Logic: Two recent branches that each added a hook module rebase onto this head with no `pyproject.toml` conflict → N/A — measured in throwaway clones
- [ ] Logic: Pre-push and Stop pass `hook_work.py` (`counts head <= base: yes`) → N/A — measured with `hook_work.py --base origin/develop`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`ca0e91854`), the declarations gate passes and takes 1.40 s and 1.51 s over two runs. The hook modules appear in the hand list in `pyproject.toml`. The new module test fails there with `DEP001 'fresh_hook' imported but missing from the dependency definitions`, and the undeclared-import test passes.
Execution: Single branch `fix/first-party-roots` from `origin/develop` (`ca0e91854`). The red test commit comes before the fix.

## Risks + recovery

Extra roots could make deptry report new findings in `.hooks` or the starter. Run the real gate on this checkout. Revert the gate command and restore the list if it does.

## ux_reference

N/A — no visual or screen changes; gate configuration only.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — gate configuration.
Real service: N/A — no external service called.
AI calls: N/A — no AI calls.
Retro: Pending.

Delivery target: Merge
Delivery: Pending — required remote proof.
