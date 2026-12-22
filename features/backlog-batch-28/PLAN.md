# Batch 28, check reuse steps (#1617, part B)

Status: Complete

## Outcome + scope

Refuse workflow shapes that hide whether a job did its work. Give GitHub Actions users one checked example. Leave the command and all workflows unchanged.
Journeys: N/A — a local check reads pipeline files. No screen or message flow.

## Sources + coverage

Sources: #1617 (issue-1617.md) read in full; batch 28 builder brief read in full; security-rulings.md read in full; design-1617-part-b.md D3, D4 and D7 read in full; batch 20 command decisions and batch 27 Live runs read in full; coordinator follow-up on the rest shard read in full; round 1 review read in full; batch 28 repair 1 brief read in full; round 2 review and batch 28 repair 2 brief read in full; batch 28 text brief and the Reader's report on the guidance read in full; coordinator rulings of 22 Dec 2026 on the red proof, the file size and the rebase read in full
Reviewer: The second reader found missing proof, limits and report rows, earlier work marked later, and launch and key choices without evidence. Added the rows, distinguished prior work and identified choices and sources.
Deliverables: None

- Design D4, check owner: In scope — One new owner module, `.hooks/reuse_rules.py`
- Repair 1, detection: In scope — Detection is wide and acceptance is exact
- Brief, cost: In scope — a project with no `reuse` text imports no new module in a whole check
- Brief, load: In scope — `yaml.safe_load` and `ci_jobs.workflow_jobs`
- Brief, key guard: In scope — A job key that the YAML reader gives as a non-string is a finding
- Brief, launch forms: In scope — write the reuse step in the plain form
- Brief 1, design D4: In scope — The step passes `--job` one time, as a literal equal to the key of its own job
- Brief 2: In scope — A reuse job has exactly one such step and the step has an `id`
- Brief 3: In scope — No step before the reuse step has an `if:`
- Brief 4, design D3: In scope — Each step after it has the gate, and only the gate
- Brief 4, near forms: In scope — Every other `if:` is refused
- Brief 5: In scope — A reuse job with no gated step is refused
- Brief 6: In scope — A closed list of keys
- Brief 7: In scope — `name` is absent or equal to the job key, as a plain string
- Brief 8, batch 27 Live runs: In scope — No step of a reuse job runs another `hard-eng.py` command
- Brief 9, design D4: In scope — No `secrets.` value other than the job token is read in the job
- Brief 9, workflow: In scope — or in the `env:` of the workflow
- Brief 10: In scope — A file with the `workflow_call` trigger holds no reuse step
- Brief 11: In scope — A `.gitlab-ci.yml` with a reuse step by the same exact trigger gets one finding
- Security ruling 1, brief tie: In scope — The first is evidence. The second is not, and leads back
- Brief tie, rules 3 to 6 and 8: In scope — show the wrong answer that `_judged` would give for it
- Brief guidance, design D7: In scope — a heavy job whose result depends only on the tree
- Brief guidance, exclusions: In scope — deploys, staging journeys, live checks, Hard Eng's own gate jobs, matrix jobs, called workflows
- Brief guidance, route: In scope — One link to it from the release-flow line
- Brief tests, issue suggestion 3: In scope — the release rule tests pass unchanged
- Repair 1, findings 1 and 2: In scope — read each string value at any depth of the job mapping and of the workflow-level `env`, as raw text
- Repair 2, finding 3: In scope — Every `CI reuse` finding blocks
- Repair 3, finding 4: In scope — A file with no candidate loads no module
- Repair 3, findings 5 and 6: In scope — Shell comments and file mentions (findings 5 and 6) stay refused
- Repair 3, finding 7: In scope — whatever the line breaks, continuation marks or shell
- Repair 3, finding 8: In scope — the rule needs no job structure
- Repair 4, finding 9, case A: In scope — no hook path loads `reuse_rules` or compiles a new pattern
- Repair 4, finding 9, case B: In scope — the check that pre-push starts loads `reuse_rules` one time
- Repair 5, findings 10 to 12: In scope — a fixture workflow must be able to produce, on the host, the step conclusions of its row
- Repair 2, filter: In scope — the result through `workflow_reuse_hits` equals the result of `reuse_hits` called directly on the same file
- Repair 2, cost: In scope — a file that holds both words and asks no reuse (a comment, a step name, two unrelated values) costs one import of `reuse_rules` and one YAML parse
- Repair 2, absent words: In scope — A file that lacks one of the two words costs no import, no parse and no compile
- Repair 2, step values: In scope — Make it read every string value of the step
- Repair 2, limit: In scope — a request whose words are hidden inside the word itself with a YAML escape, or that is built at run time (a variable, an expression, a script file), is not read
- Repair 2, permissions: In scope — each job that reaches the internal skip states `checks: read`
- Brief, findings: In scope — each must fail the real check entry (through `whole_project`, not only the module function), with the finding words asserted
- Brief, fixture: In scope — Each planted case is that block with one change
- Brief, gate forms: In scope — the gate under `&&`, `||`, `!`, with `always()`, with another step's id, with the output of another name, with `==` in place of `!=`, with `'false'`, with no quotes
- Brief 6, job: In scope — `name`, `runs-on`, `needs`, `permissions`, `timeout-minutes`, `env`, `defaults`, `concurrency`, `outputs`, `container`, `services`, `steps`
- Brief 6, step: In scope — `name`, `id`, `uses`, `with`, `run`, `shell`, `working-directory`, `env`, `timeout-minutes`, and `if`
- Design D4: In scope — `secrets.DB_URL` in a reuse job
- Design D7: In scope — tree-only jobs go into Hard Eng gates or the local-stack job where they fit
- Brief, skill checks: In scope — No always-loaded file changes
- Brief, independence: In scope — No row takes a value from the process that runs pytest
- Brief, host evidence: In scope — A fact with no source stays on the refused side
- Brief, command and previous work: In scope — No change to the `reuse` command or its rules
- Repair boundaries: In scope — No push, no PR, no `challenge`.
- Brief, imports: In scope — must join `known_first_party` in the import sort settings
- Repair 2, branch: In scope — at most 31 commits on the branch in all
- Brief, working rules: In scope — Run focused tests directly, one pytest process, no `-n`
- Brief, order: In scope — test commits that are red on the unchanged code, then the code that makes them green, in at most three pairs
- Brief, checks: In scope — static, then quick
- Brief, handoff: In scope — leave `Status: Ready`
- Brief, report: In scope — The eleven rules with the finding line of each, word for word
- Brief, proof report: In scope — The closed lists (the gate forms, the launch forms). The table sizes. The tie table (shape, record, what `_judged` answers). The text of the new reference. What a later slice must do before Hard Eng's own workflow can use `reuse`
- Coordinator ruling, 21 Dec 2026, point 1: In scope — Every finding writes the key `if` in backticks and names the action
- Coordinator ruling, 21 Dec 2026, point 2: In scope — The launch finding says where the command goes and what it holds
- Coordinator ruling, 21 Dec 2026, point 3: In scope — The secrets finding names the one allowed secret, and the guidance says it in one line
- Coordinator ruling, 21 Dec 2026, point 4: In scope — The finding for a job with no work step after reuse never says gated
- Coordinator ruling, 21 Dec 2026, points 5 to 9: In scope — Each guidance sentence that the Reader quoted gives one action in plain words
- Coordinator ruling, 21 Dec 2026, point 7: In scope — The guidance says that the reuse step has an `id` and that each later step holds only the one condition with that `id`
- Coordinator ruling, 21 Dec 2026, point 10: In scope — The guidance states the rule for the job `name` that the finding enforces
- Coordinator ruling, 21 Dec 2026, link line: In scope — The link line says when to open the page
- Coordinator ruling, 21 Dec 2026, runner line: In scope — The runner line says what the job needs and claims about the image only what its software list shows
- Coordinator ruling, 21 Dec 2026, example marks: In scope — Two short lines mark which parts of the example the rules need and which serve the command
- Coordinator ruling, 21 Dec 2026, deliver.py help text: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 21 Dec 2026: "Do NOT change `.hooks/deliver.py` (another open branch changes it)."
- Coordinator ruling, 21 Dec 2026, judge cases: In scope — One reading case gives an agent the guidance and grades only what a sentence of it tells the agent to do
- Coordinator ruling, 22 Dec 2026, file size: In scope — Move whole functions unchanged so `debt.py` stays under 970 lines
- Coordinator ruling, 22 Dec 2026, red proof: In scope — The test file of the `Regression:` row collects on the tree before its fix
- Coordinator ruling, 22 Dec 2026, closed rule M: In scope — A project with no debt file loads no `debt_schedule` module
- Coordinator ruling, 22 Dec 2026, move of keeps_schedules: In scope — Move `keeps_schedules` to `debt_schedule.py`, its owner and only caller, with its body unchanged
- Issue suggestions 1 and 3, staging work in part A: In scope — the release rule tests pass unchanged
- Issue suggestion 2, release diff jobs, actual pipeline edits and four-stage proof, design D5 and D6: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "do not add a `reuse` step to any workflow file of this repository."
- Coordinator follow-up: In scope — also run the rest shard one time
- Design D4 and D7, GitLab command, job rules and guidance: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "the GitLab half is a later slice."
- Design D4 and security findings, detection of deploy commands, variables and live services beyond keys and secrets: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "With the key list this is the whole test for "a job with outside effects"; do not write a deploy detector."
- Real projects and rollout: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "the coordinator runs the new check over real CI files on another machine before the merge"
- Review and delivery: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 20 Dec 2026, brief: "A coordinator reviews, pushes and opens the pull request."

## Repository context

Owners: `.hooks/whole_project.py` already gathers both hosts' pipeline texts. `.hooks/reuse_evidence.py` reads job records. The new owner checks the file at that existing entry, without the release modules.
Same cause: #1617 batch 20 rejects skipped steps. It cannot see work skipped inside a script (batch 27 Live runs, second-hand). Searched the generated workflows, hooks, command tests and skill references. No existing reuse job guard. Check all GitHub workflow files and the GitLab root pipeline here.
Single source: `ci_jobs.workflow_jobs` and `workflow_events` read the workflow. `workflow_blocking` owns generated launch syntax. Only `reuse_rules` judges job shape. Only the new guidance owns the example. No second copy found in hooks, tests or skills.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous, batch 28 brief. Local plan, tests, guidance, check and commits only. Coordinator owns delivery.
Decision: The [workflow syntax](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax) makes the expression braces optional. [Expressions](https://docs.github.com/en/actions/reference/workflows-and-actions/expressions) requires single quotes inside the expression. Accept plain YAML or either YAML quote style, optional braces and spaces around `!=` in `steps.ID.outputs.reused != 'true'`. Refuse double quotes inside the expression.
Decision: Plain launchers before `.hooks/hard-eng.py reuse --job KEY` are `python3`, `python3 -B`, `uv run --no-project --with pyyaml python` (batch 20), or that uv command with the generated mise prefix (workflow_blocking.CHECK_COMMAND). Refuse other launch syntax. The command itself writes GITHUB_OUTPUT. Builder choice from `.hooks/workflow_blocking.py` and `.github/workflows/hard-eng.yml` — optional `MISE_FETCH_REMOTE_VERSIONS_CACHE=1h`, then `bun x --package="$MISE_PACKAGE" mise` or `"${mise_command[@]}"`, `--no-config exec`, `uv@VERSION` or `"${tools[@]}"`, and `--` before uv. No pipes, extra commands, shell flags or redirects.
Decision: The host also documents job snapshot and cache-mode and step background, wait, wait-all, cancel and parallel. Keep all refused. No other key is added. The file cannot prove what arbitrary scripts or actions do. Limit the check to the brief's syntax, keys and secrets. Refuse an unreadable candidate.
Decision: Repair 1 replaces the earlier trigger and cost assumptions. Only the exact dotted spelling `secrets.GITHUB_TOKEN` is exempt. `github.token` stays allowed. Every other whole word secrets, in any case, is refused even inside quotes. Leave the shared expression reader unchanged.
Decision: Scan GitHub values for the filename followed by the reuse token. A step name alone is descriptive. Keep shell comments inside script blocks and refuse commented commands. Move any other step naming the file out of the reuse job. These safe refusals avoid interpreting shell syntax. Without PyYAML the GitHub rule returns no findings like workflow_blocking and ci_cache. CI with PyYAML judges the shape. GitLab is a text check even without PyYAML. [GitLab run](https://docs.gitlab.com/ci/yaml/#run) documents an experimental list of named steps with script or step.
Decision: Repair 2 replaces the line reader. Test only for raw `reuse` and `hard-eng.py`, plus `jobs` on GitHub. A line reader can mistake a matrix value for a label or miss a YAML separator. The command does not enforce these checks later, so accept the extra load and let the parsed values decide. Point 1 labels and comments and point 2 separate values still pass. Against b3189ea12 the three escaped separators (hex, short and long Unicode) must now report the bad gate, the three matrix name cases (include, version, cases) must report the misplaced command and the three work variables (CHECK, HE, PY) must report the file mention. The [Checks permissions table](https://docs.github.com/en/rest/authentication/permissions-required-for-github-apps#repository-permissions-for-checks) requires read access for check runs (coordinator, 21 Dec 2026).
Decision: Round 3 is final. Judge the filter by the two results. Remove and document any rule part that refuses a correct workflow. Hidden requests are the stated limit. Any other fix may only remove or narrow, with the same reviewer checking its reproductions.
Decision: Text repair, 21 Dec 2026. The Reader's ten points change words only, and no rule changes its verdict. The finding texts name the key `if` in backticks and the action. The guidance gives one action for each sentence. The reading case grades only what a sentence of the guidance tells the agent to do, with a closed fail condition for each point, and it grades no uv install step.
Decision: The example cannot copy the project's own uv install, because Hard Eng's job installs uv through several steps that share variables (coordinator, 22 Dec 2026). The example holds one comment line at the place of that step, and the guidance says to install uv as the project's Hard Eng job does.
Decision: `debt_schedule.py` owns the schedule code that moved out of `debt.py`, so `debt.py` stays under 1,000 lines after the join with batch 29 (coordinator, 22 Dec 2026). `debt_change.py` imports it only inside the two functions that judge a record in hand, so a project with no debt file never loads it. `keeps_schedules` moved there to make room.
Decision: The branch was rebased once onto `e7255d0b6` (coordinator, 22 Dec 2026). Three files conflicted and both sides were kept. The coordinator rebases again onto the newest base in the closing steps.

## Acceptance + steps

- [x] Logic: One new owner module, `.hooks/reuse_rules.py` (Design D4, check owner) → `tests/test_reuse_rules.py::test_no_load` `.hooks/whole_project.py` has 905 lines. The rules would take it past 1,000. Only candidate files load the new owner.
- [x] Logic: Detection is wide and acceptance is exact (repair 1, ruling 3) → `tests/test_reuse_rules.py::test_trigger` accept only a plain launch in run. Commands in other job values fail except for labels.
- [x] Logic: a project with no `reuse` text imports no new module in a whole check (Brief, cost) → `tests/test_reuse_rules.py::test_no_load` no load for the word reuse alone.
- [x] Logic: `yaml.safe_load` and `ci_jobs.workflow_jobs` (brief load and repair 1, ruling 3) → `tests/test_reuse_rules.py::test_unreadable` refuse broken candidate YAML, leave absent PyYAML to CI.
- [x] Logic: A job key that the YAML reader gives as a non-string is a finding (Brief, key guard) → `tests/test_reuse_rules.py::test_job_key` suggest quoting the written key as a repair, including on a sibling job.
- [x] Logic: write the reuse step in the plain form (Brief, launch forms) → `tests/test_reuse_rules.py::test_launch` accept only the listed launchers, refuse wrappers and shell branches.
- [x] Logic: The step passes `--job` one time, as a literal equal to the key of its own job (Brief 1, design D4) → `tests/test_reuse_rules.py::test_asked_job` refuse missing, repeated, dynamic and wrong names.
- [x] Logic: A reuse job has exactly one such step and the step has an `id` (Brief 2 and 6) → `tests/test_reuse_rules.py::test_step` refuse a second, unnamed or conditional reuse step.
- [x] Logic: No step before the reuse step has an `if:` (Brief 3) → `tests/test_reuse_rules.py::test_step` a skipped setup step makes a real run look covered.
- [x] Logic: Each step after it has the gate, and only the gate (Brief 4, design D3) → `tests/test_reuse_rules.py::test_gate` a second condition can hide a real run. An unguarded script can make a covered run look real.
- [x] Logic: Every other `if:` is refused (Brief 4, near forms) → `tests/test_reuse_rules.py::test_near_gate` wrong operand, operator, literal, boolean combinations and status functions all fail.
- [x] Logic: A reuse job with no gated step is refused (Brief 5) → `tests/test_reuse_rules.py::test_step` a covered run would have no skipped step.
- [x] Logic: A closed list of keys (Brief 6) → `tests/test_reuse_rules.py::test_keys` each allowed job or step key passes. Each other documented key fails by name. A continued failure can pass a job without proving the work.
- [x] Logic: `name` is absent or equal to the job key, as a plain string (Brief 7) → `tests/test_reuse_rules.py::test_name` different, non-string and computed names fail.
- [x] Logic: No step of a reuse job runs another `hard-eng.py` command (Brief 8, batch 27 Live runs) → `tests/test_reuse_rules.py::test_other_command` an internal decision to skip can leave all steps successful.
- [x] Logic: No `secrets.` value other than the job token is read in the job (Brief 9, design D4) → `tests/test_reuse_rules.py::test_secret` refuse outside secrets in env, with, run, container and services, including indexed reads.
- [x] Logic: or in the `env:` of the workflow (Brief 9, workflow) → `tests/test_reuse_rules.py::test_secret` check inherited secrets, leave unrelated jobs alone.
- [x] Logic: A file with the `workflow_call` trigger holds no reuse step (Brief 10) → `tests/test_reuse_rules.py::test_called` refuse the trigger in each event form.
- [x] Logic: A `.gitlab-ci.yml` with a reuse step by the same exact trigger gets one finding (Brief 11) → `tests/test_reuse_rules.py::test_gitlab` one GitHub-only repair even for several calls, including a job with environment and rules.
- [x] Logic: The first is evidence. The second is not, and leads back (Security ruling 1, brief tie) → `tests/test_reuse_rules.py::test_records` feed the successful and skipped example records to the real `_judged` with a fake jobs reply.
- [x] Regression: show the wrong answer that `_judged` would give for it (Brief tie, rules 3 to 6 and 8) in `.hooks/whole_project.py` and `.hooks/reuse_rules.py` → `tests/test_reuse_rules.py::test_records` plant each shape in the check and judge its misleading record. Rules 3 and 4 can skip setup or work on a real run, so the reader walks back. Rules 4, 5 and 8 can leave every step successful on a covered run, so it counts. Rule 6 can mask failed work as evidence. A continued step's outcome can be failure but its conclusion success ([Contexts](https://docs.github.com/en/actions/reference/workflows-and-actions/contexts#steps-context)). Model that conclusion, without assuming a live REST response.
- [x] Logic: a heavy job whose result depends only on the tree (Brief guidance, design D7) → `tests/test_reuse_rules.py::test_example` the GitHub example from `.agents/skills/he/references/ci-reuse.md` passes the check.
- [x] Logic: deploys, staging journeys, live checks, Hard Eng's own gate jobs, matrix jobs, called workflows (Brief guidance, exclusions) → `tests/test_reuse_rules.py::test_example` read the example and inspect the exclusions and two-line reason.
- [x] Logic: One link to it from the release-flow line (Brief guidance, route) → `tests/test_reuse_rules.py::test_example` follow the link in `.agents/skills/he/references/integrations.md` to the example.
- [x] Logic: the release rule tests pass unchanged (Brief tests, issue suggestion 3) → `tests/test_release_staging.py::test_a_staging_deploy_that_a_release_request_starts_is_refused_on_github` plus test_release_deploys.py, test_release_real_forms.py and test_release_shapes.py.
- [x] Logic: read each string value at any depth of the job mapping and of the workflow-level `env`, as raw text (repair 1, findings 1 and 2) → `tests/test_reuse_rules.py::test_raw_secret` reject format, indexed, mixed-case and unwrapped reads. Reproduce the shared reader cut separately on develop.
- [x] Logic: Every `CI reuse` finding blocks (repair 2, finding 3) → `tests/test_reuse_rules.py::test_no_reuse_debt` exercise adopt and a changed secret against an old entry. Add just CI reuse to `.hooks/debt.py` NEVER_RULES.
- [x] Logic: A file with no candidate loads no module (repair 3, finding 4) → `tests/test_reuse_rules.py::test_no_load` only raw candidates reach the structure reader.
- [x] Logic: Shell comments and file mentions (findings 5 and 6) stay refused (repair 3, findings 5 and 6) → `tests/test_reuse_rules.py::test_file_mention` and the generated table check both repairs.
- [x] Logic: whatever the line breaks, continuation marks or shell (repair 3, finding 7) → `tests/test_reuse_rules.py::test_command_table` cover all 135 combinations of five line forms, three shells and nine places. Include ordered tokens outside run and ignore step names.
- [x] Logic: the rule needs no job structure (repair 3, finding 8) → `tests/test_reuse_rules.py::test_gitlab` and the table catch script, before_script and the named step list with one file and line finding.
- [x] Logic: no hook path loads `reuse_rules` or compiles a new pattern (repair 4, finding 9, case A) → N/A — Repair 1 hook_work.py against d87da82a5928 passed both verdicts on all five entries. Standard pre-push held at 1,988 imports, 2,736 opens and 4,536 regex compiles.
- [x] Logic: the check that pre-push starts loads `reuse_rules` one time (repair 4, finding 9, case B) → N/A — Repair 1, the same base and the checked example with both workflow gates, offline. One import, four opens and 18 regex compiles added. Both sides started 83 processes and passed all five gates. Counts increased as expected for this case. CPU stayed within the control band.
- [x] Logic: a fixture workflow must be able to produce, on the host, the step conclusions of its row (repair 5, findings 10 to 12) → `tests/test_reuse_rules.py::test_records` keep checkout, skip optional setup, read the prior output in the script and give the gate its base and token. Inspect the other five rows.
- [x] Logic: the result through `workflow_reuse_hits` equals the result of `reuse_hits` called directly on the same file (repair 2, filter) → `tests/test_reuse_rules.py::test_command_table` 151 rows agree through both entries. The 135 original rows and seven unrelated inputs keep their verdicts. All nine missed findings named above now block.
- [x] Logic: a file that holds both words and asks no reuse (a comment, a step name, two unrelated values) costs one import of `reuse_rules` and one YAML parse (repair 2, cost) → N/A — measured against d87da82a5928 in a project with one workflow. Each unrelated case added one rule import and one parse, with no finding. Including dependencies, 20 extra imports, 19 opens and 36 regex compiles. For a comment, median elapsed time in workflow_kinds rose from 3.42 to 10.01 ms (+6.59 ms), CPU from 3.35 to 9.97 ms (+6.62 ms). Fifteen fresh interpreters per side, warm bytecode. Counts measured separately.
- [x] Logic: A file that lacks one of the two words costs no import, no parse and no compile (repair 2, absent words) → `tests/test_reuse_rules.py::test_no_load` and the same measurement with each word omitted. Both sides held at 14 imports, 10 opens, 7 regex compiles and zero parses on both controls.
- [x] Logic: Make it read every string value of the step (repair 2, step values) → `tests/test_reuse_rules.py::test_command_table` use the secret scan’s one reader for other Hard Eng commands.
- [x] Logic: a request whose words are hidden inside the word itself with a YAML escape, or that is built at run time (a variable, an expression, a script file), is not read (repair 2, limit) → N/A — state the limit in the guidance. Keep literal words separated by escaped spaces in scope.
- [x] Logic: each job that reaches the internal skip states `checks: read` (repair 2, permissions) → `tests/test_reuse_rules.py::test_example` and `tests/test_reuse_rules.py::test_records` read the permission in the example and the gate job.
- [x] Logic: each must fail the real check entry (through `whole_project`, not only the module function), with the finding words asserted (Brief, findings) → `tests/test_reuse_rules.py::test_step` and the other rule tables check file, job, step where present and exact repair.
- [x] Logic: Each planted case is that block with one change (Brief, fixture) → `tests/test_reuse_rules.py::test_example` and the mutations below.
- [x] Logic: the gate under `&&`, `||`, `!`, with `always()`, with another step's id, with the output of another name, with `==` in place of `!=`, with `'false'`, with no quotes (Brief, gate forms) → `tests/test_reuse_rules.py::test_near_gate` plus failure() and success() across the accepted product.
- [x] Logic: `name`, `runs-on`, `needs`, `permissions`, `timeout-minutes`, `env`, `defaults`, `concurrency`, `outputs`, `container`, `services`, `steps` (Brief 6, job) → `tests/test_reuse_rules.py::test_keys` also refuse if, strategy, uses, with, secrets, continue-on-error and environment including staging.
- [x] Logic: `name`, `id`, `uses`, `with`, `run`, `shell`, `working-directory`, `env`, `timeout-minutes`, and `if` (Brief 6, step) → `tests/test_reuse_rules.py::test_keys` refuse continue-on-error and all extra documented keys.
- [x] Logic: `secrets.DB_URL` in a reuse job (Design D4) → `tests/test_reuse_rules.py::test_secret` including indexed forms without the shared reader.
- [x] Logic: tree-only jobs go into Hard Eng gates or the local-stack job where they fit (Design D7) → N/A — inspect the short guidance, exclusions and two-line reason, with no history or design.
- [x] Logic: No always-loaded file changes (Brief, skill checks) → N/A — diff, Writing Great Skills reader, test_skill_links.py, test_agy_plugins.py, test_mcp_sync.py and configured Biome checks.
- [x] Logic: No row takes a value from the process that runs pytest (Brief, independence) → `tests/test_reuse_rules.py::test_records` and the CI=true rerun.
- [x] Logic: A fact with no source stays on the refused side (Brief, host evidence) → N/A — host syntax and expressions above and batch 20 job replies. Report any reader fault.
- [x] Logic: No change to the `reuse` command or its rules (Brief, command and previous work) → `tests/test_reuse_evidence.py::test_the_walk_back_finds_the_run_that_did_the_work` and diff. Batch 20 owns security rulings 1 to 7 as amended, D2 withdrawn. Leave batch 27 name work separate.
- [x] Logic: No push, no PR, no `challenge`. (repair 1, limits) → N/A — inspect the branch. No option, dependency or workflow changes.
- [x] Logic: must join `known_first_party` in the import sort settings (Brief, imports) → N/A — inspect Ruff configuration and run the import check.
- [x] Logic: at most 31 commits on the branch in all (repair 2, branch) → N/A — the limit was 31 for repair 2 and the coordinator raised it for each later ruling, to 38, 40, 42, 44 and 47. The branch holds 46 commits. History, privacy, exact edits and files at or below 1,000 lines were checked.
- [x] Logic: Run focused tests directly, one pytest process, no `-n` (Brief, working rules) → N/A — task worktree only, handover after each part, timed commands and logs, scratch removed at the end. Each fix ran its focused tests. The end runs followed the briefs and rulings: the 83 files, the debt-related files, static, quick and the rest shard.
- [x] Logic: test commits that are red on the unchanged code, then the code that makes them green, in at most three pairs (Brief, order) → N/A — plan commit first in each part, then red tests, then fixes. The commit order check printed `order: None` on the last heads, and the red logs are kept.
- [x] Logic: static, then quick (Brief, checks) → N/A — logs, repair findings separately and check commit order.
- [x] Logic: also run the rest shard one time (coordinator follow-up) → N/A — after the order check, run `check --base d87da82a5928 --shard rest --plan-stage Ready` and repair findings separately.
- [x] Logic: leave `Status: Ready` (Brief, handoff) → N/A — check the plan and local branch. No push, PR or challenge.
- [x] Logic: The eleven rules with the finding line of each, word for word (Brief, report) → N/A — the final message of each part gave branch, commits, failures, fixes, files, checks, limits and reader findings.
- [x] Logic: The closed lists (the gate forms, the launch forms). The table sizes. The tie table (shape, record, what `_judged` answers). The text of the new reference. What a later slice must do before Hard Eng's own workflow can use `reuse` (Brief, proof report) → N/A — the final messages gave the lists, the table sizes, the tie table and the reference text. A later slice must add a real uv install step to Hard Eng's own job before it can hold a `reuse` step.
- [x] Logic: Every finding writes the key `if` in backticks and names the action (Coordinator ruling, 21 Dec 2026, point 1) → `tests/test_reuse_rules.py::test_step` and `tests/test_reuse_rules.py::test_keys` assert the new words, red on the unchanged text.
- [x] Logic: The launch finding says where the command goes and what it holds (Coordinator ruling, 21 Dec 2026, point 2) → `tests/test_reuse_rules.py::test_launch` and `tests/test_reuse_rules.py::test_command_in_job_without_run` cover the wrong launcher, extra words after `--job` and a command outside `run`.
- [x] Logic: The secrets finding names the one allowed secret, and the guidance says it in one line (Coordinator ruling, 21 Dec 2026, point 3) → `tests/test_reuse_rules.py::test_secret` asserts the words. Allowed: the exact `secrets.GITHUB_TOKEN`, as in the check.
- [x] Logic: The finding for a job with no work step after reuse never says gated (Coordinator ruling, 21 Dec 2026, point 4) → `tests/test_reuse_rules.py::test_step` asserts the words.
- [x] Logic: Each guidance sentence that the Reader quoted gives one action in plain words (Coordinator ruling, 21 Dec 2026, points 5 to 9) → `tests/test_skill_links.py` and `tests/test_reuse_rules.py::test_example`; the reading case below grades the actions.
- [x] Logic: The guidance says that the reuse step has an `id` and that each later step holds only the one condition with that `id` (Coordinator ruling, 21 Dec 2026, point 7) → `tests/test_reuse_rules.py::test_gate_uses_the_given_id` for the code; the reading case for the words.
- [x] Logic: The guidance states the rule for the job `name` that the finding enforces (Coordinator ruling, 21 Dec 2026, point 10) → `tests/test_reuse_rules.py::test_name` for the code; the reading case for the words.
- [x] Logic: The link line says when to open the page (Coordinator ruling, 21 Dec 2026, link line) → `tests/test_reuse_rules.py::test_example` follows the link.
- [x] Logic: The runner line says what the job needs and claims about the image only what its software list shows (Coordinator ruling, 21 Dec 2026, runner line) → N/A — the source is the software list of the hosted image, named in the final message.
- [x] Logic: Two short lines mark which parts of the example the rules need and which serve the command (Coordinator ruling, 21 Dec 2026, example marks) → N/A — each claim read in `.hooks/reuse_rules.py` and `.hooks/reuse_evidence.py`.
- [x] Logic: One reading case gives an agent the guidance and grades only what a sentence of it tells the agent to do (Coordinator ruling, 21 Dec 2026, judge cases) → N/A — one judged run for each client of a case in `tests/agent_rule_cases.py`; the runs and their verdicts go in the final message.
- [x] Logic: Move whole functions unchanged so `debt.py` stays under 970 lines (Coordinator ruling, 22 Dec 2026, file size) → N/A — recorded_schedules, counted_schedules and schedule_problems moved to debt_schedule.py. On the final head, debt.py has 920 lines, debt_change.py 995 and debt_schedule.py 94. The 42 debt-related test files pass.
- [x] Logic: The test file of the `Regression:` row collects on the tree before its fix (Coordinator ruling, 22 Dec 2026, red proof) → N/A — the proof replay prints one `RED` line for the `test_records` case and `bad: 0`. The filter name is imported inside the one helper that uses it.
- [x] Logic: A project with no debt file loads no `debt_schedule` module (Coordinator ruling, 22 Dec 2026, closed rule M) → N/A — a test in `tests/test_debt_change.py` starts a fresh interpreter on a directory with no debt file and asserts that `debt_change` is loaded and `debt_schedule` is not. The hook counts of imports, file opens and regex compiles equal the base for all five hooks.
- [x] Logic: Move `keeps_schedules` to `debt_schedule.py`, its owner and only caller, with its body unchanged (Coordinator ruling, 22 Dec 2026, move of keeps_schedules) → N/A — the move frees six lines in `debt_change.py`, so the two late imports fit under 1,000 lines. The function only imports its three helpers inside its body.

## Baseline + execution

Result: Passed
Evidence: `check --base origin/develop --plan-stage Draft` on 9485dbc94 passed the two selected secret scans.
Execution: One builder, one source reader. First test the guidance and add its example. Then test the workflow entry and record tie before implementing the check. Run static and quick once. Run the rest shard after checking order. Coordinator reviews.

## Risks + recovery

An unknown shape gets a repair. Remove the reuse step and run all work until the job fits. Covered records never extend the evidence window (security rulings 1 and 2 supersede D3). No live workflow changes.

## ux_reference

N/A — no visual interface changes.

## Verification

Result: Passed
Evidence: Missing link reproduced before the guidance. Example, skill links and integration readers passed (160 tests). Biome checked 454 files. Reader flagged ambiguity about existing gates. Clarified they need no reuse step. The unchanged entry returned no finding for 102 planted cases including the internal skip. After repair, 619 focused tests passed and 169 passed with CI=true. All 37 documented keys matched the test tables. Actionlint and the check both accepted the same 18 gate forms. Static and quick passed at Ready. Their defaults required Complete. Commit order passed and the rest shard passed with the regression proof owed to the main tests gate. Pre-push counters showed extra regex compiles. Repair 1 used the existing command tokenizer before loading any new regex. The focused and CI counts held after the change. Repair 1 found 93 wrong results in 135 command cases. All pass after the fix. Four adoption and stale record tests pass for secrets and gates. Actionlint accepts all eight record fixtures. With the prior output set to true the script skipped work, and with false it ran work. The old script ran work both times. The checked example passes actionlint and the offline zizmor audit with explicit permissions, names and concurrency. Final focused tests passed (1,234), including skill links. All 359 reuse cases passed with CI=true. Biome checked 454 files.
Text repair 21 Dec 2026: the finding texts and the guidance now state one action each, the link line says when to open the page, and the runner line says that `ubuntu-latest` has the GitHub CLI and not uv. Source of that claim: the raw README.md and images/ubuntu/Ubuntu2604-Readme.md of the hosted runner images, read on 21 Dec 2026. `ubuntu-latest` is Ubuntu 26.04 there, and the list names GitHub CLI 2.107.0 and no uv. The project's own Hard Eng job installs uv through a chain of steps (a MISE_PACKAGE step, setup-bun and a mise install), so the example holds one comment line at the place of that step and does not copy the chain. The finding texts grew from 765 to 1,011 bytes and the guidance from 1,756 to 2,281 bytes, because it now states the name, `id`, condition and secret rules that it left to the findings. The reading case `reuse-job-actions` passed once for each client (Claude and Codex) on the old example and again once for each on the final text. The sound reply and three failing replies were graded as expected, and the three failing replies match the real check.
Review: three rounds, on 904f02cc1, b3189ea12 and 94d0fb006. Round 1 gave 12 findings, round 2 gave 5 `must fix` and 1 `worth fixing`, and round 3 was clean. The Reader gave 10 `must fix` points on the guidance and the finding texts, and all 10 are repaired as words only, with no change of a verdict. Two closed checks followed. The first, on 57620d946, gave 1 `must fix`: a module-level import loaded `debt_schedule` where no debt file exists. Its other four points were clean. The second, on 5cef1a512, gave 0 `must fix` and 0 `worth fixing`.
Checks by head, each run on the head named. On 94d0fb006: 83 test files, 4,104 tests passed; the changed tests with `CI=true`, 380 passed; static 5 and quick 7 gates passed and the rest shard passed; the commit order check printed `order: None`. On 22a6a79d2, after the text repair: 83 files plus the two changed files, 4,119 passed; with `CI=true`, 505 passed; static 5, quick 7 and rest 22 gates passed; `order: None`. On 96eb787a8, after the file-size move and before the rebase: the red proof printed one `RED` line and `bad: 0`; with `CI=true`, 515 passed; the 41 debt-related files, 1,526 passed; static 5 and quick 7 passed. On 57620d946, after the rebase onto `e7255d0b6`: the red proof printed one `RED` line and `bad: 0`; the changed files, 518 passed, and with `CI=true`, 518; the 42 debt-related files, 2,056 passed; static 5, quick 7 and rest 22 gates passed; `order: None`. On 5cef1a512, the final code: the red proof printed one `RED` line (8 failed) and `bad: 0`; the four changed test files, 556 passed, and with `CI=true`, 556; the 42 debt-related files, 2,058 passed; static 5 and quick 7 passed; `order: None`. The rest shard reports one regression proof owed to the main tests gate, and the red proof covers it.
Complete stage, on 5cef1a512 with this plan and the base at `f57057a18`: static 5 gates and the rest shard 22 gates passed, and the check printed that the build checks passed and the change is ready for ship.
Hook counts on 5cef1a512 against `e7255d0b6` (`hook_work.py`, one count run, no timing): imports, file opens and regex compiles are equal to the base for all five hooks. Stop: 343, 545 and 1,500. Pre-push: 2,011, 2,563 and 4,506. Session: 147, 131 and 516. Guard and guard-sibling: 26, 20 and 27 each. A test in a fresh interpreter shows that a project with no debt file never loads `debt_schedule`. It failed on 57620d946 and passes now.
Hook work, measured on the final head: on `5cef1a512` against its merge-base `e7255d0b6`, after the second closed check, under the run lock (`hook-timing-b28.log`). For stop, pre-push, session, guard and guard-sibling the tool prints "counts head <= base: yes; CPU difference inside the control band: yes". Calls, base to head: stop 930,927 to 930,933 (noise 143); pre-push 33,620,426 to 33,620,353 (noise 5,840); session 157,284 to 157,276 (noise 113); guard 4,926 to 4,926. Imports, file opens, process starts, Git starts and regex compiles are equal on both sides for all five.
Comparison on installed projects: run on another machine from the patch of the hook change, before any commit of this plan; the five changed hook files had the sha256 values of `5cef1a512`, and the "before" side was `develop` at `f57057a18` (`report-mac-comparison.md`, second-hand). New rule: 36 projects, 106 checkouts and 618 remote-tracking branches hold 4,206 CI files; 15 hold both words `reuse` and `hard-eng.py`, and none of them asks for Hard Eng reuse; findings after the change 0, so the rule reaches no installed project today. Control: a workflow with a reuse step as its last step gives 2 findings after and 0 before, and a text written as the rule asks gives 0. `workflow_kinds` gives the same 209 kinds with 1,825 hits on both sides. Schedule move: 79 checkouts hold a debt file; 316 `shrink_problems` calls and 78 direct calls of `recorded_schedules` and of `schedule_problems` on each side give 0 differences, and a fault planted in the moved code is seen in the real calls of 4 of 8 checkouts; the 27 checkouts with no debt file do not load `debt_schedule`. Gate load: 24 refusals on each side, with equal text. Not in the comparison: a full `check`, the hooks, CI conditions, and a real file that asks for reuse.
Limits: the check reads the file syntax, the job keys and the secrets, and nothing more. A command built at run time from variables, expressions, scripts or YAML escapes is hidden from it, and the guidance says so. A GitLab pipeline with a reuse command gets one finding. The uv install is named by a comment in the example and is not copied. The reading case grades no uv step. Where a file holds both words but asks no reuse, it costs one import of `reuse_rules` and one YAML parse.
E2E: N/A — local validation of workflow files, no application journey.
Real service: N/A — the check makes no service calls. The record test supplies the job reply at the API boundary.
AI calls: N/A — no model calls in the check.
Retro: Escaped script skip in #1617, prevention at the test gate in `tests/test_reuse_rules.py::test_records`. The first launcher table missed the existing mise token requirement. Supply both tokens in the mise rows. Typed the job reply and YAML tripwire. Added no-load and GitLab setup cases for the gaps found in the first implementation. HE-HOT-PATH caught regex construction in functions. The hook comparison then caught compilation on pre-push. Keep the precise match in the conditional import. A test file that imports a name which only its own fix adds cannot be collected on the tree before the fix, so the red proof errors. Import such a name inside the test that uses it. A module-level import in a hook module that loads without a debt file adds a module load to every hook run there. Import it inside the functions that hold a record, and prove it with a fresh interpreter and the hook counts.
Delivery target: Merge
Delivery: Pending — coordinator review and remote checks.
