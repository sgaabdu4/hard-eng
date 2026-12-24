# The settings table and the test helpers after the fallow 4.0.0 release

Status: Complete

## Outcome + scope

The tests gate on `develop` passes again after the fallow 4.0.0 release: the settings table classes the 16 `duplication` settings of fallow 4, the test of the newest fallow reads `fallow config show`, and the fallow and deno test helpers install the pinned version, not the newest release (#1856); non-goals: no fallow pin move, no change to the commands of the switch-off reader, no change to a project's config.
Journeys: N/A — no person uses a screen here; the change is a settings table and test helpers.

## Sources + coverage

Sources: issue #1856 with its comment, read in full.
Reviewer: N/A — one small source, an issue of this session with one comment.
Deliverables: None

- `fallow config show` in the test of the newest fallow: In scope — the test of the newest fallow runs the command that fallow 4 accepts
- Class the 16 `duplication.*` settings as their `duplicates.*` copies: In scope — every setting that fallow 4.0.0 prints has a class
- Keep the `duplicates.*` classes while the pin is on 3.x: In scope — every setting that fallow 3.59.1 prints keeps its class
- The reader tests run the pinned fallow, not the newest release (#1856 comment, "Correction"): In scope — the reader tests run the pinned fallow
- `fallow config show` and `fallow project info` in `.hooks/fallow_resolved.py`: Proposal — they stay for the fallow pin move to 4.x, because the reader runs only the pinned 3.59.1 and the new forms serve no present need; yes — user, AGENTS.md, "Optional improvements + extra infra only on explicit request; never for robustness/best practice/future needs"
- The empty reason when fallow 4 prints its error on stdout (#1856 comment): Proposal — it stays for the fallow pin move to 4.x, because the pinned 3.59.1 is the only fallow that the reader runs; yes — user, AGENTS.md, "Optional improvements + extra infra only on explicit request; never for robustness/best practice/future needs"

## Repository context

Owners: `.hooks/fallow_table.py` (`FALLOW_KEYS`, the class of each setting that fallow prints); `tests/test_settings_tables.py` (the test of the newest fallow, by design: a new setting fails Hard Eng's own check before a project meets it); `tests/test_fallow_resolved.py` (`need_fallow`); `tests/test_deno.py` (`_ensure_deno`); `.hooks/tool_setup.py` (`package_spec`, the pinned package name).
Same cause: The cause is a test helper that installs the newest release of a pinned tool, so an outside release changes the result of a test. Searched `tests/` for `@latest` installs: `need_fallow` (fixed), `_ensure_deno` and its copy `_deno_bin` (merged, then fixed); the `uvx ruff@latest` and `bunx fallow@latest` settings tests float by design; the other `@latest` lines are command text or fake tools, not installs.
Single source: `TOOL_VERSIONS` in `.hooks/tool_setup.py` owns each pinned version, and `package_spec` names it; the helpers now call `package_spec`. `DUPLICATION` in `.hooks/fallow_table.py` owns the classes of the two names of one settings group. The copy `_deno_bin` in `tests/test_deno_guards.py` is merged into `_ensure_deno`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the scheduled task says "New findings from a new tool version on Hard Eng's own code: fix the code in its own commit first" and the user's rules say "Fix problems you find mid-task in this session" (scheduled task prompt and user rules, this session).

## Acceptance + steps

- [x] Regression: every setting that fallow 4.0.0 prints has a class → `tests/test_settings_tables.py::test_every_setting_that_fallow_4_prints_has_a_class` fails before the table change with the 16 `duplication.*` keys and passes after it; fixed file `.hooks/fallow_table.py`
- [x] Logic: the test of the newest fallow runs the command that fallow 4 accepts → `tests/test_settings_tables.py::test_every_setting_that_fallow_prints_has_a_class`
- [x] Logic: every setting that fallow 3.59.1 prints keeps its class → `tests/test_settings_tables.py::test_every_setting_that_fallow_prints_has_a_class`
- [x] Logic: the reader tests run the pinned fallow → `tests/test_fallow_resolved.py::test_a_fallow_config_that_keeps_every_check_passes`
- [x] Logic: the deno tests run the pinned deno → `tests/test_deno_guards.py::test_real_deno_parity_for_gitignore_checkjs_and_v8_flags`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`3519891d89`), CI run 51532720627 failed `tests/test_settings_tables.py::test_every_setting_that_fallow_prints_has_a_class` with `bunx fallow@latest config` exit 2, three minutes after fallow 4.0.0 came out. Locally the test passes on `develop`, because bun here holds releases back two days. With the fallow 4.0.0 binary first on PATH, the 11 fallow test files on `develop` gave `47 failed, 614 passed`.
Execution: Single builder. Plan first, then the failing test, then the table and helper fix, then the merge of the deno helper copy, then its pin, each its own commit; then `check`, hook work, `challenge` and the PR into `develop`.

## Risks + recovery

The settings test of the newest fallow still floats by design, so a later fallow release can fail it again; that failure is its purpose. Recovery: revert the commits of this PR on `develop`.

## ux_reference

N/A — no screen changes; the change is a settings table and test helpers.

## Verification

Result: Passed
Evidence: The new test failed before the table change (`1 failed`, the 16 `duplication.*` keys) and passed after it. The fallow 4.0.0 `config show` output and the 3.59.1 `config` output have no setting without a class (65 and 67 settings; 2 of 2 inputs agree with the table). `fallow config show` exits 0 on both 3.59.1 and 4.0.0, with and without `-c`. `tests/test_settings_tables.py` gave `17 passed`. The 11 fallow test files, with `need_fallow` installing `npm:fallow@3.59.1`, gave `1 failed, 661 passed`; the failure, `tests/test_hook_work_names.py::test_pre_push_groups_project_imports_but_keeps_literal_reads`, also fails on `develop` on this Mac and passes in CI. The deno test files gave `38 passed`. `check --base origin/develop`: no gate failed; performance, tests and security run in CI. Not checked here: the deno install path of `_ensure_deno`, because deno 2.9.9 is on PATH on this Mac; CI runs it.
E2E: N/A — no user journey; a settings table and test helpers change.
Real service: N/A — no outside service call changes.
AI calls: N/A — no AI or paid-media calls.
Retro: Escaped bug — fallow 4.0.0 came out after the last PR passed, and the test of the newest fallow failed on `develop` as designed; prevention `tests/test_settings_tables.py::test_every_setting_that_fallow_4_prints_has_a_class`, and the helpers install the pinned version. The issue first said the helper waits for the release age — wrong; Hard Eng sets none, corrected in the issue comment.

Delivery target: Merge
Delivery: Pending — required remote proof.
