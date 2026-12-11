# A browser run never reads the native agent-browser file as a script

Status: Build

## Outcome + scope

The agent-browser launcher is a script that, on its first run, points its own bin entry at the native program. A run that started on the script entry while another run swapped it reads the native program as a script, and Bun prints its first bytes; the decode of that output then fails with "can't decode byte 0xcf in position 4". `ensure_tool` now makes that first run inside its install lock, so the swap is done before any parallel run starts. Output of agent-browser is read with bad bytes replaced, so a later fault names agent-browser and its message instead of a bare decode error. Non-goal: a change to agent-browser itself.

## Sources + coverage

Sources: hard-eng issue #1130, read in full; it has no comments.
Reviewer: N/A — one source.
Deliverables: None

- Find the decode site: In scope — the agent-browser output read in `run_tool` and `limit_sessions`; Bun running a native file prints "1 | " and then the file's first bytes, and a thin arm64 native file starts with 0xcf
- Fix the cause: In scope — A first agent-browser run links the native program inside the install lock
- Make a later decode fault traceable: In scope — Binary agent-browser output gives an agent-browser message, not a decode error
- Test: the real cause as a failing test first: In scope — both tests fail before the fix

## Repository context

Owners: `browser.ensure_tool` installs agent-browser under its lock; `browser_engine` holds the install helpers; `browser.run_tool` and `browser.limit_sessions` run agent-browser.
Same cause: the launcher links itself on first use (`scripts/link-native.js` in agent-browser 0.45.0), outside any Hard Eng lock.
Single source: the bin entry PATH finds; it is a script only until its first run.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec: fix the open faults and make the checks deterministic.

## Acceptance + steps

- [x] A first agent-browser run links the native program inside the install lock → `tests/test_browser_launcher.py::test_ensure_tool_links_the_native_program_before_any_run`: failed first (the entry still pointed at the script), passes after the fix.
- [x] Binary agent-browser output gives an agent-browser message, not a decode error → `tests/test_browser_launcher.py::test_binary_tool_output_names_the_tool`: failed first with the issue's exact message ("can't decode byte 0xcf in position 4"), passes after the fix.

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, origin/develop fce86eb42: release PR 1155 passed all its CI checks, and the Complete check passed on its branch.
Execution: The task owner, this session.

## Risks + recovery

A bin entry that is still the script costs one more agent-browser start, once per install. An entry that is already native costs one path lookup. Undo: revert the commits.

## ux_reference

N/A — no visible UI; how a browser command starts agent-browser.

## Verification

Result: Pending
Evidence: 16 test files that name the browser engine, `ensure_tool`, `run_tool` or `limit_sessions`: 275 passed. The real-browser files `test_ui_quality.py`, `test_browser_hover.py` and `test_browser_fixed_bars.py`: 86 passed. Semgrep on `browser.py` and `browser_engine.py`: 0 findings.
E2E: N/A — the race needs two runs at the first use of a new install; the tests prove the link is made under the lock with a fake launcher.
Real service: N/A — no outside service is called.
AI calls: N/A — no model runs.
Retro: N/A — first time this cause is found.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
