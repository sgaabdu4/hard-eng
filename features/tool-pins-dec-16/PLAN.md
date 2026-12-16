# Tool pins: move fallow and the Appwrite MCP server, and say ELI5 in Trello card text

Status: Complete

## Outcome + scope

The daily `tool-pins` check passes again: fallow moves to 3.58.0 and `mcp-server-appwrite` to 3.0.1, and Semgrep stays at 1.187.0 under its recorded hold. The Trello coordinator skill asks for ELI5 card text. Non-goals: Semgrep, other dependency moves, a new hold.
Journeys: N/A — no user-facing journey; tool versions in a check and one skill line change.

## Sources + coverage

Sources: N/A — the coordinator's brief in this session is the only source: the failing scheduled `tool-pins` job (5 days) and the coordinator's later message for the Trello line.
Deliverables: None

## Repository context

Owners: `.hooks/tool_setup.py` (`TOOL_VERSIONS`, `TOOL_HOLDS`); `.hooks/tool_pins.py` (`pin_check`); `.agents/skills/trello-coordinator/SKILL.md` line 38 (card text rule); `tests/test_look_craft.py` (`ALWAYS_LOADED` size pins).
Same cause: N/A — a pin move fixes no code bug; two new releases passed the 2-day age after the Dec 12 move (`features/tool-pins-dec-12/PLAN.md`), and no other place holds a pin that `TOOL_VERSIONS` does not own.
Single source: each version has one owner, `TOOL_VERSIONS`. A search of the repo for `3.57.0` and `2.17.0` found one other hit, `tests/fixtures/freshness/pub-build_runner.json`, an unrelated package. Callers of the MCP server read the pin from the table: `.hooks/local_stack_setup.py` (`MCP_LAUNCH`, two uses of `TOOL_VERSIONS`) and `.hooks/mcp_setup.py` (matches `uvx mcp-server-appwrite` with no version). The Trello line has one copy.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief for this builder and its later message in this session: move both pins, change the Trello line to the exact opening they gave, build in a branch; the coordinator reviews, pushes and merges.
Decision: `mcp-server-appwrite` moves to 3.0.1 with no caller change. The 3.0.0 notes say tool names, arguments, aliases, CLI flags and the install command (`uvx mcp-server-appwrite`) are unchanged; the server is now a Rust binary in a wheel, and a platform with no wheel stays on 2.17.x (macOS, Linux and Windows x86_64 have wheels). Changes in behaviour: some error texts differ, integers above 2^53 are exact, a delete returns `null`. 3.0.1 only fixes the reported version. The upstream self-hosted guide still names `APPWRITE_ENDPOINT`, `APPWRITE_PROJECT_ID` and `APPWRITE_API_KEY`, which `MCP_LAUNCH` sets.
Decision: fallow moves to 3.58.0 with no hold. Its notes list new warnings on stderr and new audit fields; no finding or exit code changes.
Decision: the Trello size pin in `tests/test_look_craft.py` moves from 5057 to 5061 bytes. The coordinator's exact wording is 5 bytes longer than the old opening, and no other rule was cut to make room.

## Acceptance + steps

- [x] Logic: no pinned tool trails its newest stable release without a hold → N/A — the result depends on the live release lists, so no test can hold it; `python3 .hooks/hard-eng.py tool-pins` prints `No pinned tool trails its newest stable release without a hold (31 checked)` and exits 0.
- [x] Logic: setup and the pin tests accept both new pins → `tests/test_local_stack_setup.py::test_setup_moves_the_generated_mcp_server_pin_of_an_existing_appwrite_script` passes with the pin read from the table; the same run passed `tests/test_tool_pins.py`, `tests/test_mcp_setup.py`, `tests/test_mcp_environment_targets.py` and the 22 files that name `dead-code-duplicates` (1311 passed).
- [x] Logic: the Trello skill asks for ELI5 and stays within its size pin → `tests/test_look_craft.py::test_always_loaded_text_keeps_its_size` passes at 5061 bytes (it failed once at 5057); `tests/test_local_edits_take_update.py` and `tests/test_skill_links.py` also pass.

## Baseline + execution

Result: Passed
Evidence: on develop b389eb48d5, `python3 .hooks/hard-eng.py tool-pins` exits 1 with `fallow: pinned 3.57.0 … 3.58.0` and `mcp-server-appwrite: pinned 2.17.0 … 3.0.1`; the scheduled job failed the same way (run 49725487900).
Execution: One builder; two commits on one branch.

## Risks + recovery

A moved tool may change results in installed projects. Recovery: a dated hold in `TOOL_HOLDS` for that version, or a revert of the pin commit.

## ux_reference

N/A — no screen; the change is tool versions and one skill line.

## Verification

Result: Passed
Evidence: `tool-pins` passes (31 checked, Semgrep held). 1311 passed in the tool and gate tests named above. The two test files that name the Trello skill, with `tests/test_skill_links.py`, gave 26 passed and 1 failed (the size test, 5061 bytes against the 5057 pin); after the pin moved, the size test, `tests/test_local_edits_take_update.py` and `tests/test_skill_links.py` gave 24 passed. Real fallow 3.57.0 and 3.58.0 on the three JavaScript starters (vite, nextjs, opennext): the reports are equal apart from the version and run ID in each. The starter `package.json` files hold removal markers that fallow cannot parse, so the vite and opennext copies dropped those markers first; this repo has no JavaScript gate, so `check` does not run fallow here. Real start of `uvx mcp-server-appwrite@3.0.1`: it answers `initialize` with version 3.0.1 and lists 8 tools; no key was set. Hook work, base against head, on the stop, pre-push, session, guard and guard-sibling entries: every count equal or lower, CPU inside the control band. `check` passes every static gate in a clean clone; in the shared checkout `secrets-history` fails on a commit that only a local PR ref (not this branch) holds, and the same scan over origin, tags and HEAD finds no leaks.
E2E: N/A — no user journey; the real tool runs above cover the change.
Real service: N/A — no outside service called; the MCP server ran without a key.
AI calls: N/A — no AI call.
Retro: pin moves repeat every few days → the daily `tool-pins` job already finds them; no new prevention. A size pin tripped on approved wording → the pin moved by the added bytes.

Delivery target: Merge
Delivery: Pending — required remote proof.
