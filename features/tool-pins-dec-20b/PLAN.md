# Tool pins: move appwrite-cli, mise and stryker

Status: Complete

## Outcome + scope

The `tool-pins` check passes again: appwrite-cli moves to 29.0.1, mise to 2026.12.12 and stryker to 10.2.0, in the pin table and in each place that names the pin. Non-goals: the `mcp-server-appwrite` and `semgrep` holds, which are unchanged; any other change.
Journeys: N/A — no user-facing journey; tool versions in a check, the workflow lines and one reference line.

## Sources + coverage

Sources: N/A — the failing `tool-pins` job on `main` is the only source (run 50656258872 of 20 Dec, started by hand, read in full; three rows); no issue.
Deliverables: None

## Repository context

Owners: `.hooks/tool_setup.py` (`TOOL_VERSIONS`); `.hooks/tool_pins.py` (`TOOL_HOLDS`); `.github/hard-eng.yml`, `.github/workflows/hard-eng.yml`, `.github/workflows/canary.yml` (the `MISE_PACKAGE` lines); `.agents/skills/he/references/env-config.md` (the appwrite-cli version that setup writes).
Same cause: N/A — a pin move fixes no code bug in Hard Eng; new tool releases make the check fail on purpose, and no regression test applies.
Single source: each version has one owner, `TOOL_VERSIONS`. A search of the whole tree for `29.0.0`, `2026.12.11` and `10.1.1` found the pin table, four `MISE_PACKAGE` workflow lines and one env-config line; each moves in the pin commit. The other hits are in older plans under `features/`, which record past moves and stay.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); a failed pin check on `main` is repaired on the day it is seen.
Decision: the three pins move by hand in one commit with version changes only, in the form of `da37b0d70`; no hold is added.

## Acceptance + steps

- [x] Logic: no pinned tool trails its newest stable release without a hold → N/A — the result depends on the live release lists, so no test can hold it; `python3 .hooks/hard-eng.py tool-pins` exits 0 and prints `No pinned tool trails its newest stable release without a hold (31 checked)`.
- [x] Logic: the tests that read the pins pass → N/A — no single test names the move, so the whole files are the proof; `tests/test_tool_pins.py`, `tests/test_local_stack.py` and `tests/test_local_stack_setup.py` pass.
- [x] Logic: the mise 2026.12.12 launcher installs and runs → N/A — a real install, not a test; the shared `pinned-mise-launcher/2026.12.12` folder holds the launcher, and its `mise --version` prints `2026.12.12`.
- [x] Logic: appwrite-cli 29.0.1 and stryker 10.2.0 install and print their versions → N/A — real installs, not tests; through mise 2026.12.12, `appwrite --version` prints `appwrite version 29.0.1` and `stryker --version` prints `10.2.0`.
- [x] Logic: no hold is added and nothing else changes → N/A — a diff, not a test; the pin commit changes only the eight version lines in five files, and `TOOL_HOLDS` is unchanged.

## Baseline + execution

Result: Passed
Evidence: on develop c7c6b04f0, `python3 .hooks/hard-eng.py tool-pins` exits 1 with the same three rows as run 50656258872; the two held tools print their holds.
Execution: one builder, branch `chore/tool-pins-1220` from `origin/develop`; this plan, then the pin commit.

## Risks + recovery

- A moved tool may change results in installed projects: mise is the launcher that installs the other tools, appwrite-cli runs in the Appwrite local stack and stryker runs in the mutation report. All three are patch or minor releases. Recovery: a dated hold in `TOOL_HOLDS`, or a revert of the pin commit.

## ux_reference

N/A — no screen; the change is tool versions, workflow lines and one reference line.

## Verification

Result: Passed
Evidence: at efec9ddaa on develop ba6d5bca5: `tool-pins` exited 0 (31 checked); the three test files that read the pins gave 115 passed; `check --static` passed 5 gates, `--quick` 7 and `--shard rest` 22, each with exit 0; the commit-order check found no problem; the review by the other model family was clean. Hook timing against ba6d5bca5, two runs of the tool: every hook ran no more commands than the base; pre-push, session, guard and guard-sibling stayed inside the control band in both; stop left the band in the first (two samples, head 389 ms above base, then 55 ms below) and stayed inside it in the second. The change is version text and adds no hook work. Earlier runs on the same five-file change on develop 161c5461b; develop's newer commits change no pin file. `tool-pins` exited 0 (31 checked). The tests of the 110 files that name a changed tool or file gave 4,704 passed. `check --static` passed 6 gates (the first run in a new checkout adds the install gate `dependencies-locked`), `--quick` 7 and `--shard rest` 22. The shared launcher folder `2026.12.12` was installed and printed `2026.12.12 linux-x64 (2026-12-18)`. In a scratch folder, mise 2026.12.12 installed appwrite-cli 29.0.1 and stryker 10.2.0 and each printed its version. npm holds mise 2026.12.12 for the four macOS and Linux packages; the GitHub release v2026.12.12 of mise is published and is not a pre-release. Not checked: a real `stryker run` with the config that `.hooks/mutation.py` writes; the GitLab install line from `mise.run`; CI on macOS and arm runners.
E2E: N/A — no user journey; the real tool runs of the check cover the change.
Real service: N/A — no outside service called but the public release lists and package registries.
AI calls: N/A — no AI call.
Retro: (1) The pin move started with no plan → None — the pre-push check refuses a push while no plan is Complete, so the plan came before any push. (2) One hook timing run put the stop hook outside the control band for a change of version text → None — the rule asks for two runs of the tool, and the second run was inside the band.

Delivery target: Merge
Delivery: Pending — required remote proof.
