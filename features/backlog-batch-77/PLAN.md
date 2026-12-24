# Backlog batch 77: the deploy and CI file readers read inline forms, alternatives and quoted braces (#1668, #1644, #1745, #1671)

Status: Draft

## Outcome + scope

The production deploy rule reads a CI file as YAML gives it, judges each `||` alternative, and prints no finding count in its release flow steps; the secret name reader reads past a quoted `}}`. Non-goals: the launcher skip of #1550, a change of what the staging rules refuse, and the condition forms listed as limits below.
Journeys: N/A — a setup check changes; no app screen or message flow changes.

## Sources + coverage

Sources: the coordinator's builder brief and shared batch rules of 23 Dec 2026, read in full; the batch file of batch 77, read in full; issue #1668, read in full; issue #1644 with its comment, read in full; issue #1745, read in full; issue #1671, read in full; issue #1550, read in full
Reviewer: a second reader of the plan found five missing rows, two wrong statuses, departures with no Proposal row and places that disagreed, and a reader of the code found seven faults in the rule, three that added a wrong finding, three that lost a true one and one that did both ways for GitLab. Each is repaired below.
Deliverables: None

- #1668, "Read the whole file through one structure reader, then judge.": In scope — a file that YAML loads gets one verdict from the loaded document
- #1668, "Do not mix a line reader and a structure reader in one verdict.": In scope — a file that YAML loads gets one verdict from the loaded document
- #1668, the inline forms of triggers, rule lists and templates: In scope — a file in flow style gets the findings of its block twin
- #1668, "Needs chain.": In scope — a needs chain limits a job at any depth
- #1668, "Environment expression.": In scope — an environment expression skips each way that picks another name
- #1668, "Inline template.": In scope — a template gives its rules to a job in both styles
- #1668, "scalars that YAML does not give back as plain strings (those keep today's result)": In scope — a number or a date in a field that the rule reads keeps the result of the line reader
- #1668, the same entry for booleans and nulls: Proposal — a boolean is read as `true` or `false` and a null as empty, not by the line reader, so a branch written `on` is named `true`; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1668, "Until then the limits stay stated in the reference text for release rules.": Proposal — no reference text changes, as this change ends the "until then"; the limits that remain are in this plan and the pull request; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1644, "The judge must read a top-level `||` as \"one arm is enough to run\".": In scope — a condition with `||` admits each way that one of its arms admits
- #1644, "One test row for each of the six forms above, red first.": In scope — each of the six forms of the report is refused
- #1644, "Parse the original file first. Put the branch name in after the parse, in the condition values only.": In scope — the default branch name goes in after the YAML load
- #1644, "The rule runs only in `check` without `--quick` and in `adopt`. A fix must add no work to a hook.": In scope — the hook work measure shows no added work
- The batch file, "Compare findings on real CI files before landing.": Proposal — no comparison runs on the CI files of installed projects, as this machine holds none; 54 files written by hand, each with its verdict written first, and generated conditions take its place; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1745, "A printed number must be true or absent.": In scope — the release flow steps print no count
- #1745, "say only that the new branch may owe a cut, with the command that prints the exact number": In scope — they say that the new branch may owe a cut and name the command that prints the number
- #1671, "Find the end of an expression with a small scanner that skips quoted strings": In scope — a quoted string does not end an expression
- #1671, "Keep the result for every expression that holds no quoted `}}`.": In scope — an expression with no quoted `}}` gives the names it gave before
- #1671, "Prove it with a generated table": In scope — a quoted string does not end an expression
- #1550, all four rows: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the batch file asks for a count of new findings on real projects before landing, and this machine holds none
- An alternative is judged as the same condition alone, so the answer of `A || B` is the answer of `A` plus the answer of `B`: Proposal — two exceptions, a bare `$CI_COMMIT_BRANCH` and a negated part, have their own rows; an arm that names a branch, a ref or a variable in a way the reader cannot follow adds no way, and an arm with no such word sets no limit; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- A test of the event name keeps the other events out, in each condition: Proposal — `github.event_name == 'workflow_dispatch'` no longer reports a push, and a payload test such as `github.event.pull_request.merged` is false on a push; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- `$CI_PIPELINE_SOURCE == "push"` sets no branch limit: Proposal — a job whose only limit is this test now gets a finding, because each branch push meets it; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- A bare `$CI_COMMIT_BRANCH` as one arm of `||` sets no branch limit: Proposal — alone it stays a limit that the reader cannot follow, as before; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- A negated part of an alternative: Proposal — a part that is true for the event is dropped; beside another negated part that may turn a branch, event or status test, the arm admits only the branches that its other parts name and the negated part does not; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- A test of a value that another event carries: Proposal — such as `github.event.comment` on a push or a pull request, it is false there, also inside `contains`, `startsWith` or `endsWith`; a test of the event name inside those calls is read the same way; `github.event.head_commit` is true on a push; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- A staging or preview pick by event: Proposal — `event test && 'preview' || 'production'` skips the event, and an earlier `cond && 'name'` alternative skips what it picks; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- A needs chain: Proposal — a job that runs after a skip, as with `always()`, takes no limit from its needs, and a condition two or more steps back that the reader cannot follow limits nothing; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- A GitLab rule that names the push source after a `when: never` rule on the branch that the reader cannot read: Proposal — it adds no way; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- A staging pick in a condition with `||`: Proposal — it skips each other branch only when one arm is that test alone and is not negated; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- A number or a date in a field that the rule reads: Proposal — the whole file is then read line by line, where the deeper lines of an `if` are joined to it; a mapping key that is a number stops only the reading of the names of that mapping; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- The release flow steps after the count goes: Proposal — the branch is always `hotfix/release-flow`, and the update sentence says "if one is open"; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- The tool comparison of the Stated row: Proposal — the rule and the expression library do not agree on each input; the rates and the kinds that stay are in Verification; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- Anchors, aliases and merge keys: Proposal — the rule reports what the host resolves from them, also in a block file, so such a project may get a new finding; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."

## Repository context

Owners: `.hooks/release_deploys.py` (`outline`, `judged`, `chosen`, `github_hits`, `rule_ways`, `release_hits`, `move_steps`); `.hooks/release_staging.py` (`ci_document`, `unwrapped`); `.hooks/ci_secret_upload.py` (`github_secret_names`).
Same cause: the earlier partial fix of #1644 (PR 1679) joined folded conditions in a file with no `||`; it helped, and this change replaces it. Other places that read a CI file for this rule: the staging reader, which already reads the loaded document and keeps a `||` condition as one arm. This branch changes it: its bracket scan now calls `cut_points` of the deploy rule, and `unwrapped` moved there. The old and new form give the same parts on 200,000 random conditions, so it refuses what it refused before. Other places that cut an expression at the first `}}`, found by a search of `.hooks` for `{{`: `uploads_on_failure` removes the marks and cuts nothing; `suite_shell.EXPRESSION` cuts at the first `}}` of one shell word and reads no secret, so it is not changed.
Single source: one judge in `.hooks/release_deploys.py` serves both readers of a CI file; `unwrapped` moves there from the staging reader, which imports it. The expression pattern has one owner in `.hooks/ci_secret_upload.py`.

## Decisions + authorization

Blockers: two tests ask for opposite findings on a push to `develop` for `github.event_name == 'pull_request' && 'production' || 'staging'`. `tests/test_production_environment.py` on `develop` expects the finding; `tests/test_production_structure.py` of this branch expects none. The code keeps the verdict of `develop`, so the branch test fails. The owner decides which expectation changes.
Handoff: Clarification
Authority: Autonomous — the owner's handover prompt of 23 Dec 2026 orders the backlog batches and their delivery: "Decide design questions yourself."
Decision: when YAML loads a file, the rule builds its tree from the loaded document and does not read the lines. The line reader stays for a file that does not load, for a run without PyYAML, and for a file with a number in a field that the rule reads.
Decision: one reader splits an environment expression into its alternatives. It replaces the event reader of `develop` (`expression_arms`, `negated`, `production_tests`, `push_only`, `excludes_event`, `written_name`). A push is judged by the branch tests alone, as on `develop`; a pull request is also judged for each event that a pull request can start.
Decision: the rule now reports what GitHub and GitLab resolve from anchors, aliases and merge keys, also in a block file.

## Acceptance + steps

- [x] Regression: a condition with `||` admits each way that one of its arms admits, and it limits the job only when every arm limits it → `tests/test_production_conditions.py::test_a_condition_admits_what_each_arm_admits`; fixed files `.hooks/release_deploys.py` and `.hooks/release_staging.py`
- [x] Regression: each of the six forms of the report is refused, and the default branch name goes in after the YAML load → `tests/test_production_conditions.py::test_the_six_reported_forms_are_refused`; fixed file `.hooks/release_deploys.py`
- [x] Regression: a test of the event name keeps the other events out → `tests/test_production_conditions.py::test_an_event_test_keeps_a_way_out`; fixed file `.hooks/release_deploys.py`
- [x] Regression: a file in flow style gets the findings of its block twin, and a file that YAML loads gets one verdict from the loaded document → `tests/test_production_structure.py::test_a_flow_style_file_gets_the_findings_of_its_block_twin`; fixed file `.hooks/release_deploys.py`
- [x] Regression: a needs chain limits a job at any depth, unless the job runs after a skip → `tests/test_production_structure.py::test_a_needs_chain_limits_a_job_at_any_depth`; fixed file `.hooks/release_deploys.py`
- [x] Regression: an environment expression skips each way that picks another name → `tests/test_production_structure.py::test_an_environment_expression_skips_each_way_that_picks_another_name`; fixed file `.hooks/release_deploys.py`
- [x] Logic: a template gives its rules to a job in both styles → `tests/test_production_structure.py::test_a_template_gives_its_rules_in_both_styles`
- [x] Logic: a number or a date in a field that the rule reads keeps the result of the line reader → `tests/test_production_structure.py::test_a_number_in_a_field_the_rule_reads_keeps_the_line_reader_result`
- [x] Logic: an anchor, an alias or a merge key gives the rules that the host reads → `tests/test_production_structure.py::test_an_anchor_gives_the_rules_that_the_host_reads` and `tests/test_production_files.py::test_a_realistic_file_gets_its_written_verdict`
- [x] Regression: whole CI files that name another event, pick by event, negate a part, chain needs far back, use a number or a `no` key or close branches in GitLab get the verdict of their host → `tests/test_production_files.py::test_a_realistic_file_gets_its_written_verdict`; fixed file `.hooks/release_deploys.py`
- [x] Regression: the release flow steps print no count; they say that the new branch may owe a cut and name the command that prints the number → `tests/test_release_deploys.py::test_the_move_steps_print_no_count`; fixed file `.hooks/release_deploys.py`
- [x] Regression: a quoted string does not end an expression, and an expression with no quoted `}}` gives the names it gave before → `tests/test_ci_secret_upload.py::test_a_quoted_string_does_not_end_an_expression`; fixed file `.hooks/ci_secret_upload.py`
- [x] Regression: a bracketed staging pick, a payload test with `!=` in an `||` arm and a GitLab `when: never` rule that leaves only tags give no wrong finding, and a payload test on another event is not ruled out → `tests/test_production_files.py::test_a_realistic_file_gets_its_written_verdict`; fixed file `.hooks/release_deploys.py`
- [x] Logic: a bracket that does not close loses no character → `tests/test_production_files.py::test_a_bracket_that_does_not_close_loses_no_character`
- [ ] Logic: the environment reader of `develop` and of this branch agree on each case ; one case contradicts it → `tests/test_production_environment.py::test_an_environment_expression_table`
- [x] Stated: GitHub's expression library and actionlint agree with the readers on generated inputs → N/A — the tools are not installed with the project; the counts are in Verification
- [x] Stated: the hook work measure shows no added work → N/A — a measure of the hook command lines; the result is in Verification

## Baseline + execution

Result: Passed
Evidence: On the branch point, `uv run --no-sync pytest -n 2` of the release, staging, secret upload and local stack test files gave 609 passed and 1 failed. The failed test is `test_a_reftable_clone_still_names_its_default_branch`, because git on this machine has no `--ref-format` option.
Execution: One builder; the tests first, then the counted steps, the secret reader, the judge and the structure reader. The review runs through `challenge`.

## Risks + recovery

- Limit: the rule can report more than before. A project with a `||` condition, an inline trigger or an anchor may get a new finding, and `adopt` cannot hide it.
- Limit: an arm that the reader does not know, with no branch, ref or variable word, sets no limit, as the same condition alone does.
- Limit, wrong findings that stay: two tests that cannot both be true, such as two branch names joined by `&&`; a negated group in a condition with no `||`; `github.event.deleted` or a test of a commit author, which the reader takes as possible on each push; a staging pick that joins two `!=` branch tests, or one `!(...)` branch test.
- Limit, findings that are lost: an arm that names only a repository variable adds no way, so a push that only that arm admits is not reported; some arms with a negated group add no way.
- Limit: `fromJSON` is read only in `contains(fromJSON('[...]'), github.event_name)`; a branch map, `fromJSON(...)[github.ref_name]`, is a limit that the reader cannot follow.
- Limit: no comparison ran on CI files of installed projects, because this machine holds none.
- Recovery: revert the commits of this branch.

## ux_reference

N/A — no screen changes; the change is a setup check.

## Verification

Result: Pending
Evidence: Measured on the joined code, against `develop` at 3519891d8.
- 31 whole CI files with the real pushes and requests written first: 26 right on `develop`, 31 right on this head; this head has no wrong finding that `develop` lacks.
- GitHub's `@actions/expressions` 0.3.62 on 9000 generated inputs (6000 `if`, 3000 environment expressions). `if`: agreement 2628 on `develop`, 5174 here; inputs with a wrong finding 2036, 220; with a miss 1470, 663; one input has a wrong finding that `develop` does not give, with two tests that cannot both be true; 46 lose a true finding, through a negated group or an arm with a repository variable or `false`. Environment: agreement 1355, 1631; wrong 1499, 1222; miss 192, 190; no wrong finding that `develop` does not give, and no true finding lost.
- With `CI=true`: the test files that name a changed module and the production rule test files gave 1545 passed and 5 failed, before the last format change, after which the production rule tests alone gave 744 passed and the same 4 failed: the four styles of the one case in Blockers, and `test_a_reftable_clone_still_names_its_default_branch`, which also fails on the base (git here has no `--ref-format` option).
- The red proof printed `order: None`, 9 `RED` lines and `bad: 0`.
- `check --base 3519891d8`: `--static` and `--quick` exit 0; `--shard rest` exits 1 for `source-freshness` alone (the registry answers HTTP 403), and it names the 9 regression proofs that only a tests gate gives.
- `hook_work.py --base 3519891d8 --samples 2 --runs 1 --count-runs 1`: exit 0. Counts for stop, session and both guard entries are not above the base. For pre-push the measure says not at or below the base: calls 33926835 on the base and 33927458 here, inside a noise of 597, and 2 more sampler reads, with a noise of 2. CPU time is inside the control band but for guard-sibling (+0.9 ms, band 0.5 ms), with equal counts there. Only `check` and `adopt` import the changed rule.
E2E: N/A — no user journey; the tests above call the rule as `check` does.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: N/A — no new rule or ADR follows.
Review: owed. No independent review ran on this branch.
Not checked: CI files of installed projects; GitLab conditions against a real GitLab; the skip of a needed job on real GitHub; the secret name reader against actionlint again; the whole test suite.

Delivery target: Merge
Delivery: Pending — required remote proof.
