# Tool pins: move six tools, hold one Appwrite MCP server release, and give the hold list its owner

Status: Complete

## Outcome + scope

The daily `tool-pins` check passes again on the day of this change: agent-browser moves to 0.45.1, `mcp-server-appwrite` to 3.2.1, mise to 2026.12.10, osv-scanner to 2.8.0, skylos to 5.12.2 and uv to 0.13.17. Semgrep stays at 1.187.0 under its recorded hold. `mcp-server-appwrite` 3.2.3 gets a dated hold, because PyPI holds no file of it for Windows x86-64 and for musl Linux. The hold list moves to its only reader, `.hooks/tool_pins.py`. Non-goals: the ten releases that pass the 2-day age on 20 Dec; a rule in the pin check that reads the file list of a PyPI release; the scheduled job that moves pins with no person.
Journeys: N/A — no user-facing journey; tool versions in a check, one hold and three test repairs.

## Sources + coverage

Sources: N/A — the failing scheduled `tool-pins` job on `main` is the only source (run 50448169709 of 19 Dec, read in full; the six rows above); no issue and no brief.
Deliverables: None

## Repository context

Owners: `.hooks/tool_setup.py` (`TOOL_VERSIONS`); `.hooks/tool_pins.py` (`pin_check`, `move_pins`, and now `TOOL_HOLDS`); `.hooks/dependency_bump.py` (the local bump command); `.github/hard-eng.yml`, `.github/workflows/hard-eng.yml`, `.github/workflows/canary.yml` (the mise and uv lines that `move_pins` moves); `tests/test_parallel_installs.py`, `tests/test_tool_setup.py`, `tests/test_tool_pins.py`.
Same cause: N/A — a pin move fixes no code bug in Hard Eng. Three tests failed for faults of their own when the pins moved or on a second machine; each repair is a Decision below, and a search of `tests/` for the six old versions found no other test that fails.
Single source: each version has one owner, `TOOL_VERSIONS`; `move_pins` writes the table and every workflow line in one step. A search of `.hooks`, `tests`, `.agents` and `docs` for `TOOL_HOLDS` found two readers: `.hooks/tool_pins.py` and `tests/test_tool_pins.py`. Tool setup did not read the list, so the list moves to the pin check and no second name stays in `.hooks/tool_setup.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); a failed scheduled job on `main` is repaired on the day it is seen.
Decision: the six pins move with the local bump command (`.hooks/dependency_bump.py bump`), not by hand, so the table and the 16 workflow lines move together.
Decision: `mcp-server-appwrite` moves to 3.2.1 with no caller change. The notes of 3.1.0 to 3.2.1 say the server command, tools, permissions and write confirmations stay the same; they add two skills and an `analytics` option of `sites_create`. Hard Eng starts the server with `uvx mcp-server-appwrite@<pin>` and three environment values, and reads no tool list.
Decision: `mcp-server-appwrite` 3.2.3 gets a hold until 31 Dec, not a pin. 3.2.1 has seven files on PyPI; 3.2.3 has four (two macOS, two glibc Linux) and no source file. A resolve with no install shows it: 3.2.1 resolves for Windows x86-64, musl Linux (two machines), glibc Linux and macOS; 3.2.3 fails for the first three with "no wheels with a matching platform tag". The CI of this repository runs only glibc Linux and macOS, so a pin at 3.2.3 would pass every check and break the start line on the other systems. 3.2.3 passes the 2-day age on 20 Dec.
Decision: the hold list moves to `.hooks/tool_pins.py`. `.hooks/tool_setup.py` had 997 of its 1,000 allowed lines, and one hold needs six. The pin check is the only reader, so the move puts the list with its owner; a shorter reason text or a size exception was not taken. The failure sentence of the check now names the file of each list.
Decision: `tests/test_parallel_installs.py` held the agent-browser version as a typed number, so the first agent-browser move broke it. Its stand-in tool now reads the version from the pin table.
Decision: `run_through_node` in `tests/test_tool_setup.py` searched `/usr/bin` and `/bin`, so a `node` program in a system folder changed two results. It now searches only its own folder. The other test with that path form, `test_a_piped_node_script_runs_on_bun`, needs `cat` from the system path and passes, so it stays.
Decision: the Semgrep hold test passes only its own hold to the two checks that use its fixed days. Before, it judged the whole hold list on its fixed day, 12 Dec, so no hold could end after 26 Dec. The test proves the Semgrep hold; the limit of 14 days for every hold is proven by `tests/test_freshness_holds.py`.

## Acceptance + steps

- [x] Logic: no pinned tool trails its newest stable release without a hold → N/A — the result depends on the live release lists, so no test can hold it; `python3 .hooks/hard-eng.py tool-pins` prints `No pinned tool trails its newest stable release without a hold (31 checked)` and exits 0.
- [x] Logic: the parallel install test reads the agent-browser version from the pin table → `tests/test_parallel_installs.py::test_parallel_installs_under_the_install_lock_never_overlap_and_only_the_first_writes` fails with the typed number after the pin moves and passes with the table value.
- [x] Logic: a `node` program in a system folder does not change the node stand-in tests → `tests/test_tool_setup.py::test_node_runs_on_bun_except_for_cloudflare_tools` and `tests/test_tool_setup.py::test_react_doctor_runs_on_node_when_node_is_installed` pass on a machine with `/usr/bin/node`; both failed there on `develop`.
- [x] Logic: a hold in the list can end after 26 Dec → `tests/test_tool_pins.py::test_the_semgrep_pin_waits_on_a_dated_hold_for_the_parser_bug` passes with a second hold that ends on 31 Dec; before the repair it failed with `A hold ends within 14 days of today`.
- [x] Logic: the pin check holds `mcp-server-appwrite` at 3.2.1 when 3.2.3 is old enough → N/A — live release lists; `stale_pins` with the clock one day ahead prints `mcp-server-appwrite: held at 3.2.1 until 2026-12-31` and lists no row for it.
- [x] Logic: the tests that read the pin table pass with the six new pins → N/A — the proof is ten whole test files, named in Verification, that pass in one run.

## Baseline + execution

Result: Passed
Evidence: develop 59a8c22fa5 passed CI (Hard Eng run 50453201307, Canary run 50453201324). On that commit `python3 .hooks/hard-eng.py tool-pins` exits 1 with the six rows; the scheduled job on `main` failed the same way (run 50448169709).
Execution: one session, branch `fix/tool-pins-1219` from `origin/develop`; the two test repairs first, then the pin move, the hold list move, the hold test repair, and the hold with this plan; each as its own commit.

## Risks + recovery

- A moved tool may change results in installed projects (osv-scanner 2.8.0 is a minor release). Recovery: a dated hold in `TOOL_HOLDS` for that version, or a revert of the pin commit.
- The hold ends on 31 Dec. If no release with all seven files exists then, the check fails again and names the pin; the hold is renewed with a new look at the file list, or the pin moves.
- On 20 Dec ten more releases pass the 2-day age, and Semgrep 1.190.0 is outside the Semgrep hold. The check on `main` fails again that day until those pins move; this change cannot move them, because the age rule forbids it.

## ux_reference

N/A — no screen; the change is tool versions, one hold and tests.

## Verification

Result: Passed
Evidence: Linux, Python 3.14. `tool-pins` on the branch exits 0 (31 checked, Semgrep held); `stale_pins` with the clock one day ahead holds `mcp-server-appwrite` at 3.2.1 and lists no row for it. Resolve with no install (`uv pip compile --no-build --python-platform`): 3.2.1 resolves on all five platforms; 3.2.3 fails on Windows x86-64 and on both musl Linux machines, and resolves on glibc Linux and macOS. Red first: after the pin move, `tests/test_parallel_installs.py::test_parallel_installs_under_the_install_lock_never_overlap_and_only_the_first_writes` failed with the typed version; on `develop`, the two node stand-in cases failed on a machine with `/usr/bin/node`; with the second hold in the list, the Semgrep hold test failed with `A hold ends within 14 days of today`. After the repairs, one run of `tests/test_parallel_installs.py`, `tests/test_browser_engine.py`, `tests/test_tool_pins.py`, `tests/test_tool_setup.py`, `tests/test_ci_setup.py`, `tests/test_mise_cache.py`, `tests/test_local_stack_setup.py`, `tests/test_dependency_bump.py`, `tests/test_dependency_versions.py` and `tests/test_freshness_holds.py` gave 370 passed; `tests/test_tool_pins.py` gave 49 passed at the last code commit. `check --shard rest` passed its 22 gates with osv-scanner 2.8.0, skylos 5.12.2 and uv 0.13.17 in use. `hook_work.py` against develop 59a8c22fa5 at the last code commit: guard, guard-sibling, session, stop and pre-push each read counts head <= base: yes on the first take. Independent review, round 1 at aed945fc1e: clean. Not checked here: the whole test suite and macOS; the CI of the pull request runs both.
E2E: N/A — no user journey; the real tool runs of the full check cover the change.
Real service: N/A — no outside service called but the public release lists that the pin check reads.
AI calls: N/A — no AI call.
Retro: (1) A test held a pinned version as a typed number → `tests/test_parallel_installs.py::test_parallel_installs_under_the_install_lock_never_overlap_and_only_the_first_writes` reads the table. (2) Two tests read the system path → `tests/test_tool_setup.py::test_node_runs_on_bun_except_for_cloudflare_tools` searches only its own folder. (3) One dated test judged every hold → `tests/test_tool_pins.py::test_the_semgrep_pin_waits_on_a_dated_hold_for_the_parser_bug` judges its own hold. (4) A release with fewer platform files than the pin passes this repository's CI → None — a rule in the pin check that reads the file list is a new check and needs its own plan; the hold covers this release. (5) The scheduled job that moves pins with no person did not run for six days → None — the job is a setting of the owner's agent program, outside this repository; it is repaired there on the same day.

Delivery target: Merge
Delivery: Pending — required remote proof.
