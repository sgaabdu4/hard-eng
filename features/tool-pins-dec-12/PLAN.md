# Tool pins: move every stale pin past the freshness age

Status: Complete

## Outcome + scope

The daily `tool-pins` check passes again: ten pins move to their newest stable release that is at least 2 days old, and Semgrep stays at 1.187.0 under a dated hold because 1.189.0 still drops findings. Non-goals: Semgrep rule files, a new bump workflow, other dependency moves.
Journeys: N/A — no user-facing journey; tool versions in a check change.

## Sources + coverage

Sources: N/A — the coordinator's brief in this session is the only source: the failing scheduled `tool-pins` job and its 10 stale pins.
Deliverables: None

## Repository context

Owners: `.hooks/tool_setup.py` (`TOOL_VERSIONS`, `TOOL_HOLDS`); `.hooks/tool_pins.py` (`pin_check`, `move_pins`, which also moves the mise pin in `.github` workflow lines); `.hooks/freshness.py` (`validate_holds`, `hold_for`: a hold names one exact version and ends within 14 days).
Same cause: review round 1 found that setup moves only the generated CLI pin of an existing start script (`plan_local_stack` in `.hooks/local_stack_setup.py`), so an Appwrite project keeps its old `mcp-server-appwrite` pin after a pin move. No earlier fix of this cause. The other pins that the start script holds are the two CLI pins, which setup already moves; the `bun` pin at `.hooks/local_stack_setup.py:141` is in the CI job, which setup writes again.
Single source: each version has one owner, `TOOL_VERSIONS`. `tool_pins.move_pins` moved the only copies, the mise lines in `.github/hard-eng.yml`, `.github/workflows/canary.yml` and `.github/workflows/hard-eng.yml`. A search of the repo for each old version found one more copy, `appwrite-cli@28.19.0` in `.agents/skills/he/references/env-config.md:61`, moved here. The `28.19.0` and `1.187.0` strings in `tests/test_local_stack*.py`, `tests/test_gate_cache.py`, `tests/test_semgrep_packs.py` and `tests/test_semgrep_rescan.py` are test inputs, not copies of the pin; those tests pass unchanged.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's brief for this builder in this session: one PR into develop that moves every stale pin, with a dated hold for a broken version; push and open the PR; do not merge or watch.
Decision: Semgrep stays at 1.187.0, and the hold moves from 1.188.0 to 1.189.0 until 2026-12-26 (the 14-day limit). 1.189.0 fails all 8 chunks of the hot-path reviewer-inputs test. A direct scan of the reviewer inputs with `performance.yaml` finds 3,380 results at 1.187.0 and 3,332 at 1.189.0: 22 `await-in-loop-javascript` findings missing, 0 extra. semgrep/semgrep#12131 is still open.
Decision: appwrite-cli moves to 29.0.0 with no hold. Its only breaking change is `--user-id` to `--token-id` on `account` commands, which Hard Eng never writes. The help text of `push all` and `client` is the same in 28.19.0 and 29.0.0, and `push all --all --force --config-file <missing file>` gives the same result in both.
Decision: supabase moves to 3.6.0, which passed the 2-day age during this build. Its notes list no breaking change. The help text of `start`, `migration up` and `stop` is the same in 3.5.0 and 3.6.0; `status` adds only a longer `--override-name` text and an example.

## Acceptance + steps

- [x] Logic: no pinned tool trails its newest stable release without a hold → N/A — the result depends on the live release lists, so no test can hold it; `python3 .hooks/hard-eng.py tool-pins` prints `No pinned tool trails its newest stable release without a hold (31 checked)` and exits 0.
- [x] Logic: Semgrep 1.189.0 is held and the pin stays at 1.187.0 → `tests/test_tool_pins.py::test_the_semgrep_pin_waits_on_a_dated_hold_for_the_parser_bug` passes with the 1.189.0 hold and fails after 2026-12-26.
- [x] Logic: the hot-path scan keeps every expected finding → `tests/test_hot_paths_reviewer_inputs.py::test_exact_reported_inputs_keep_all_expected_findings` (unchanged pin; fails 8 of 8 at 1.189.0).
- [x] Regression: setup moves the generated MCP server pin of an existing Appwrite start script to the pin table → `tests/test_local_stack_setup.py::test_setup_moves_the_generated_mcp_server_pin_of_an_existing_appwrite_script` (fails before the fix in `.hooks/local_stack_setup.py`).
- [x] Logic: the env-config reference names the version that setup writes → N/A — no test reads that version line; the reference still loads within its size → `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit`.

## Baseline + execution

Result: Passed
Evidence: develop 27ebf6fef passed its Hard Eng CI run https://github.com/sgaabdu4/hard-eng/actions/runs/48958333893. On the same commit, `python3 .hooks/hard-eng.py tool-pins` exits 1 with the 10 stale pins; the scheduled job failed the same way on 10, 11 and 12 Dec (run 48935969146).
Execution: One builder; `tool_pins.bump_pins` for the table and workflow lines, then the hold by hand; each code-defect review runs through `challenge`.

## Risks + recovery

A moved tool may change results in installed projects (fallow, pyrefly, skylos, deno). Recovery: a dated hold in `TOOL_HOLDS` for that version, or a revert of the bump commit.

## ux_reference

N/A — no screen; the change is tool versions in a check.

## Verification

Result: Passed
Evidence: `tool-pins` passes (31 checked, Semgrep held). 66 passed in `tests/test_tool_pins.py`, `tests/test_skill_links.py` and the tests that name `env-config.md`; 157 passed in `tests/test_tool_pins.py`, `tests/test_local_stack.py`, `tests/test_local_stack_setup.py` and `tests/test_tool_setup.py` before the hold edit, with the one hold test failing as expected. After the MCP pin fix, 66 passed in `tests/test_local_stack_setup.py` and `tests/test_local_stack.py`. After the supabase move, 176 passed in `tests/test_tool_pins.py`, `tests/test_local_stack.py`, `tests/test_local_stack_setup.py`, `tests/test_tool_setup.py` and `tests/test_skill_links.py`. The closing review round found that the MCP pin match also hit a launcher line that a project wrote; the match now takes only the whole generated line (`MCP_LAUNCH`, which the template also uses), the regression test also keeps a custom launcher's pin, and a later round moved the pattern to one module-level compile (HE-HOT-PATH) that takes a space or tab indent, which the test also covers, and 66 passed in `tests/test_local_stack_setup.py` and `tests/test_local_stack.py`. pyrefly 1.5.3 over Hard Eng's own type-check paths: 0 diagnostics. mcp-server-appwrite 2.16.4 `--help` and lhci 0.17.0 `--version` run. The whole full check runs in CI on the PR.
E2E: N/A — no user journey; the hot-path test runs the real Semgrep on the real inputs.
Real service: N/A — no outside service called; the tools run locally.
AI calls: N/A — no AI call.
Retro: Semgrep 1.189.0 kept the 1.188.0 gap → freshness hold in `TOOL_HOLDS` until 2026-12-26 and `tests/test_tool_pins.py::test_the_semgrep_pin_waits_on_a_dated_hold_for_the_parser_bug`. An existing Appwrite start script kept its old MCP server pin → `tests/test_local_stack_setup.py::test_setup_moves_the_generated_mcp_server_pin_of_an_existing_appwrite_script`.

Delivery target: Merge
Delivery: Pending — required remote proof.
