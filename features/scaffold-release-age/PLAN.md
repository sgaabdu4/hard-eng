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

Owners: `new_project.py` starts the scaffolds and pins their dependencies. Bun reads `[install] minimumReleaseAge` in seconds from [bunfig.toml](https://bun.com/docs/runtime/bunfig#install-minimumreleaseage). [Bun install](https://bun.com/docs/pm/cli/install#minimum-release-age) accepts an explicit config file and working directory. Web setup requires Bun 1.3.0 or later, starting with its [release-age support](https://github.com/oven-sh/bun/releases/tag/bun-v1.3.0).
Same cause: The earlier Next.js fix `b1ce4d884` helped by skipping the scaffold's install. The search of `setup.sh`, `setup.py`, `.hooks` and `new_project.py` found three web scaffold commands. The same setting covers Vite, Next.js and OpenNext.
Single source: `.hooks/tool_setup.py` owns `RELEASE_AGE_SECONDS`. The scaffold and the generated project use this value. It also supplies the existing Hard Eng freshness cutoff. Web setup uses `.hooks/freshness.py` to compare the Bun version with the supported floor.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous implementation, test-first commits and a PR to `develop` for issue #1353 are authorized in the task brief.

Review declined: new_project.py:149 Preserve the caller's stricter global release age in the generated project :: The task requires each install to use `RELEASE_AGE_SECONDS` and the new project to keep that setting. The same cutoff also keeps the project compatible with the existing Hard Eng freshness report and repair commands.

## Acceptance + steps

- [x] Regression: Each web scaffold starts with Bun's minimum release age in effect. → `tests/test_new_project.py::test_web_scaffold_reads_the_release_age_before_installing` checks the CLI install, Bun child installs and the project's first update in `new_project.py`.
- [x] OpenNext stops if its Bun shim cannot run. → `tests/test_new_project.py::test_opennext_rejects_a_nonexecutable_bun_shim` checks that `new_project.py` stops before starting the scaffold.
- [x] Each new web project keeps the minimum release age in `bunfig.toml`. → `tests/test_new_project.py::test_new_web_project_keeps_the_release_age` reads the Next.js and OpenNext configs. `tests/test_new_project.py::test_vite_starter_replaces_oxlint_and_pins_after_the_scaffold` verifies that Git commits it with a matching ignore rule.
- [x] OpenNext completes setup with the release-age config. → `tests/test_new_project.py::test_new_web_project_keeps_the_release_age` covers config persistence, and OpenNext completes `setup.sh --new opennext` from the local source. Check npm first and record whether the original Babel gap still exists.

## Baseline + execution

Result: Passed
Evidence: `uv run --python 3.14 --locked pytest -q tests/test_new_project.py` passed 26 tests on the starting code. The Draft check against `origin/develop` ran both secret scans and they passed. It also reported a missing Regression label in this draft, now corrected.
Execution: One builder. Commit each failing test before the shared fix. Run independent review through `challenge` after Complete.

## Risks + recovery

Scaffold tools can reject files in the destination. Resolve Bun from the project, then use it for the CLI install, the scaffold and the first update. Give OpenNext's nested installs an explicit config. Launch its shim once before starting OpenNext to catch execution restrictions. Revert the branch commits if project creation regresses.

## ux_reference

N/A — dependency resolution has no screen changes.

## Verification

Result: Passed
Evidence: Both new tests failed before the fix on all three web stacks. The focused suite passed 39 tests. With a local registry fixture, Bun reproduced the missing dependency without the age and chose the older version for the CLI and its child install. Bun 1.2.23 lacks the age option. Bun 1.3.0 accepted the config, inherited the launcher's registry and locked the older release in a separate workspace. Version tests cover named and numeric prereleases above and below 1.3.0. Setup reports the required version when Bun is missing. The symlink test resolves a relative tool path from the project. Linux allowed the shim launch on an executable mount and rejected it on a noexec mount. Ruff lint and focused types passed.
E2E: Passed — Local OpenNext setup exited successfully with an npm launcher setting. Git tracked `bunfig.toml` with the configured age of 172800 seconds. Vite and Next.js completed setup with Node.js absent from PATH. The temporary projects were removed.
Real service: Passed — npm and GitHub: OpenNext setup fetched its template and resolved dependencies with Bun. npm already served `@babel/helpers` 7.29.20, so the missing-release case was checked with the local registry fixture.
AI calls: N/A — the scaffold change does not call AI services.
Retro: The scaffold tests cover the missed release-age checks, inherited settings, project-local launch and ignored config. The tests require the Bun launcher for web commands and reject Bun versions without release-age support. The all-gates local attempt reached the 30-minute test limit at 50%. The repository's existing policy assigns the full suite to sharded CI.

Delivery target: Merge
Delivery: Pending — CI on the PR into `develop`, then its rebase merge, per the coordinator's ruling of 15 Dec 2026.
