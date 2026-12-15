# Apply the Bun release age to new web projects

Status: Ready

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

- [ ] Regression: Each web scaffold starts with Bun's minimum release age in effect. → `tests/test_new_project.py::test_web_scaffold_reads_the_release_age_before_installing` checks what `new_project.py` passes to each scaffold.
- [ ] Each new web project keeps the minimum release age in `bunfig.toml`. → `tests/test_new_project.py::test_new_web_project_keeps_the_release_age` reads the generated config after project creation.
- [ ] OpenNext completes setup with the release-age config. → `tests/test_new_project.py::test_new_web_project_keeps_the_release_age` covers config persistence, and OpenNext completes `setup.sh --new opennext` from the local source. Check npm first and record whether the original Babel gap still exists.

## Baseline + execution

Result: Passed
Evidence: `uv run --python 3.14 --locked pytest -q tests/test_new_project.py` passed 26 tests on the starting code. The Draft check against `origin/develop` ran both secret scans and they passed. It also reported a missing Regression label in this draft, now corrected.
Execution: One builder. Commit each failing test before the shared fix. Run independent review through `challenge` after Complete.

## Risks + recovery

Scaffold tools can reject files in the destination. Give Bun a temporary config during the command and keep the project config after it succeeds. Revert the branch commits if project creation regresses.

## ux_reference

N/A — dependency resolution has no screen changes.

## Verification

Result: Pending
Evidence: Run focused tests, compare Bun's resolution with and without the setting, and run `hook_work.py` for all four entries.
E2E: Required — run OpenNext setup from the checkout and inspect its generated config.
Real service: Required — npm and GitHub: fetch the OpenNext template and resolve its dependencies during OpenNext setup.
AI calls: N/A — the scaffold change does not call AI services.
Retro: Pending.

Delivery target: PR
Delivery: Pending — GitHub checks must run on the published branch.
