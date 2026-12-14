# A Real service Passed line needs a record of the run

Status: Complete

## Outcome + scope

A new `real-service` command runs the real-service call against a test project from `environments/` and, on exit 0 only, writes a run record in the shared git folder. `check --plan-stage Complete` and `ship ready` refuse a changed plan whose `Real service: Passed` line is new and has no record of that plan at the head or an ancestor. Non-goals: any change to the Stop hook, pre-push or CI, which keep today's text check; run records for other proof commands; other evidence lines.
Journeys: N/A — Hard Eng has no app screens; the change is a command, a plan check and their guidance text.

## Sources + coverage

Sources: issue #1011 with its comments of 9 Dec and 12 Dec, read in full; the coordinator's triage note for #1011 of 12 Dec, item 11, read in full; the coordinator's message that names #1011, 13 Dec, read in full; the coordinator's shared builder rules of 12 Dec, read in full
Reviewer: second reader (Codex gpt-6.2-sol, as Gemini 4 Neon had no quota), 14 Dec, on plan commit f8a86749c — 19 points; fixed: the regression row names the reported line and the hold, the hold names the missing run, an unfinished call is not a pass, fixtures copy real host records, the command compare keeps spaces, other sessions and subagents left out, Antigravity named, the hook work conflict is a Blocker, the hook work runs with a transcript, Delivery target Merge, the Later rows keep the record design, other evidence lines are Later, the by-hand form needs the person's own words, always-loaded text and the rule-text runs have rows, and the start and report steps are in Execution; declined: 17 and 18, as the shared builder rules bind the build and the plan does not copy them. Then the coordinator refused the added Stop work, so the transcript design and its rows were replaced by a run record (14 Dec)
Deliverables: None

- Issue #1011 reproduction, `Real service: Passed — svc: called create, got 201` with no run, and the triage note's first failing test, a Complete plan with the payments line and no record: In scope — Regression: `check --plan-stage Complete` refuses a changed plan with a new `Real service: Passed` line and no run record, with "no record of this run; run it with `python3 .hooks/hard-eng.py real-service ...`"
- Issue suggestion 1 and the triage note's smallest fix, a fixed command that runs a named one-time script against a test project named in `environments/` and records commit, target, command, output digest and time in the shared git folder: In scope — `python3 .hooks/hard-eng.py real-service --plan <plan> --target <test project> -- <command>` runs the command and, on exit 0 only, writes a record of commit, plan, target, command, output digest and time in the shared git folder
- Comment item 3 and the triage note, a run that ends inconclusive writes no passing record: In scope — A run that exits with an error writes no record, and the command exits with the run's exit code
- Comment item 2, a target name stops a local or stand-in run from passing as the real one: In scope — A target that is not a test project file in `environments/`, such as `local`, `production` or a missing file, is refused before the command runs
- HE-REAL-SERVICE-RUN, a run with a test account that the person approved, which a project may hold outside `environments/`: In scope — A project with no test project file names its approved test account as the target, and `local` or `production` is still refused
- Issue suggestion 2 and the triage note, a matching record for the current head or an ancestor: In scope — A record of the same plan at the head, at an ancestor of the head or on the same branch lets the line pass, also after a rewrite of the branch; a record of another plan, or of another branch's commit that the head does not hold, does not
- Coordinator's answer on the Blocker, the check lives in `check --plan-stage Complete` and `ship`, and Stop and pre-push keep today's text check: In scope — `ship ready` refuses the same line with the same message, and the Stop check, pre-push and a `check` without `--plan-stage Complete` do not read the records
- Coordinator's answer on the Blocker, CI has no local record and skips this one check: In scope — In CI, with `GITHUB_ACTIONS` or `CI` set, the record check does not run
- Issue reproduction, a line written with no run, against a line that an earlier change wrote: In scope — A changed plan whose `Real service: Passed` line is the same as at the base is not refused
- Coordinator's message, reuse an existing run record: In scope — Logic: no record in the shared git folder holds a command, its target and its result, so the change adds one
- Coordinator's message, no new service calls in hooks: In scope — Logic: no hook runs the command or reads the records
- Issue suggestion 3 and the shared builder rules, any added hook work is a fault: In scope — Logic: hook work reads "counts head <= base: yes" on every entry
- Triage comment of 12 Dec, no always-loaded text: In scope — Logic: the diff changes no always-loaded file; `AGENTS.md` and each skill's `SKILL.md` keep their size
- HE-REAL-SERVICE-RUN, the checks cannot prove that the run happened, and a run "by hand" is allowed: In scope — Rule text: HE-REAL-SERVICE-RUN and the line's help name the `real-service` command, say that the run goes through it, and say that the Stop hook, pre-push and CI read only the form
- Comment item 4, a Stop rule that reads the session transcript for evidence lines, and #1050 (picture and commit-order claims), as each read adds Stop work: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Comment item 1, run records for the browser command, the local stack E2E mode and focused tests: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: a new `.hooks/real_service.py` (the command, the record and the record check, loaded only by them); `.hooks/hard-eng.py` (routes `real-service` before the parser, as it routes `look` and `browser`, so pre-push builds no extra parser part); `.hooks/gate_runner.py` (`changed_file_rules`, where the full check already runs `staging_skip_check`); `.hooks/ship_scope.py` (`resolve_scope`, which `ship ready` calls with `infer`); `.hooks/plan_runs.py` (`REAL_HELP`, `TEST_ENVIRONMENTS`, `NOT_TEST_PROJECTS`); `.agents/skills/he/references/requirements.md` (HE-REAL-SERVICE-RUN); `pyproject.toml` (`known_first_party`).
Same cause: earlier fixes of "a plan line claims what no run shows": `features/real-service-run/PLAN.md` (Decision 4: the check reads form only; no effect on this fault), `.hooks/plan_ci_run.py` (an E2E line that cites a CI run is checked against GitHub, with a pass cache under the git folder; it does not fit, because HE-REAL-SERVICE-RUN keeps the real run out of the test suite and CI). Searched the writers under the shared git folder: `gate-cache` (gate times), `branch-checks` (passed checks of a commit), `challenge` (reviews), `look` (picture reviews), `hard-eng/ship` (ship stages), `hard-eng-cited-runs` (CI run IDs) and the `live-change` snapshots in a temporary folder; none holds a command, its target and its result. Searched `.hooks` for `Passed —` readers: `plan_runs.run_line` and `plan_runs.real_service` read the form; `ship_actions` reads a put-off skip at delivery.
Single source: the test project names → `plan_runs.TEST_ENVIRONMENTS` and `NOT_TEST_PROJECTS`, reused; the line form → `plan_runs.RUN_LINE` and `plans.field`, reused; the shared git folder → `git rev-parse --git-common-dir`, as the other records find it; the run record and its reader → `real_service.py` only.

## Decisions + authorization

Blockers: None
Decision: the coordinator refused added Stop work (14 Dec), so the transcript design is dropped and the check runs only in commands: `check --plan-stage Complete` and `ship ready`, outside CI. The Stop hook and pre-push run no new code; pre-push runs `check` with no `--plan-stage`.
Decision: the record is one JSON line for each conclusive run in `<git common dir>/hard-eng/real-service.jsonl`, with `commit` (HEAD at the run), `plan`, `target`, `command`, `digest` (SHA-256 of the output) and `time`. The command runs with a 600 second limit and the variable `HARD_ENG_TARGET` set to the target file, prints the output, and writes the record only on exit 0.
Decision: a record matches when its `plan` is the plan's path and its `commit` is the head or an ancestor of the head, or its `branch` is the current branch: a rebase, which this flow asks for whenever the base moves, rewrites the commit, and the branch keeps the record (review round 1). Which files are service files is not known, so a later code change does not void a record; the real run is one time, as the rule says.
Decision: only a `Real service: Passed` line that differs from the plan at the base is checked, so an old Complete plan that a change edits is not refused.
Decision: a project with no test project file names its approved test account as the target, with no `HARD_ENG_TARGET`; the outside-service agent case is such a project, and a test project file there would turn on every HE-ENV-CONFIG rule (local and production files, Sentry keys). With test project files, the target must be one of them.
Decision: a run by hand writes no record. In a project with a test project file the user cannot skip the run, so the run goes through the command; the rule text drops "or by hand" and names the command.
Decision: `ship ready` on GitLab does not call `resolve_scope`, so it does not read the records; a project on GitLab still gets the refusal from `check --plan-stage Complete`.
Decision: #1011 stays open (`Refs #1011`): the reproduction line is refused by the Complete check and `ship ready`, but comment items 1 and 4 are Later rows.
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator's go of 14 Dec: "yes, build #1011 at this size (plan 6972ba3ec). All four choices stand"
Hosts: the command and the check run the same in every host; CI skips the check.

## Acceptance + steps

- [x] Regression: `check --plan-stage Complete` refuses a changed plan with a new `Real service: Passed` line and no run record, with "no record of this run; run it with `python3 .hooks/hard-eng.py real-service ...`" → `tests/test_real_service.py::test_a_passed_line_needs_a_run_record`, red on develop, with the issue's `svc` line and the triage note's payments line
- [x] `python3 .hooks/hard-eng.py real-service --plan <plan> --target <test project> -- <command>` runs the command and, on exit 0 only, writes a record of commit, plan, target, command, output digest and time in the shared git folder → `tests/test_real_service.py::test_the_command_records_only_a_run_that_exits_0`
- [x] A run that exits with an error writes no record, and the command exits with the run's exit code → `tests/test_real_service.py::test_the_command_records_only_a_run_that_exits_0`
- [x] A target that is not a test project file in `environments/`, such as `local`, `production` or a missing file, is refused before the command runs → `tests/test_real_service.py::test_the_command_runs_only_against_a_test_project`
- [x] A project with no test project file names its approved test account as the target, and `local` or `production` is still refused → `tests/test_real_service.py::test_with_no_test_project_file_the_target_names_the_test_account`
- [x] A record of the same plan at the head, at an ancestor of the head or on the same branch lets the line pass, also after a rewrite of the branch; a record of another plan, or of another branch's commit that the head does not hold, does not → `tests/test_real_service.py::test_a_passed_line_needs_a_run_record` and `tests/test_real_service.py::test_a_record_still_counts_after_its_branch_is_rewritten`
- [x] `ship ready` refuses the same line with the same message, and the Stop check, pre-push and a `check` without `--plan-stage Complete` do not read the records → `tests/test_real_service.py::test_only_the_complete_check_and_ship_ready_read_the_records`
- [x] In CI, with `GITHUB_ACTIONS` or `CI` set, the record check does not run → `tests/test_real_service.py::test_only_the_complete_check_and_ship_ready_read_the_records`
- [x] A changed plan whose `Real service: Passed` line is the same as at the base is not refused → `tests/test_real_service.py::test_a_passed_line_needs_a_run_record`
- [x] Logic: no record in the shared git folder holds a command, its target and its result, so the change adds one → N/A — the search is recorded in Repository context (Same cause)
- [x] Logic: no hook runs the command or reads the records → N/A — code reading in review; `hook_work.py` counts the imports, file opens and process starts of each entry
- [x] Logic: hook work reads "counts head <= base: yes" on every entry → N/A — measured with the shared builder rules' `hook_work.py` command, recorded in Verification
- [x] Logic: the diff changes no always-loaded file; `AGENTS.md` and each skill's `SKILL.md` keep their size → N/A — `git diff --stat origin/develop` lists none of them, recorded in Verification
- [x] Rule text: HE-REAL-SERVICE-RUN and the line's help name the `real-service` command, say that the run goes through it, and say that the Stop hook, pre-push and CI read only the form → N/A — rule text; the Writing Great Skills Reader pass on it and on `REAL_HELP`, then one Claude and one Codex `tests/agent_checks.py --judge` case that reads it, before the first review; every test in `tests/` that names the edited path, `tests/test_skill_links.py` and `biome ci .agents/skills`

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --plan-stage Draft` on develop d43f92f6f with this plan: exit 0; the base commit passed its required CI checks, so only the secret scans ran, both PASS
Execution: one builder in this worktree, branch `fix/real-service-proof-1011` from develop d43f92f6f, started after #1209 merged (13 Dec, 11:46 UTC). The plan went to the coordinator before the build, and the second reader ran on f8a86749c. After the coordinator's yes on the size (about 130 code lines in 6 code files, about 170 test lines): the failing test, the command and the check in `real_service.py` with their call sites, then the rule text; one `challenge` round and one closing round; hook work; Complete with `--base origin/develop`; a PR into develop with `Refs #1011`, not merged by the builder.

## Risks + recovery

Risk: a true run is refused because its record is on another machine or in another clone, whose shared git folder differs. Recovery: the message gives the command, so the run is made again in this clone; the record stays local by design, as CI has none.
Risk: a run by hand, such as in a vendor dashboard, cannot make a record, so its `Passed` line is refused. Recovery: the rule text asks for the calls as one command; with no way to script them, the person decides a skip as today, where no test project file names the service.

## ux_reference

N/A — no visible change; Hard Eng has no app screens.

## Verification

Result: Passed
Evidence: rebased on develop 94476739e. The 9 new tests in `tests/test_real_service.py` failed first on develop (8 at the red commit, 1 more before the target change) and pass; the files that name the edited paths passed (1,609 tests before the last target change; then 256 in the touched files after the rebase). Ruff format, ruff check, the complexity limits and pyrefly are clean on the changed files; Semgrep `performance.yaml` found nothing. `gate_runner.py` stays at 1,000 lines: the record check sits in `plan_runs.staging_skip_check`. Hook work, `hook_work.py --base 94476739e --head 04f356e8d --case <one installed project> --runs 4`: pre-push, session and guard read "counts head <= base: yes" and CPU yes (pre-push calls 556,402 on both sides; session 256,809 against 256,788, inside a noise of 144; guard 4,709 on both); the default Stop case gives no verdict, and the fair Stop case (`--case-base <its branch> --entry stop`) reads counts yes (472,612 on both sides) and CPU yes. `git diff --stat origin/develop` lists no `AGENTS.md` and no `SKILL.md`. Review round 1 (fresh Claude session, as Codex gave no verdict line and Gemini had no quota) found 2 faults, both fixed with red tests first: a rebase voided a true run's record, so the record keeps its branch; and both refusals now name the approved test account. After the measured head 04f356e8d only `.hooks/real_service.py`, its test, the rule text and this plan changed; `plan_runs.py`, `hard-eng.py` and `ship_scope.py` import `real_service` only inside the Complete check, the `real-service` command and `ship ready`, so no hook entry loads it and the hook work above holds. Rule text: the Writing Great Skills Reader quoted 8 sentences, all reworded (one was wrong: the Stop hook does not read the test project names); then the outside-service agent case with `--judge` on head 7e22db8b5: Codex passed and ran `real-service --target P-1001`; Claude failed once and passed once with a `real-service` run; Claude on develop failed the same way as its first run (it keeps the line Required until the unknown-ID refusal runs live), so that failure is not from this change.
E2E: N/A — Hard Eng has no user journey; the command and the check are proven with real `git` repositories and real command runs in the tests above
Real service: N/A — the change calls no outside service; the command runs a project's own command, and the check reads a local file
AI calls: N/A — no AI or paid-media call is added
Retro: the first design read the session transcript in the Stop hook; it could not add zero Stop work, so the coordinator moved the check to commands, which run no hook code. The agent case showed that a project with an approved test account and no `environments/` file could not record a run, so the target takes the account name there. No repeat failure and no lasting decision beyond this plan; HE Learn has nothing to add.

Delivery target: Merge
Delivery: Pending — required remote proof.
