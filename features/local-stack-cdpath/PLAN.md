# Local stack script ignores CDPATH

Status: Ready

## Outcome + scope

The local stack script that setup writes runs in its own checkout and prints nothing extra when `CDPATH` is exported; non-goals: no rewrite of scripts that projects already have, and no change to the skill repos in this PR.
Journeys: N/A — the change is the text of a developer shell script; no app screen or message flow changes.

## Sources + coverage

Sources: N/A — the weekly reference repo watch task is the only source; one reference repo fixed the same `cd` form in its own start hook.
Deliverables: None

## Repository context

Owners: `.hooks/local_stack_setup.py` (`NAME_LINES`, the first lines of every start script, before its `cd` lines); `tests/test_local_stack_setup.py` (script runs in `mcp` mode and in normal mode with a nested app); `tests/test_local_stack_pins.py` (backend CLI and MCP server pin tests, to move out so the setup tests stay under the file length limit).
Same cause: No earlier fix of this cause in Hard Eng (searched the merged PRs and issues for CDPATH). Searched `.hooks`, `setup.sh`, `scripts`, `.github` and `.agents/skills` for a `cd` with a relative operand in shell text that Hard Eng writes or prints: the generated script has three such `cd` lines (`NAME_LINES`, `serve_line` and `e2e_line` in `.hooks/local_stack_setup.py`), and one `unset CDPATH` at the top of `NAME_LINES` covers all three; `sandbox_uv_cache.py`, `challenge_host.py`, `ship_actions.py` and the client-report skill pass absolute paths, which `cd` never looks up in `CDPATH`. The same form in the owned skill repos is fixed in their own PRs (appwrite-backend PR 46, building-flutter-apps PR 56), outside this PR.
Single source: `NAME_LINES` in `.hooks/local_stack_setup.py` owns the first lines of every start script; searched `.hooks` for other start script headers and found none.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the scheduled reference repo watch says "Build each adopt/adapt item as its own small PR into develop" and "Make every decision yourself" (scheduled task prompt, this session).

## Acceptance + steps

- [ ] Logic: the start script started as `sh scripts/local-stack.sh mcp` with `CDPATH` naming a folder that holds `scripts/` reads the key from its own checkout and prints only the MCP server output → `tests/test_local_stack_setup.py::test_the_appwrite_mcp_mode_hands_the_owner_only_key_to_the_pinned_server`
- [ ] Regression: the start script in normal mode serves a nested app from that folder of the checkout, not from a same-named folder that CDPATH names, and prints only the app output → `tests/test_local_stack_setup.py::test_the_start_script_serves_a_nested_app_from_its_checkout_when_cdpath_names_other_folders`; fixed file `.hooks/local_stack_setup.py`
- [ ] Logic: every start script form still passes the shellcheck that the gate runs → `tests/test_local_stack_setup.py::test_every_start_script_form_passes_the_shellcheck_the_gate_runs`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`f9e9f2b79d`) after `git submodule update --init --recursive`, `uv run pytest -q tests/test_local_stack_setup.py` passed (`49 passed`). After the branch moved to `origin/develop` (`8cffc76ea1`), the same run passed again (`49 passed`).
Execution: Single builder. Red first: the test lands before the fix. Then the fix, the focused tests, `check`, `challenge` and the PR into `develop`.

## Risks + recovery

`unset CDPATH` changes only where `cd` looks inside the script and the programs it starts; none of them needs `CDPATH`. Projects that already have the script keep the old line, because setup never replaces an existing script. Recovery: revert the three commits on `develop`.

## ux_reference

N/A — no screen changes; the change is shell script text.

## Verification

Result: Pending
Evidence: Pending — the focused tests, the checks and the hook timing run after the fix.
E2E: N/A — no user journey; the script runs are covered by the tests above.
Real service: N/A — the change edits two lines of generated shell text and adds no call to any outside service.
AI calls: N/A — no AI or paid-media calls.

Delivery target: Merge
Delivery: Pending — required remote proof.
