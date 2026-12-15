# Apply the Bun release age to new web projects

Status: Complete

## Outcome + scope

Make Vite, Next.js and OpenNext use Hard Eng's minimum release age during scaffolding and on later Bun installs.

Journeys: N/A — this changes dependency resolution in a command-line setup.

## Sources + coverage

Sources: [Issue #1353](https://github.com/sgaabdu4/hard-eng/issues/1353), read in full.
Reviewer: N/A — one short issue.
Deliverables: None.

- Initial install: In scope — Each web scaffold starts with Bun's minimum release age in effect.
- Later installs: In scope — Each new web project keeps the minimum release age in `bunfig.toml`.

## Repository context

Owners: `new_project.py` starts the scaffolds and pins their dependencies. Bun reads `[install] minimumReleaseAge` in seconds from [bunfig.toml](https://bun.com/docs/runtime/bunfig#install-minimumreleaseage). The [Bun config search](https://bun.com/docs/runtime/bunfig#global-vs-local) lets the scaffold read the setting before its destination contains project files.
Same cause: The earlier Next.js fix `b1ce4d884` helped by skipping the scaffold's install. The search of `setup.sh`, `setup.py`, `.hooks` and `new_project.py` found three web scaffold commands. The same setting covers Vite, Next.js and OpenNext.
Single source: `.hooks/tool_setup.py` owns `RELEASE_AGE_SECONDS`. The scaffold config and kept project config use that value. The later `bun update` already uses it.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous implementation, test-first commits and a PR to `develop` for issue #1353 are authorized in the task brief.

## Acceptance + steps

- [x] Regression: Each web scaffold starts with Bun's minimum release age in effect. → `tests/test_new_project.py::test_web_scaffold_reads_the_release_age_before_installing` checks what `new_project.py` passes to each scaffold.
- [x] Each new web project keeps the minimum release age in `bunfig.toml`. → `tests/test_new_project.py::test_new_web_project_keeps_the_release_age` reads the generated config after project creation.
- [x] OpenNext completes setup with the release-age config. → `tests/test_new_project.py::test_new_web_project_keeps_the_release_age` covers config persistence, and OpenNext completes `setup.sh --new opennext` from the local source. Check npm first and record whether the original Babel gap still exists.

## Baseline + execution

Result: Passed
Evidence: `uv run --python 3.14 --locked pytest -q tests/test_new_project.py` passed 26 tests on the starting code. The Draft check against `origin/develop` ran both secret scans and they passed. It also reported a missing Regression label in this draft, now corrected.
Execution: One builder. Commit each failing test before the shared fix. Run independent review through `challenge` after Complete.

## Risks + recovery

Scaffold tools can reject files in the destination. Give Bun a temporary config during the command and keep the project config after it succeeds. Revert the branch commits if project creation regresses.

## ux_reference

N/A — dependency resolution has no screen changes.

## Verification

Result: Passed
Evidence: Both new tests failed before the fix on all three web stacks. The focused suite passed 32 tests after the fix. In a local registry fixture Bun reproduced the missing dependency without the age, and locked the older version with either config location. Both config locations matched the documented behavior. Ruff format, Ruff lint and `hot-paths new_project.py` passed.
E2E: Passed — Local OpenNext setup exited successfully. Git tracked `bunfig.toml` with the configured age of 172800 seconds. The temporary project was removed.
Real service: Passed — npm and GitHub: OpenNext setup fetched its template and resolved dependencies. npm already served `@babel/helpers` 7.29.20, so the missing-release case was checked with the local registry fixture.
AI calls: N/A — the scaffold change does not call AI services.
Retro: The scaffold tests cover the missed release-age checks. The plan declarations and Python test environment were corrected before Complete. The all-gates local attempt reached the 30-minute test limit at 50%. The repository's existing policy assigns the full suite to sharded CI.

Delivery target: PR
Delivery: Pending — GitHub checks must run on the published branch.
