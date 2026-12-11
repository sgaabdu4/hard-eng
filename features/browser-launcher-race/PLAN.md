# A browser tool fault names agent-browser, not a bare decode error

Status: Complete

## Outcome + scope

Output of agent-browser is read with bad bytes replaced, so a fault names agent-browser and its own message instead of a bare "can't decode byte 0xcf in position 4". The cause is found but not fixed here: the agent-browser launcher is a script that, on its first run under Node, points its own bin entry at the native program. Under Bun, which Hard Eng puts first on the path as `node`, the launcher never swaps the entry. A Node run outside Hard Eng's lock can swap it while a Bun run starts, and Bun then reads the native program as a script and prints its first bytes. Non-goal: a change to agent-browser itself.

## Sources + coverage

Sources: hard-eng issue #1130 (no comments), read in full
Reviewer: N/A — one source.
Deliverables: None

- Find the decode site, the output read in `run_tool` and `limit_sessions`: In scope — Binary agent-browser output gives an agent-browser message, not a decode error
- Fix the cause: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (audit round 8 thread, 2026-11-11); ships with #974: Hard Eng starts the native program directly, so no run reads the entry and each call saves about 18 ms (22.9 ms through the Bun launcher, 4.4 ms direct); it copies the launcher's lookup, so it needs the real-tool comparison on each platform, and it changes the old-version cleanup
- Make a later decode fault traceable: In scope — Binary agent-browser output gives an agent-browser message, not a decode error
- Test: the real cause as a failing test first: In scope — failed first with the issue's exact message

## Repository context

Owners: `browser.run_tool` and `browser.limit_sessions` run agent-browser and read its output.
Same cause: the launcher links itself on its first Node run (`scripts/link-native.js` in agent-browser 0.45.0), outside any Hard Eng lock; a fresh install under Hard Eng's Bun `node` stays a script.
Single source: the two reads of agent-browser output.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec: fix the open faults and make the checks deterministic.

Review declined: .hooks/browser.py:582 .hooks/browser.py:591 tests/test_browser.py:972 a failed `session list` in the launcher race now skips the session cap for that one call instead of stopping on a decode error :: every failed listing already skipped the cap before this change (the JSON read returns at :591); the race is rare, the step's own run then reports agent-browser's message, and the direct start with #974 removes the race; the owner's standing goal says "For challenging ignore stupid niche cases" (2026-12-10).

## Acceptance + steps

- [x] Binary agent-browser output gives an agent-browser message, not a decode error → `tests/test_browser.py::test_binary_tool_output_names_the_tool`: failed first with the issue's exact message ("can't decode byte 0xcf in position 4"), passes after the fix.

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, origin/develop fce86eb42: release PR 1155 passed all its CI checks, and the Complete check passed on its branch.
Execution: The task owner, this session.

## Risks + recovery

The race stays until the direct start ships with #974; a fault from it now names agent-browser and Bun's message. A first fix that ran the launcher once under the install lock was dropped: a fresh install showed that under Bun the run does not swap the entry, so it only cost one more process start. Undo: revert the commits.

## ux_reference

N/A — no visible UI; how a browser command starts agent-browser.

## Verification

Result: Passed
Evidence: `tests/test_browser.py`, `tests/test_browser_engine.py` and `tests/test_tool_pins.py`: 80 passed. A fresh install in an empty tool folder: the bin entry stayed `agent-browser.js` after a run under Hard Eng's Bun `node`, and became the native program after one run under real Node.
E2E: N/A — the read of tool output; the race itself was not reproduced.
Real service: N/A — no outside service is called.
AI calls: N/A — no model runs.
Retro: N/A — first time this cause is found.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
