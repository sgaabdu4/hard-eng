# The local stack on GitLab, one backend CLI version, a glab sign-in hint and late comments on Done cards

Status: Complete

## Outcome + scope

Four faults get one fix each. A managed `.gitlab-ci.yml` gets the local stack job from the same job owner as the GitHub workflow (#970). The start script runs the backend CLI version that the project pins in `mise.toml`, else Hard Eng's pin (#972). A failed glab call runs `glab auth status` once and names `GITLAB_TOKEN` when glab has no token (#1010). The Trello `check` keeps a new comment on a Done card past `doneGraceHours` when the comment is newer than the card's move to Done (#1158). Non-goals: a Docker service or port forwards in the GitLab job; a project's own GitLab CI file; any change to a glab call that passes; the grace window for moves, images and description edits on Done cards.
Journeys: N/A — no product user journey; setup output, a CI file, a CLI error message and a coordinator report change.

## Sources + coverage

Sources: hard-eng issue #970 with its comments, read in full; hard-eng issue #972 with its comments, read in full; hard-eng issue #1010 with its comments, read in full; hard-eng issue #1158 with its comments, read in full; the coordinator's builder brief in this session (four faults, the carry-over note for the `fix/stack-gitlab-pin` branch), read in full
Reviewer: a second reader with only the four issues and this plan found 8 missing items (#970 E2E mode, both backends, the hand-added job; #1010 "signed out" wording, the second glab path; #1158 the coordinator's own comment, an answered comment, images and description edits), 6 rows whose line did not prove them (#972 no-pin case, setup time, #1010 ship and update limit, #1158 snapshot read, the carry-over), 3 lines that cited a source for the builder's own rule (custom script, host name, signed-in failure) and 2 comparisons with no quoted decision; each one is repaired in the rows, lines and Decisions above.
Deliverables: None

- #970 a managed .gitlab-ci.yml gets no job that runs the start script in E2E mode: In scope — A managed GitLab file gets the local stack job, which runs `sh scripts/local-stack.sh e2e` and `sh scripts/local-stack.sh stop` in its after_script, and keeps it on the next setup run
- #970 the job comes from the same job owner as the GitHub workflow: In scope — A managed GitLab file gets the local stack job, which runs `sh scripts/local-stack.sh e2e` and `sh scripts/local-stack.sh stop` in its after_script, and keeps it on the next setup run
- #970 a Supabase or Appwrite backend config: In scope — A managed GitLab file gets the local stack job only with a backend config and a start script
- #970 a project's own GitLab CI file stays unchanged, and that project adds the job by hand: In scope — A project's own GitLab file stays byte-equal and gets no job
- #970 `local-stack write` says only the GitHub workflow is written: In scope — `local-stack write` writes the job into a managed GitLab file and names both files it writes
- #972 a project that pins the CLI in mise.toml gets a script that runs that pin: In scope — A new start script runs the mise.toml pin of the backend CLI, else Hard Eng's pin
- #972 near miss, a project with no CLI pin keeps Hard Eng's pin: In scope — A new start script runs the mise.toml pin of the backend CLI, else Hard Eng's pin
- #972 setup keeps the two in step on each update: In scope — Setup moves only the generated CLI pin of an existing script, and a custom script stays byte-equal
- #972 setup time no slower: In scope — Logic: setup time no slower
- #1010 only the last line of a glab error reaches the agent: In scope — A failed glab call with no token says that glab has no sign-in and names `GITLAB_TOKEN`, on both glab call paths
- #1010 say that glab is signed out and name the variable that glab reads: In scope — A failed glab call with no token says that glab has no sign-in and names `GITLAB_TOKEN`, on both glab call paths
- #1010 run `glab auth status` once (brief: "On a glab failure only, run `glab auth status` once"): In scope — `glab auth status` runs once per process, only after a failed glab call, never after a pass
- #1010 the check runs only in ship and update commands: In scope — Logic: no hook calls glab, so the hint runs only in commands
- #1010 a sign-in failure, not other failures, gets the hint: In scope — A failed glab call with a token keeps glab's message with no sign-in hint
- #1158 a board member comment on a Done card older than the grace window gets no request: In scope — A new member comment on a Done card past the grace window, read through `check`, is a request or an information item
- #1158 a comment newer than the coordinator's last comment (brief: "keep a Done-card comment that is newer than the card's move to Done"): In scope — A new member comment on a Done card past the grace window, read through `check`, is a request or an information item
- #1158 read comment actions for old Done cards if the snapshot lacks them: In scope — A new member comment on a Done card past the grace window, read through `check`, is a request or an information item
- #1158 not the coordinator account: In scope — Past the grace window, a thanks-only comment, our own comment, a comment we answered, a comment older than the move, and a move, image or description edit stay off the lists
- #1158 thanks-only comments stay filtered: In scope — Past the grace window, a thanks-only comment, our own comment, a comment we answered, a comment older than the move, and a move, image or description edit stay off the lists
- #1158 the grace window keeps its job for the other Done-card items: In scope — Past the grace window, a thanks-only comment, our own comment, a comment we answered, a comment older than the move, and a move, image or description edit stay off the lists
- Brief, carry the `fix/stack-gitlab-pin` work and re-prove each red test on develop: In scope — Logic: each carried red test fails on this branch before its fix

## Repository context

Owners: `.hooks/local_stack_setup.py` owns the local stack job and the start script; it gets the GitLab job text and the add-or-not decision that both forges use. `.hooks/gitlab_ci.py` calls it from `configure_gitlab_ci` and shares its mise setup lines. `.hooks/local_stack.py` `CLI_PINS` owns the pin forms the rule accepts; its `mise.toml` pattern gets a version group. `.hooks/forge.py` owns the glab runner (`glab`, `glab_read`); `.hooks/gitlab_tools.py` `glab_api_bytes` is the one other place that turns a glab exit into an error. `.agents/skills/trello-coordinator/scripts/trello_board/report.py` `newest` decides which event of a card counts; `board.fetch` already reads every board action since the last check, also on old Done cards. `shipping.py` builds the generic glab error and stays unchanged (another builder owns `ship*.py`).
Same cause: #970 also hit `local-stack write`; both callers are fixed. #1010: every glab call goes through `forge.glab` or `gitlab_tools.glab_api_bytes`; both get the hint from one helper. #1158: `in_scope` gates `requests` and `information` through `newest`; both get the fix.
Single source: the backend CLI version comes from `mise.toml` through `local_stack.CLI_PINS`, else `tool_setup.TOOL_VERSIONS`. The generated-CI shipping checks guard has one owner in `ci_setup` (the GitLab copy merges into it). The glab token variable name is one constant in `forge.py`. The Done-card rule text in `references/commands.md` changes with `report.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief in this session: fix #970, #972, #1010 and #1158 on `fix/forge-setup-trello`, failing test first, open the PR into develop, do not merge.

Decision: the glab hint runs only after a failed glab call, once per process, not before the first call as #1010 suggests (brief: "On a glab failure only, run `glab auth status` once ... Nothing changes on success").
Decision: the hint reads glab's `No token found` line on stderr, not the exit code; `glab auth status` also exits 1 for a network failure with a valid token.
Decision: a Done card with no recorded move counts each new comment after our last comment, as every other open card does; with no move date there is nothing to compare.
Decision: a Done-card comment must be newer than our last comment, as today (`view.after` holds only those), and newer than the move to Done (brief); #1158's "newer than the coordinator's last comment" alone would list old comments made before the move.
Decision: the hint names the host beside `GITLAB_TOKEN`, so a project on a self-hosted GitLab knows which host the token is for.
Decision: setup moves only a generated `bun x <cli>@<version>` call of an existing start script; a script without that call is the project's own and stays byte-equal.

Review declined: .hooks/update_runner.py:614 .hooks/update.py:669 tests/test_local_stack_setup.py:709 a setup rerun writes the new required check but not an existing GitLab file, and a repair-only rerun drops a pin move :: the GitHub job has worked this way since it shipped: the update PR writes the CI file, its required check and the script together, and a repair-only rerun writes only missing files by design; #972 asks for the pin in step on each update, which the update path does.
Review declined: .hooks/local_stack_setup.py:216 a GitHub workflow left after a move to GitLab stops the managed GitLab job :: the local stack rule counts an E2E job in the files of either forge, and the job decision reads the same files, so setup and the rule agree; a project that keeps its old workflows removes them to get the job.
Review declined: .hooks/forge.py:263 .hooks/gitlab_tools.py:513 tests/test_glab_rate_limit.py:184 a rate-limited write and a timed-out read get no sign-in hint :: every ship and update path reads before it writes, and those reads already end with the hint when glab has no token; a timeout is no sign-in failure, and the brief asks for the hint on a sign-in failure.
Review declined: .hooks/forge.py:238 .hooks/gitlab_tools.py:273 parallel `ci-usage` workers can each run one status check :: at most one call per worker thread, each with the same answer; a lock would add a threading import to a module that the guard hook loads.
Review declined: .hooks/local_stack_setup.py:618 `local-stack write` renders the whole managed GitLab file :: the managed file is its render, so `write` writes what the next setup run writes and no job differs after setup.
Review declined: .hooks/local_stack_setup.py:609 `local-stack write` moves the pin of an existing generated script :: #972 asks for one owner of the CLI version; `write` uses the same planner as setup, so both keep the pin in step.
Review declined: .hooks/local_stack_setup.py:140 after a Bun bump in `packageManager`, the GitLab local stack job keeps the Bun that setup wrote until setup runs again :: setup renders the managed file on each update, and the GitHub job also keeps the Bun version that setup writes into the workflow, so both forges follow the pin from the next setup run.
Review declined: .hooks/local_stack.py:31 the pin reader misses a `[tools.supabase]` table with `version` on its own line :: the local stack rule accepts the same pin forms, so the script and the rule stay in step; `mise use` writes the inline form that both read.
Review declined: .hooks/local_stack_setup.py:134 .hooks/local_stack_setup.py:219 .hooks/local_stack_setup.py:216 the GitLab job lists the project files twice and reads the managed file it discards :: this runs once per setup run, never in a hook; it costs one `git ls-files` and one small file read.

## Acceptance + steps

- [x] A managed GitLab file gets the local stack job, which runs `sh scripts/local-stack.sh e2e` and `sh scripts/local-stack.sh stop` in its after_script, and keeps it on the next setup run (#970 Reproduction step 4) → `tests/test_local_stack_setup.py::test_a_managed_gitlab_file_gets_the_job_and_keeps_it_on_the_next_run`
- [x] A managed GitLab file gets the local stack job only with a backend config and a start script (#970 Reproduction step 1) → `tests/test_local_stack_setup.py::test_a_project_gitlab_file_stays_and_a_managed_one_needs_a_backend_and_script`
- [x] A project's own GitLab file stays byte-equal and gets no job (#970 Suggestion) → `tests/test_local_stack_setup.py::test_a_project_gitlab_file_stays_and_a_managed_one_needs_a_backend_and_script`
- [x] `local-stack write` writes the job into a managed GitLab file and names both files it writes (#970 Reproduction step 3) → `tests/test_local_stack_setup.py::test_the_write_command_adds_the_job_to_a_managed_gitlab_file`
- [x] A new start script runs the mise.toml pin of the backend CLI, else Hard Eng's pin (#972 Acceptance), for Supabase and Appwrite → `tests/test_local_stack_setup.py::test_a_new_start_script_runs_the_mise_pin_of_the_backend_cli`
- [x] Setup moves only the generated CLI pin of an existing script, and a custom script stays byte-equal (#972 Fix; the custom script is the Decision below) → `tests/test_local_stack_setup.py::test_setup_moves_only_the_generated_cli_pin_of_an_existing_script`
- [x] Logic: setup time no slower → N/A — timed: `plan_local_stack` on one project, base and head, in Verification
- [x] A failed glab call with no token says that glab has no sign-in and names `GITLAB_TOKEN`, on both glab call paths (#1010 Suggestion) → `tests/test_glab_rate_limit.py::test_a_failed_glab_call_with_no_token_names_the_token_variable`
- [x] `glab auth status` runs once per process, only after a failed glab call, never after a pass (brief) → `tests/test_glab_rate_limit.py::test_auth_status_runs_once_and_only_after_a_failure`
- [x] A failed glab call with a token keeps glab's message with no sign-in hint (#1010 Suggestion: "On a sign-in failure") → `tests/test_glab_rate_limit.py::test_auth_status_runs_once_and_only_after_a_failure`
- [x] Logic: no hook calls glab, so the hint runs only in commands → N/A — searched: the guard hook reads glab command text and runs no glab call; every `forge.glab` and `glab_api_bytes` caller is a ship, update, tidy, CI usage or GitLab CI check path
- [x] A new member comment on a Done card past the grace window, read through `check`, is a request or an information item (#1158 Problem, brief) → `tests/test_trello_report.py::test_a_new_comment_on_an_old_done_card_is_listed`
- [x] Past the grace window, a thanks-only comment, our own comment, a comment we answered, a comment older than the move, and a move, image or description edit stay off the lists (#1158 Suggestion) → `tests/test_trello_report.py::test_a_new_comment_on_an_old_done_card_is_listed`
- [x] Logic: each carried red test fails on this branch before its fix → N/A — commit order and the red runs in Verification
- [x] Logic: hook work no higher → N/A — `hook_work.py` counts for pre-push, session and guard, not a test

## Baseline + execution

Result: Passed
Evidence: develop `13d8a5f06946a30d29174f50772acfaf4cae213d`: Hard Eng CI passed, https://github.com/sgaabdu4/hard-eng/actions/runs/48930903395. Failing tests first in their own commits, each re-run on this branch before its fix; the carried commits come from the local `fix/stack-gitlab-pin` branch, whose #969 commits develop already holds.
Execution: one builder; one second reader for the plan rows; each code-defect review runs through `challenge`.

## Risks + recovery

The GitLab job uses the same runner as the `hard-eng` job and needs a runner that gives Docker to the job, as the GitHub job needs the hosted runner's Docker. The default image has no Docker client, and a Docker-in-Docker service puts the stack's ports on the service host, not on localhost, so the job adds neither; no GitLab pipeline runs here, so the job is proven by its text and the blocking rules, not by a real runner. The glab hint adds one `glab auth status` call, up to 60 seconds, after a failure only. Recovery: revert the commits; there is no non-Git step.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red runs on this branch before each fix: #970 `tests/test_local_stack_setup.py` 4 failed (no `local-stack` job or check, write said only the GitHub workflow is written); #972 3 failed (the script ran `supabase@3.5.0` over the `mise.toml` pin 3.0.1); #1010 3 failed (the error held only glab's last line); #1158 1 failed (requests were empty, cards 1 and 9 expected). After the fixes: `tests/test_local_stack_setup.py`, `tests/test_gitlab_ci.py` and `tests/test_local_stack.py` 108 passed; the 24 test files that read glab, forge, gitlab_tools, merge_landing or stale_updates 564 passed; the Trello tests (`test_trello_report.py`, `test_trello_coordinator.py`, `test_trello_board.py`, `test_trello_cards.py`, `test_trello_toggle.py`, `test_trello_health.py`) and `tests/test_skill_links.py` passed. Four old glab tests now also count the one `glab auth status` call after the final failure. The old grace test's card 1 now ends with an image, which still expires. Static: ruff format and check (C901, PLR0912, PLR0915) clean; vulture at 60 lists the same names as develop; Semgrep `performance.yaml` clean on each changed hook file; `hot-paths` 0 findings; `ci_setup.py` 999 lines, `gitlab_ci.py` 1000. Setup time: `plan_local_stack` median of 200 runs, two runs per side: develop 90.3 and 108.8 ms, head 102.2 and 100.2 ms, inside develop's own spread. Hook work on the final head, rebased on develop `19d79658f`: counts head <= base: yes for pre-push, session and guard, CPU inside the control band for each; regex compiles equal (pre-push 1719, session 657, guard 27). A run before the rebase compared the old-base tree with the newer develop and said no; the rebased run settles it. Review round 4 (`challenge`) at the pre-rebase head: clean. Review round 5 at the rebased head: a thanks after a late Done-card comment left the old comment listed → `tests/test_trello_report.py::test_thanks_after_a_late_comment_on_an_old_done_card_clears_it`; the started marker was shared by the jobs of a reused checkout → `tests/test_local_stack_setup.py::test_the_gitlab_job_skips_a_proven_tree_and_stops_any_stack_it_started` now asks for the job id; both failed, then passed with `tests/test_trello_report.py`, `tests/test_local_stack_setup.py` and `tests/test_gitlab_ci.py` (111 passed). The rule text change passed the Writing Great Skills Reader (the plan's second reader, asked again); it found three unclear points, which the sentence now settles. Review round 1 (`challenge`, codex): 7 fixes, each with a failing test first in `tests/test_local_stack_setup.py` (`test_a_managed_gitlab_file_drops_the_required_check_with_its_job`, `test_the_gitlab_job_skips_a_proven_tree_and_stops_any_stack_it_started`, `test_the_cli_pin_reads_toml_literal_strings`, `test_setup_keeps_a_direct_cli_call_in_a_custom_script`) and `tests/test_trello_report.py::test_thanks_from_a_member_outside_allowed_on_an_old_done_card_is_not_listed`; 7 declines above. Review round 2: the pin mover took any wrapper name → `tests/test_local_stack_setup.py::test_setup_keeps_a_direct_cli_call_in_a_custom_script` now also holds an `appwrite_cli` wrapper, failed, then passed; 1 decline above. Review round 3: the Appwrite wrapper match let a custom `appwrite()` without the `HOME` part through → the same test holds that wrapper, failed, then passed; 1 decline above. A test helper typed the job as `dict[str, object]`, which the types gate refused; the test now reads the YAML load as the other job test does. After the fixes, `tests/test_local_stack_setup.py`, `tests/test_gitlab_ci.py`, `tests/test_local_stack.py` and `tests/test_trello_report.py` passed. Tool comparison for the `No token found` reading, real glab 1.135.0, 2 inputs, 2 agree: no token gives the hint; a token in `GITLAB_TOKEN` gives none.
E2E: N/A — setup output, a CI file, a CLI error and a coordinator report; no user journey.
Real service: Passed — GitLab through glab 1.135.0, read-only, with no sign-in (empty `GLAB_CONFIG_DIR`, no token variable): `forge.glab_api_json` on a missing gitlab.com project failed with `rate limited by unauthenticated_traffic_per_ip`, gave up, ran `glab auth status --hostname gitlab.com` once, and ended `glab is signed out of gitlab.com: set GITLAB_TOKEN to an access token for it`; the same read with a token in `GITLAB_TOKEN` ran the status call once and kept glab's message with no hint. Trello: no changed call; `report.py` reads the same snapshot.
AI calls: N/A — the change adds no AI call.
Retro: The plan rows missed 8 source items and 6 proofs → the HE-SOURCE-COVERAGE second reader step, which caught them before build. The first #1010 fix ran `glab auth status` on a rate-limit refusal that a retry then passed → `tests/test_glab_rate_limit.py::test_a_rate_limited_read_waits_the_time_glab_gives_and_tries_again` now counts every call. The rewritten Done-card rule sentence left three points unclear → the Writing Great Skills Reader step. Review round 1 found a GitLab job dropped with its check still required, the job's tools, proof and stop gaps, single-quoted pins, a rewritten custom CLI call and an outside member's thanks → the five tests named in Evidence.
Delivery target: Merge
Delivery: Pending — required remote proof.
