# Tool pins: move Biome, Deno and Supabase CLI

Status: Ready

## Outcome + scope

The daily `tool-pins` check passes again: Biome moves to 2.6.12, Deno to 2.9.10 and Supabase CLI to 3.8.0. The env-config reference names the new Supabase version that setup writes. Non-goals: the `mcp-server-appwrite` and Semgrep holds, which are unchanged.
Journeys: N/A — no user-facing journey; tool versions in a check and one reference line.

## Sources + coverage

Sources: N/A — the failing scheduled `tool-pins` job on `main` is the only source (run 51730960461 of 25 Dec, read in full; five rows); no issue and no brief.
Deliverables: None

## Repository context

Owners: `.hooks/tool_setup.py` (`TOOL_VERSIONS`); `.hooks/tool_pins.py` (`TOOL_HOLDS`); `.agents/skills/he/references/env-config.md` (the Supabase version that setup writes).
Same cause: N/A — a pin move fixes no code bug in Hard Eng.
Single source: each version has one owner, `TOOL_VERSIONS`. A search for `2.6.11`, `2.9.9` and `3.7.0` found no workflow line. The env-config line is prose that names the version; it moves by hand, as in the Supabase 3.7.0 move. Old plans and recorded test inputs keep the old text, because they are past records.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); a failed scheduled job on `main` is repaired on the day it is seen.
Decision: the three pins move by Edit in `TOOL_VERSIONS`, one commit each, because no workflow line holds them.
Decision: Biome 2.6.12 needs no config change. It adds only nursery rules, and Hard Eng turns on one nursery rule by name (`--only=nursery/noUnsafeTypeAssertion`).
Decision: Supabase CLI 3.8.0 needs no caller change. The local stack script that setup writes runs `supabase stop --project-id … --no-backup`, `supabase start -x …`, `supabase migration up` and `supabase status -o json`. The 3.8.0 help still lists each of those flags, the release notes change none of them, and `-o` warnings now go to stderr, so the JSON on stdout stays clean.

## Acceptance + steps

- [ ] Logic: no pinned tool trails its newest stable release without a hold → N/A — the result depends on the live release lists, so no test can hold it; `python3 .hooks/hard-eng.py tool-pins` prints `No pinned tool or action trails its newest stable release without a hold (36 checked)` and exits 0.
- [ ] Logic: the local stack script that setup writes names the pinned Supabase version → `tests/test_local_stack_pins.py::test_a_new_start_script_runs_the_mise_pin_of_the_backend_cli` and `tests/test_local_stack_setup.py::test_setup_writes_a_supabase_start_script_that_the_check_accepts` pass with `supabase@3.8.0`.

## Baseline + execution

Result: Passed
Evidence: develop 17995035a4 passed CI (Hard Eng run 51734646295, Canary run 51734646323). On that commit `python3 .hooks/hard-eng.py tool-pins` exits 1 with the three rows; the scheduled job on `main` failed the same way (run 51730960461).
Execution: one session, branch `fix/tool-pins-20261225` from `origin/develop`; one commit per pin, then this plan.

## Risks + recovery

- A moved tool may change results in installed projects. All three are patch or minor releases. Recovery: for a broken release, a dated hold in `TOOL_HOLDS`, or a revert of the pin commit.

## ux_reference

N/A — no screen; the change is tool versions and one reference line.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey; the real tool runs of the full check cover the change.
Real service: N/A — no outside service called but the public release lists that the pin check reads.
AI calls: N/A — no AI call.
Retro: Pending

Delivery target: Merge
Delivery: Pending — required remote proof.
