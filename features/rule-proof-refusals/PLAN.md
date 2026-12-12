# Rule proofs and refusals: checked rules prove they fail, fixes land after their test, PRs open ready, workers do not write cards, project skills and scripts resolve

Status: Complete

## Outcome + scope

Hard Eng holds six more of its rules with deterministic checks: each checked rule names its check and a fixture that the check fails; a bug-fix plan commits its regression test before the fix; a PR body opens with `## Summary` and a PR opens ready; a worker in a linked worktree cannot write to the Trello board; a project's own skills and the package scripts that its core docs name must resolve. Non-goals: the parts the coordinator excluded or put off (Sources + coverage), any model judgement, and any new work in the session, Stop, pre-push or guard hooks.
Journeys: N/A — no user-facing journey; check and hook refusals change.

## Sources + coverage

Sources: issue #1105 with its comment, read in full, mechanisms 3 and 4 and the comment's constraint-comment regex excluded by the coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), as paraphrase detection needs judgment, `hard-eng.py mistakes` reads local records and the regex flags valid why-lines; issue #1106, read in full; issue #1121, read in full, the limit of 5 Summary bullets excluded by the coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), as the brief names only the opening line; issue #1119, read in full, parts 1 and 3 and the live `--run` id of part 2 excluded by the coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), as fuzzy duplicate search and the question heuristic have a high false-finding risk and the brief keeps only the worktree refusal; issue #1124, read in full; issue #1113, read in full, mechanism 1 and `hard-eng.py <command>` in a core doc excluded by the coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), as a removed name can still exist elsewhere and the brief names only package scripts and make targets, while `tests/test_skill_links.py::test_documented_commands_and_flags_exist` holds Hard Eng's own docs; the coordinator's brief for this builder in this session (parts 1 to 6, the dropped parts and the rules), read in full
Reviewer: a fresh Opus reader (issues, brief and plan only, 2026-12-12) found 13 gaps, each repaired: the `Example:` line and four other parts the brief does not list now say that the brief's part list leaves them out; the size room for the guidance lines and its proof; a planted passing fixture and the finding text; rows for the no-new-regex and one-`git log` constraints, read commands from a worktree, file and line in the skill and script findings, the three skill folders, the dependency allowance, the wanted messages and a real-project comparison for false findings; the trigger wording now follows the brief (a Same cause line other than `N/A — <reason>`); the six other board write commands are now in scope, as the issue's outcome needs them.
Deliverables: None

- #1105 mechanism 1, each `Proof: check` rule names its check and a fixture that must fail: In scope — Each `Proof: check` rule names its check by file and function and a fixture, and the check fails that fixture
- #1105 mechanism 1, a check rule with no check or fixture named fails the registry: In scope — A checked rule with no proof row, or a row for a rule that is not checked, fails the registry check
- #1105 mechanism 2, a guidance rule says why no check can hold it: In scope — A guidance rule with no `No check because:` line fails the registry check
- #1105 mechanism 2, the `Example:` line of a guidance rule: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the brief says "Build exactly these parts" and its part list leaves this out: its part 1 names only the `No check because:` line, and `requirements.md` holds 35,546 of the 36,000 bytes that Codex reads whole
- #1106 mechanism 1, a fix plan names a `Regression:` test that lands before the fix: In scope — A plan whose Same cause line is other than `N/A — <reason>` and that has no `Regression:` row fails
- #1106 mechanism 1, the regression test lands in an earlier commit than the fix files: In scope — A regression test added in the same commit as the fix, or later, fails; one added before passes
- #1106 mechanism 2, the red run on the pre-fix tree: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); it adds CI time and needs a one-test command for each stack
- #1106 mechanism 3, `Pin:` rows for refactors: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the brief says "Build exactly these parts" and its part list leaves this out
- #1121 part 1, a body opens with `## Summary`: In scope — A PR body that does not open with `## Summary` fails the PR text check
- #1121 part 2, the PR create hook refuses a draft: In scope — The PR create hook refuses `--draft`, `-d` and the host tool's `draft` flag
- #1121 part 3, bot threads need a fix or a reason: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); it needs a new forge field
- #1121 part 4, step PRs stay in their files: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the brief puts it off
- #1121 part 5, a test that ready refuses a PR behind its base: In scope — Ship ready refuses a PR behind its base
- #1119 part 2, write commands refuse a linked worktree: In scope — Each board write command (`comment`, `move`, `archive`, `new` and the six others) refuses a linked worktree
- #1119 part 2, read commands stay open to workers: In scope — a read command still runs from a linked worktree
- #1124, a project skill with a dead link fails, naming file and line: In scope — A project's own skill with a dead link or bad frontmatter fails the full check
- #1124, the three skill folders `.agents/skills`, `.claude/skills` and `.codex/skills`: In scope — A project's own skill with a dead link or bad frontmatter fails the full check
- #1124, a project skill with bad frontmatter fails: In scope — A project's own skill with a dead link or bad frontmatter fails the full check
- #1124, skill size limits apply to project skills: In scope — A changed project skill file over the size that Codex reads fails every check
- #1124, installed Hard Eng skills are not checked twice: In scope — Skills that the source record lists as installed are not read by the full check
- #1124, one owner holds the validator: In scope — Hard Eng's own skill link and frontmatter tests call the validator in `.hooks/doc_checks.py`, and its size test calls `rule_files.skill_size`
- #1113 mechanism 2, a backticked package script or make target in a core doc must exist: In scope — A core doc that names a missing package script or make target fails the full check
- #1113 mechanism 2, an existing script passes: In scope — A script in the nearest package, a workspace package or a dependency, and a make target, pass
- Coordinator rule, no added hook work: In scope — Hook work on an installed project shows head at or under base for pre-push, session and guard
- Coordinator rule, any new PR regex compiles only on the PR create or edit path: In scope — The Summary and draft rules add no regex
- Coordinator rule, reuse the one `git log` read of plan_order: In scope — which also counts one history read
- Owner goal, no false findings across Python, JS/TS, Dart and Swift projects: In scope — The script check gives no false finding in real projects

## Repository context

Owners: `.hooks/requirement_registry.py` (the registry check, `validate_requirements`); `.agents/skills/he/references/requirements.md` (rule text); `.hooks/plan_order.py` (commit order, one `git log` read); `.hooks/pr_text.py` (`body_problems`); `.hooks/pr_create_check.py` (`pr_write_problem`, `pr_tool_problem`); `.agents/skills/trello-coordinator/scripts/trello_board/commands.py` (`guarded`) and `health.py` (`refuse_stale_checkout`); `.hooks/doc_checks.py` (HE-LIVING-DOCS, full check only through `whole_project.whole_kinds`); `tests/test_skill_links.py` (the validator today).
Same cause: N/A — new checks; no earlier fix of these causes.
Single source: the skill link and frontmatter validator has one owner after this change, `.hooks/doc_checks.py`, and skill size keeps its owner `rule_files.skill_size`; `tests/test_skill_links.py` imports both and keeps no copy (searched `tests/` and `.hooks/` for `link_failures`, `frontmatter_failures`, `size_failures` and `SKILL_BYTES`). The rule-to-check table has one owner, `RULE_PROOFS` in `.hooks/requirement_registry.py`. The main-checkout test has one owner, `health.main_checkout_only`, which `check` and the write commands both call.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the coordinator's brief for this builder in this session: build parts 1 to 6, one plan, failing test first, push and open the PR into develop; do not watch or merge.

Decision: the proof table lives in `.hooks/requirement_registry.py`, as the brief says, not in `requirements.md`, which had 45 bytes left under the Codex limit at the branch point.
Decision: the proof table, the `No check because:` rule and their checks bind `HE-` rules in the Hard Eng source only, as the existing proof checks do; an installed project's `REQ-` rules get no new refusal.
Decision: the write-command refusal covers every board write command (`WRITE_COMMANDS`): the brief's list names the four commands a worker would most likely run, the issue's outcome is that only the coordinator writes, the skill says a worker never writes to the board, and the code is the same one check.
Decision: a script name passes when it is in the nearest `package.json` or in a workspace package below it, or, for `yarn run` and `bun run`, when it is a dependency name, because both tools also run a package's program by its name. A package or make command whose project has no `package.json` or no Makefile gives no finding; a Makefile with an `include` line or a `%` pattern rule gives no finding for its make targets. Each is a stated limit.

## Acceptance + steps

- [x] Each `Proof: check` rule names its check by file and function and a fixture, and the check fails that fixture → `tests/test_rule_proofs.py::test_each_checked_rule_check_fails_its_fixture` runs each row of `RULE_PROOFS` and needs a finding; `tests/test_rule_proofs.py::test_a_fixture_that_passes_its_check_is_named` plants a fixture that passes and needs the message `HE-X: <fixture> passes <function>; the check does not stop the case it names`.
- [x] A checked rule with no proof row, or a row for a rule that is not checked, fails the registry check → `tests/test_requirements.py::test_a_checked_rule_without_a_proof_row_fails_the_registry`.
- [x] A guidance rule with no `No check because:` line fails the registry check → `tests/test_requirements.py::test_a_guidance_rule_without_a_no_check_line_fails_the_registry`; Hard Eng's own four guidance rules gain the line in `.agents/skills/he/references/requirements.md`, and other text of that file gets shorter so that it stays under its limit → `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit`.
- [x] A plan whose Same cause line is other than `N/A — <reason>` and that has no `Regression:` row fails → `tests/test_plan_order.py::test_a_fix_plan_without_a_regression_row_fails`, also for a row that names no fixed file; the finding names the plan and the row form.
- [x] A regression test added in the same commit as the fix, or later, fails; one added before passes → `tests/test_plan_order.py::test_a_regression_test_added_with_the_fix_fails` (the finding names the test, the commit and the fix) and `tests/test_plan_order.py::test_a_regression_test_added_before_the_fix_passes`, which also counts one history read; the rule text is in `.agents/skills/he-plan/references/branch-checks.md`.
- [x] A PR body that does not open with `## Summary` fails the PR text check → `tests/test_pr_text_local.py::test_a_body_that_does_not_open_with_summary_fails`.
- [x] The PR create hook refuses `--draft`, `-d` and the host tool's `draft` flag → `tests/test_pr_create_check.py::test_a_draft_pr_is_refused_when_it_opens`.
- [x] Ship ready refuses a PR behind its base → `tests/test_review_bypass.py::test_ready_refuses_a_pr_behind_its_base` (already on develop).
- [x] Each board write command (`comment`, `move`, `archive`, `new` and the six others) refuses a linked worktree → `tests/test_trello_health.py::test_board_writes_refuse_a_linked_worktree`; the finding says a worker reports to the coordinator; a dry run and the main checkout still pass, and a read command still runs from a linked worktree.
- [x] A project's own skill with a dead link or bad frontmatter fails the full check → `tests/test_skill_links.py::test_a_project_skill_with_a_dead_link_or_bad_frontmatter_fails_the_full_check`, with one skill in each of `.agents/skills`, `.claude/skills` and `.codex/skills`; each finding names the file and line or the skill.
- [x] A changed project skill file over the size that Codex reads fails every check → `tests/test_instruction_text.py::test_a_changed_skill_file_over_the_codex_size_fails_and_one_under_it_prints_its_room` (#1040 on develop: `rule_files.skill_size` owns the size, so the full check adds no second size check; a file that no branch changes cannot grow past the limit).
- [x] Skills that the source record lists as installed are not read by the full check → `tests/test_skill_links.py::test_installed_hard_eng_skills_are_not_checked_again`.
- [x] Hard Eng's own skill link and frontmatter tests call the validator in `.hooks/doc_checks.py`, and its size test calls `rule_files.skill_size` → `tests/test_skill_links.py::test_distributed_skill_links_resolve`, `tests/test_skill_links.py::test_distributed_skill_frontmatter_loads` and `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit`.
- [x] A core doc that names a missing package script or make target fails the full check → `tests/test_doc_scripts.py::test_a_core_doc_that_names_a_missing_script_or_target_fails`; the finding names the doc, the line, the command and the manifest.
- [x] A script in the nearest package, a workspace package or a dependency, and a make target, pass → `tests/test_doc_scripts.py::test_a_core_doc_that_names_a_real_script_or_target_passes`; a name counts only where the real tool finds it: in a manifest above the nearest one it fails, a `.ts` file name passes only for `bun run`, and a bun script file passes → `tests/test_doc_scripts.py::test_a_script_counts_only_in_the_package_that_the_folder_runs`.
- [x] Hook work on an installed project shows head at or under base for pre-push, session and guard → N/A — no test can prove it; `uv run python hook_work.py --base origin/develop --case <installed project>` must print `counts head <= base: yes` for pre-push, session and guard; Stop prints no verdict when it has nothing to check.
- [x] The Summary and draft rules add no regex: both use plain string tests, and a command that does not open a PR loads no PR text module → `tests/test_pr_create_check.py::test_other_commands_load_no_pr_text_module` (already on develop).
- [x] The script check gives no false finding in real projects → N/A — no test can prove it; the check runs on Hard Eng's own docs and on the local copies of the installed projects (Python, JS/TS, Dart and Swift), and the real `npm`, `bun`, `yarn` and `make` tools run on the same inputs; the count of inputs and of agreements goes in Verification.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --base origin/develop --plan-stage Draft` on 13d8a5f06 (the branch point, no change yet): exit 0; no package reads the change, so it ran the secret scans, which passed.
Execution: One builder (this session) in this worktree: plan rows first, then for each part a failing test commit, then its code commit. One second reader for the plan (sources and plan only); one Writing Great Skills Reader and one Claude and one Codex `tests/agent_checks.py --judge` case for the rule text. Each code-defect review runs through `challenge`, and no brief adds a code review loop outside `challenge` (Review briefs in he-plan references/branch-checks.md).

## Risks + recovery

New refusals can stop work in installed projects (a fix plan with no Regression row, a body with no Summary, a missing script). Each refusal names the fix; undo is a revert of the part's code commit.

## ux_reference

N/A — no visible change; only check and hook messages change.

## Verification

Result: Passed
Evidence: each acceptance test failed first in its own commit, then passed after its code commit. Focused runs: PR text, create and ship tests 476 pass; Trello 153 pass; plan order 63 pass; registry, proofs, skill and script tests 101 pass; the 22 test files that read the changed rule text 1608 pass, and the 9 that the new Summary and Regression rules broke pass after their fixtures gained a Summary head and a Regression row (`tests/test_shards.py::test_a_worker_count_in_the_pytest_settings_leaves_the_shard_files_exact` needs pytest-xdist, which the local test environment lacks; the gate's environment has it). `check --quick` passes. Semgrep `performance.yaml` on the 6 changed hook files: 0 findings; `hot-paths`: 0. Vulture: the same 13 findings as develop, none in a changed file. Hook work on an installed project: pre-push, session and guard print `counts head <= base: yes`; Stop prints no verdict. Real tools: `npm`, `pnpm`, `yarn`, `bun` and `make` ran on 23 inputs, and the check agrees on all 23. Scan: 97 local checkouts (Python, JS/TS, Dart and Swift) give 0 findings, with 41 named commands read. A Writing Great Skills Reader found 12 unclear or changed sentences; each is reworded.
E2E: N/A — no user journey; the changed checks run in tests.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: the coverage-row, type, hot-path, Markdown-format, file-length, Codex-size and copied-definition failures were found by the existing checks before push → `None — the existing check caught each one locally`; the Summary and Regression rules broke shared fixtures in test files that the first focused runs left out → the HE Build focused-test step: search `tests/` for every fixture that feeds the changed entry point, as the reader-test search here did; the first script logic disagreed with the real tools → `tests/test_doc_scripts.py::test_a_script_counts_only_in_the_package_that_the_folder_runs`; the reader's 12 text findings → the Writing Great Skills Reader step, which caught them.

Delivery target: PR
Delivery: Pending — required remote proof.
