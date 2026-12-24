# Backlog batch 64: the Appwrite start says why it failed, and the CI job check reads whole commands (#1793, #1795)

Status: Complete

## Outcome + scope

A failed start of the generated Appwrite script names each failed setup call with the server's reason, the script waits for a new server to accept its first account, and a longer command in a CI file no longer counts as the E2E command. Non-goals: the table push (`appwrite push all`), the message that asks for a compose file, and scripts that projects already have.
Journeys: N/A — a developer shell script and a setup check change; no app screen or message flow changes.

## Sources + coverage

Sources: the owner's handover prompt of 23 Dec 2026, section 7, rules for batch 64, read in full; issue #1793, read in full; issue #1795, read in full; the coordinator's builder brief for batch 64 of 22 Dec 2026, read in full
Reviewer: a second reader read only the four sources and this plan. It found ten missing items (standard error, no wait on a first success, one call each for team, project and key, the unchanged modes and readers, the exact call count, the 200 characters row, the base marks), no wrong status, and five unclear sentences. Each is repaired below.
Deliverables: None

- Handover, "When a start cannot go on, the script exits with a code other than 0 and prints one line for each setup call that got an answer outside 200 to 299": In scope — prints the name, the status and the server's `message` of each failed call, and no traceback, on standard error
- Handover, "The script does not decide which status means \"already exists\".": In scope — a failed account, team or project call alone never stops the start
- Handover, "It repeats the pair \"account call, then session call\" until the session call succeeds, 2 seconds apart, at most 60 tries.": In scope — repeats the pair of account call and session call until the session call succeeds, for two minutes
- The waits between two tries: Proposal — 8 tries with waits of 2, 4, 8, 16, 30, 30 and 30 seconds, not 60 tries 2 seconds apart, because the server counts each failed try against its limits of 10 in one hour; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- Handover, "No printed line holds the password, the cookie or the key. No body of a good answer is printed.": In scope — no printed line holds the password, the cookie or the key
- Handover, "A script that exists in a project is not changed.": In scope — a start script that exists keeps its text, apart from the two pins
- Handover, "Tests run the generated script with `sh` against a stand-in HTTP server, with a stand-in `docker` and `bun` first on `PATH`.": In scope — each start test runs the generated script with `sh` against a stand-in HTTP server
- Handover, the CI job check "counts a command only as a whole command": In scope — a command counts in a CI file only as a whole command
- Handover, "Each base test that expects a job to count still passes.": In scope — each base test that expects a job to count passes with no change
- Handover, "a run on a real Appwrite server in Docker is owed": In scope — the generated script starts a new real Appwrite 2.8.1 server, also when the health address answers before the first account can be made
- #1793, "A second start on a stack that already holds the account, the team and the project still passes.": In scope — a second start passes when the account, the team and the project exist
- #1795, "check that reader too" (`runs_local_e2e`): In scope — every reader that decides whether a CI file runs the start command uses the same test
- Brief S4, "A key answer in 200 to 299 with no `secret` field prints the names of its fields only.": In scope — a good key answer with no secret prints only its field names
- Brief S1, "the line gives the status and at most the first 200 characters of the answer": In scope — an answer that is not JSON gives its status and at most 200 characters on one line
- Brief S3, "A session that succeeds on the first try costs no wait.": In scope — a session that succeeds on the first try costs no wait
- Brief S5, the script stays POSIX and passes the shell gate: In scope — every start script form passes the shellcheck that the gate runs
- Brief S5, the `mcp` and `stop` modes, the Supabase script, the start script rule, `local_appwrite_server` and `MCP_PIN`: In scope — the `mcp` mode, the Supabase script, the pins and the start script rule work as before
- Brief, "make the wait and the count injectable": In scope — a stand-in `sleep` first on `PATH` counts the waits, so the script needs no new setting
- Brief, not in scope, the table push and the compose file message: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)
- The wait ends early when the server says that sign-in is blocked: Proposal — an answer 429 of the session call ends the tries, and the answers of the try before it are printed too, so a call can have two lines; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- Marks that end a command in a YAML list or a redirect: Proposal — besides the marks of the brief, `[` `,` `/` and an escaped line end may stand before a command, `]` `}` `,` `<` `>` `/` and a backslash may stand after it, and `bash` counts as `sh` for the start command, so no job that runs the command stops counting; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."

## Repository context

Owners: `.hooks/local_stack_setup.py` (`APPWRITE_START`, `_job_wanted`, `_step_number`, `add_local_stack_job`); `.hooks/local_stack.py` (`code_lines`, `runs_local_e2e` and the recording readers).
Same cause: no earlier fix of either cause. Readers that search a CI text for a command, found by a search of `.hooks` for `code_lines(` and `CI_RUN`: `runs_local_e2e`, `_github_recording`, `_gitlab_recording`, `recording_findings`, `_step_number`, `_job_wanted` and `add_local_stack_job` — all changed. Not changed: `_script_findings`, because it reads the start script and not a CI file, and a Flutter script may name one test file after the command; `_suite_runs`, because it already reads whole words; `ci_cache.step_line`, because it finds a line number and decides nothing; `worktree_cleanup`, because it reads compose files.
Single source: one new function in `.hooks/local_stack.py` owns the whole-command test for CI files; searched `.hooks`, `setup.py` and `release_canary.py` for another copy.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover prompt of 23 Dec 2026 orders batch 64 and its delivery: "Decide design questions yourself."
Decision: each start removes the saved session before it signs in. The run on a real server showed that Appwrite refuses a sign-in while a session cookie is sent (401), so without this a second start could not sign in. The script before this change ignored that answer and used the old cookie.
Decision: a 429 of the session call ends the tries. Read in the source of Appwrite 2.8.1 (`Sessions/Email/Create.php`, `Abuse/Limit.php`): a sign-in for one email can fail 10 times in one hour, and each later one gets 429 until the hour ends. A wait past that point cannot succeed, and the last answer alone would hide the first reason.
Decision: the tries stay below those limits. The server counts a call before it reads the database, so each failed try of a slow start counts, for the account call (10 for one address in one hour) and for the sign-in. The first form, 60 tries 2 seconds apart, was blocked after about 25 seconds, and the next start failed for up to one hour. A reviewer proved this on a real server.

A command is whole when the mark before it is the line start, white space or one of `;` `&` `|` `(` `[` `,` `/`, a quote, a backtick or the text `\n`, and the mark after it is the line end, white space or one of `;` `&` `|` `)` `]` `}` `,` `<` `>` `/`, a backslash, a quote or a backtick. For the E2E command `bun run test:e2e` and the start command `sh scripts/local-stack.sh e2e`:

| The CI file holds | Counts |
| --- | --- |
| `bun run test:e2e:smoke`, `bun run test:e2e-report --open`, `sh scripts/local-stack.sh e2e2` | no |
| `bun run test:e2e:smoke`, for the command `bun run test` | no |
| a commented line that holds the command | no, as before |
| the command alone, after `cd web &&`, with options, in quotes, in `$( )`, in a YAML list, before `;` or `>` | yes |
| a path below the suite folder, as in `flutter test integration_test/app_test.dart -d linux`; an escaped quote, as in `sh -c \"bun run test:e2e\"` | yes, as before |
| `bash scripts/local-stack.sh e2e`, `/bin/sh scripts/local-stack.sh e2e` | yes, as before |

## Acceptance + steps

- [x] Regression: a start whose session or key call fails exits with a code other than 0, prints the name, the status and the server's `message` of each failed call, and no traceback, on standard error → `tests/test_local_stack_start.py::test_a_failed_start_names_each_failed_call_and_the_reason`; fixed file `.hooks/local_stack_setup.py`
- [x] Logic: a second start passes when the account, the team and the project exist, and prints no failure line, because a failed account, team or project call alone never stops the start → `tests/test_local_stack_start.py::test_a_second_start_passes_when_the_account_team_and_project_exist`
- [x] Logic: the script repeats the pair of account call and session call until the session call succeeds, for two minutes; (Proposal row, waits) a start that gives up made 8 tries, so the next start still passes against the limits of the server; a session that succeeds on the first try costs no wait; team, project and key are called one time each, after the session → `tests/test_local_stack_start.py::test_the_start_waits_until_the_server_accepts_the_first_account` and `tests/test_local_stack_start.py::test_a_start_that_gives_up_leaves_sign_ins_for_the_next_start`
- [x] Logic: (Proposal row, sign-in is blocked) an answer 429 of the session call ends the tries, and the answers of the try before it are printed too → `tests/test_local_stack_start.py::test_a_blocked_sign_in_ends_the_wait_and_keeps_the_first_reason`
- [x] Logic: an answer that is not JSON gives its status and at most 200 characters on one line, and a message with a quote and a newline stays on one line → `tests/test_local_stack_start.py::test_an_unusual_answer_stays_on_one_line`
- [x] Logic: no printed line holds the password, the cookie or the key, also when a server message repeats them, and no body of a good answer is printed → `tests/test_local_stack_start.py::test_no_secret_reaches_the_output`
- [x] Logic: a good key answer with no secret prints only its field names → `tests/test_local_stack_start.py::test_a_key_answer_with_no_secret_names_its_fields_only`
- [x] Logic: each start test runs the generated script with `sh` against a stand-in HTTP server, with a stand-in `docker` and `bun` first on `PATH` → `tests/test_local_stack_start.py::test_a_failed_start_names_each_failed_call_and_the_reason`
- [x] Logic: a start script that exists keeps its text, apart from the two pins → `tests/test_local_stack_pins.py::test_setup_keeps_a_direct_cli_call_in_a_custom_script` and `tests/test_local_stack_pins.py::test_setup_moves_only_the_generated_cli_pin_of_an_existing_script` (both exist, no change)
- [x] Logic: the `mcp` mode, the Supabase script, the pins and the start script rule work as before → `tests/test_local_stack_setup.py::test_the_appwrite_mcp_mode_hands_the_owner_only_key_to_the_pinned_server`, `tests/test_local_stack_setup.py::test_setup_writes_a_supabase_start_script_that_the_check_accepts` and `tests/test_local_stack_setup.py::test_setup_writes_an_appwrite_script_only_beside_a_pinned_compose_file` (these three exist, no change)
- [x] Logic: a stand-in `sleep` first on `PATH` counts the waits, so the script needs no new setting → `tests/test_local_stack_start.py::test_a_start_that_gives_up_leaves_sign_ins_for_the_next_start`
- [x] Logic: every start script form passes the shellcheck that the gate runs → `tests/test_local_stack_setup.py::test_every_start_script_form_passes_the_shellcheck_the_gate_runs` (exists, no change)
- [x] Regression: a command counts in a CI file only as a whole command, by the table above → `tests/test_local_stack_commands.py::test_a_command_counts_only_as_a_whole_command`; fixed files `.hooks/local_stack.py` and `.hooks/local_stack_setup.py`
- [x] Logic: a workflow that runs only a longer command gets the job, and no message says that a job already runs the command → `tests/test_local_stack_commands.py::test_a_longer_command_does_not_stop_the_job`
- [x] Logic: every reader that decides whether a CI file runs the start command uses the same test, so a longer start command needs no recording and no stop step → `tests/test_local_stack_commands.py::test_every_reader_of_the_start_command_agrees`
- [x] Logic: each base test that expects a job to count passes with no change → `tests/test_local_stack_setup.py::test_no_second_job_beside_one_that_runs_the_stack_or_the_suite` (exists, no change)
- [x] Stated: the generated script starts a new real Appwrite 2.8.1 server, also when the health address answers before the first account can be made, and starts it a second time → N/A — the tests make no network call; the result is in Verification

## Baseline + execution

Result: Passed
Evidence: On the branch point, after `git submodule update --init`, `uv run pytest -q` of `tests/test_local_stack.py`, `tests/test_local_stack_setup.py`, `tests/test_local_stack_pins.py` and `tests/test_env_config.py` gave 89 passed, exit 0.
Execution: One builder; the start script first, then the command test. The review runs through `challenge`.

## Risks + recovery

- Limit: a project that has the script keeps its old lines. To get the new ones, remove `scripts/local-stack.sh` and run `python3 .hooks/hard-eng.py local-stack write`.
- Limit: with a wrong stored password, or a server that is not ready after two minutes, one start uses 8 of the 10 sign-in tries of the hour. A second start that fails too is then blocked for the rest of the hour. Before, a start used one.
- Limit: the last waits are 30 seconds, so a server that is ready just after a try is seen up to 30 seconds later.
- Limit: a command that a CI file spells over two lines, or through a variable, does not count, as before.
- Existing test: the stand-in `curl` of `tests/test_local_stack_setup.py` prints a status line after its answer, because the script now reads the status. No expected value changes.
- Cost: the command test runs where the plain search ran; it compiles no pattern.
- Recovery: revert the commits of this branch.

## ux_reference

N/A — no screen changes; the change is shell script text and a setup check.

## Verification

Result: Passed
Evidence: On the branch before its last move to a new base: the two new test files, `tests/test_local_stack_setup.py`, `tests/test_local_stack_pins.py`, `tests/test_local_stack.py` and `tests/test_env_config.py` passed. Every test file that names the local stack, with `tests/test_gitlab_ci.py` and `tests/test_gate_speed.py`, gave 1,095 passed and 1 failed; the failed one, `test_stop_with_nothing_changed_starts_no_more_git_commands_than_before`, fails in the same way on the base on that machine. `check --static`, `--quick` and `--shard rest`: each gate passed except `source-freshness`, which got HTTP 403 from the GitHub API on that machine. On `develop` at `4707ee6db`, with `CI=true`: `tests/test_local_stack*.py`, `tests/test_env_config.py`, `tests/test_e2e_recording.py` and `tests/test_gitlab_ci.py` gave 348 passed, exit 0; static passed 5 gates and quick 7, each with exit 0; the rest shard passed 21 gates, and only `source-freshness` failed, with the same HTTP 403. After the two repairs, on `develop` at `6f4e47b32` with `CI=true`: every test file that names the local stack gave 1,003 passed, exit 0; quick exit 0; the rest shard passed 21 gates, and only `source-freshness` failed, with HTTP 403; the red proof found both Regression tests red on the code before their fix.
Hook work: `hook_work.py` printed `counts head <= base: yes` and `CPU difference inside the control band: yes` for stop, pre-push, session, guard and guard-sibling.
Real server run: Appwrite 2.8.1 in local Docker with MariaDB, from the compose file that its installer writes, with no container health check on the server and with less processor time, so that the health address answers early. New stack: try 1 got HTTP 500 for the account and the session, try 2 passed, exit 0. Second start on the same stack: exit 0. An earlier form of the script kept the old session; the second start then failed with "Creation of a session is prohibited when a session is active", and the present form repairs that. The limits, on the same release: with the database stopped after the health address answered, the start gave up after 8 tries and 144 seconds with "HTTP 500: Server Error" for the account and the session; with the database back, the next start passed on its first try in 7 seconds.
Review: owed. A fresh reader found two faults in an earlier head, the blocked sign-in after a slow start and a Flutter command with a test file that did not count; both are repaired here.
Not checked: macOS, other Appwrite releases, the whole test suite on one machine.
E2E: N/A — no user journey; the start script runs are covered by the tests above and by the real server run.
Real service: N/A — a self-hosted server in local Docker, started for the test, is not an outside service. Its run is in Evidence.
AI calls: N/A — none.
Retro: The stand-in server of the first tests accepted a sign-in with an active session, and the real server refuses it → `tests/test_local_stack_start.py::test_a_second_start_passes_when_the_account_team_and_project_exist` now fails for that fault. The rule of 60 tries did not know the sign-in limit of the server → the 429 decision above.

Delivery target: Merge
Delivery: Pending — required remote proof.
