# Run the format gate of the shipped texts in the quick check

Status: Complete

## Outcome + scope

`check --quick` runs a gate whose role is `shipped-format`. In this repository that gate formats the skill texts and the installed workflow files with Biome. Before, only the full check ran it, so a text that the formatter would change passed the quick and the static check and failed first in CI. Non-goals: what the gate checks, the gates of the static check, the gate templates for projects (none of them has this role), and the copies of the gate list inside the skill source repositories.

## Sources + coverage

Sources: a failed CI run on a pull request of this repository, read in full. A one-line edit to a Markdown table in a skill text passed `check --quick` and `check --static`, and then the `shipped-format` gate failed in CI, which failed five jobs: the checks job, two new-project jobs that lint the installed texts, and the two summary jobs.
Reviewer: N/A — one role moves into one list, with one test.
Deliverables: None

- A text that the formatter would change fails the quick check: In scope — The quick check keeps the format gate of the shipped texts

## Repository context

Owners:
- `.hooks/gate_schedule.py` owns the role lists: `QUICK_ROLES` for `check --quick`, `STATIC_ROLES` for `check --static`, `READ_ONLY_ROLES` for the gates that change no file.
- `.hooks/reports.py` (`quick_groups`) picks the gates of a quick or static run by role.
- `hard-eng.gates.json` names this repository's own gates. Its `shipped-format` gate has the role `shipped-format`.

Same cause: `QUICK_ROLES` held `format`, `lint` and `format-lint`, the format roles of a project's own code. The role of the gate that formats the shipped texts was in `READ_ONLY_ROLES` only. The sibling gate `shipped-focused-tests` ran in the quick check only because its role is `focused-tests`. Searched `hard-eng.gates.json` for other gates with a role in no fast list that take under a second: none; the others are tests, scans and analysers.
Single source: the role is added to `QUICK_ROLES`. `READ_ONLY_ROLES` already takes every quick role, so its own `shipped-format` entry goes.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer asked in session for Hard Eng faults that cost time to be fixed without loosening a rule; this adds a check to the quick run.

## Acceptance + steps

- [x] The quick check keeps the format gate of the shipped texts → `tests/test_quick_check.py::test_the_quick_check_runs_the_format_gate_of_the_shipped_texts`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`0bfacfdce`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session, test first.

## Risks + recovery

- The quick check takes about 0.2 seconds longer in this repository, and in a project that names a gate with this role.
- A project whose own gate has the role `shipped-format` now runs it in the quick check too. No shipped template has such a gate.

Recovery: revert the commit on `develop`.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: the new test failed with `assert 'shipped-format' in {'secrets-files', 'shipped-focused-tests'}`. After the change it passes, and the four test files of the gate lists and the runner pass, 222 of 222. The quick check of this repository now prints `PASS shipped-format`.
E2E: N/A — no interactive journey; the test reads this repository's real gate list.
Real service: N/A — the change calls no outside service.
Retro: The quick check was defined by role names, and the gate for the shipped texts got a role of its own that nobody added to the list. A fast gate should be in the fast list by default; for a later gate with a new role, ask at once which run it belongs to.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, local `challenge`, PR to `develop`, CI, then a release to `main` with the next change.
