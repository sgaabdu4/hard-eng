# Give agents time limits, a problem channel and an instruction-text check

Status: Draft

## Outcome + scope

Agents get facts from Hard Eng instead of spending tokens to find them, and instruction files stop carrying text that current models over-apply (#1133 items 3, 4 and 5). The gate result lines and each `challenge` reviewer run print the elapsed time against the limit that stops them. `hard-eng.py problem` adds and closes entries in one append-only `.hard-eng/problems.jsonl` per checkout, and the Stop hook and `check` print the open entries. `check` fails an added line of an instruction file that holds a form with no good use on current models. Non-goals: #1133 items 1, 2 and 6 (review cap, machine-checked source coverage, the audit of the other skills), new limits or timers, and any change to what an update PR blocks.
Journeys: N/A — no product user journey; these are Hard Eng command lines, a hook message and a check rule.

## Sources + coverage

Sources: hard-eng issue #1133, read in full (it has no comments); the task owner's message 1 (the builder brief, `/Users/abid/hard-eng-wt/harness-signals-1133-BRIEF.md`), read in full; the common builder rules that message 1 binds (`/Users/abid/hard-eng-wt/COMMON-BUILDER-RULES.md`, with its standing rulings of 9 Dec), read in full
Reviewer: Pending — the task owner starts the second reader on this plan before code.
Deliverables: None

- #1133 item 3, long Hard Eng commands (`check`, `challenge`, the test gate) print the elapsed time against their limit: In scope — A gate's PASS and FAIL lines print the elapsed time and the limit that stops the gate
- #1133 item 3, `challenge` prints its elapsed time against its limit: In scope — Each challenge reviewer run prints its elapsed time against the reviewer time limit
- #1133 item 3, builder briefs carry the real deadline: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); briefs are the task owner's text, not Hard Eng code
- #1133 item 4, one append-only `.hard-eng/problems.jsonl` that any agent can write, with a kind and text: In scope — `problem add` appends one entry with a new number, a kind and the text, and `problem close` appends a close line for an open number
- #1133 item 4, the Stop hook and `check` print open entries until someone answers them: In scope — The Stop hook adds each open problem to its message and never blocks on it, for Claude, Codex and Antigravity
- #1133 item 4, `check` prints open entries: In scope — `check` prints each open problem after its result line
- #1133 item 4, any agent can write it (agents need to know the command): In scope — The HE Build skill names the problem command for a blocker the agent cannot clear
- #1133 item 4, a task field on each entry: Proposal — not stored; the brief names kind and text only, and each checkout already holds one task branch; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #1133 item 5, the instruction-file lint on changed lines only, in every project: In scope — An added line of an instruction file with a listed form fails the quick and the full check; an old line does not
- #1133 item 5, density of capital-letter boosters: In scope — Logic: two or more capital boosters on one prose line fail
- #1133 item 5, "think step by step" and scratchpad tags: In scope — Logic: the step-by-step form and a scratchpad or brainstorm tag fail
- #1133 item 5, "show your reasoning": In scope — Logic: the show-your-reasoning form fails
- #1133 item 5, "double-check your work" with no named check: In scope — Logic: a generic check-your-work form fails, and a sentence that names a command passes
- #1133 item 5, token budgets and countdowns written into prompts: In scope — Logic: a token number with a budget or countdown word fails
- #1133 item 5, retired model IDs: In scope — Logic: a retired Claude model ID fails, and a served or cloud-host form passes
- #1133 item 5, exact pass forms and near-miss tests of the scan rules: In scope — Logic: each pass form and each near-miss row passes
- #1133 Acceptance, the lint has a red test for each phrase class and a near-miss test that passes: In scope — Logic: each pass form and each near-miss row passes
- #1133 Acceptance, the time line and the problems file have tests, and no hook gets slower: In scope — Logic: the Stop hook with no problems file starts no process, imports no module, opens no file and compiles no regex more than develop
- #1133 Acceptance, each change measured alone on `tests/agent_checks.py` (cost per completed task and pass rate), and a removal ships only when the pass rate holds: Proposal — this slice removes no rule text, so no removal waits on a pass rate; the one changed rule text gets one Claude and one Codex judge case, as message 1 asks; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #1133 items 1, 2 and 6 (review cap and delta reviews, a second reader once, the audit of the rest): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); message 1 names them a later slice
- #1133 audit table rows (`AGENTS.md:9`, `AGENTS.override.md:6`, HE-COMMENT-LINES, the numeric output caps): Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); text changes of item 6
- Task owner message 1, reuse the clock reads the runner already makes, with no new limits and no new timer on a hook path: In scope — A gate's PASS and FAIL lines print the elapsed time and the limit that stops the gate
- Task owner message 1, the Stop hook may only stat the file when no entry exists, with counts that do not rise: In scope — Logic: the Stop hook with no problems file starts no process, imports no module, opens no file and compiles no regex more than develop
- Task owner message 1, problem kinds missing file, credential, silent tool failure and blocked: In scope — `problem add` appends one entry with a new number, a kind and the text, and `problem close` appends a close line for an open number
- Task owner message 1, the lint's file set (`AGENTS*.md`, `CLAUDE*.md`, `.claude/rules/**`, `.claude/commands/**`, `.claude/agents/**`, output styles, `SKILL.md` and its reference files): In scope — Logic: the instruction-file set holds exactly the listed paths
- Task owner message 1, the lint at the owner of the existing changed-line text rules, with no second scanner: In scope — An added line of an instruction file with a listed form fails the quick and the full check; an old line does not
- Task owner message 1, a form that cannot be made precise stays out: Proposal — a bare "re-verify" and a bare "double-check" stay out, because "Reverify affected work afterwards" and "re-verify before sharing" are real steps in Hard Eng's own skills; the form is the verb, then `your`, then one word of a closed list; the cloud-host forms of a model ID stay out, because each host sets its own retirement dates; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Task owner message 1, the lint finds nothing on Hard Eng's own instruction files today: In scope — Logic: every tracked instruction file of Hard Eng, read as all added lines, gives no finding
- Task owner message 1, the files of running builders stay untouched (`.hooks/debt*.py`, `.hooks/update_pr*.py`, `hook_work.py`, `.hooks/worktree_cleanup.py`, `.hooks/ship_actions.py` and their tests): In scope — Logic: the branch changes none of the files of running builders
- Task owner message 1, plan first, red tests first in their own commits, then code: In scope — Logic: each fix commit follows its failing test commit
- Task owner message 1, rule or skill text change needs the Writing Great Skills Reader and one Claude and one Codex judge case: In scope — The changed rule text passes the Writing Great Skills Reader and one Claude and one Codex judge case
- Task owner message 1, always-loaded text may not grow: In scope — Logic: no always-loaded file grows, and the requirement file stays under 36,000 bytes
- Task owner message 1, focused tests, static gates through `check`, one `challenge --local` round and one closing round, then the Complete check with `--base origin/develop`: In scope — The Complete check with `--base origin/develop` passes on the final tree
- Task owner message 1, no push, no PR, hand back at about 60 commits: In scope — Logic: the branch stays local and under 60 commits
- Task owner message 1, the report (head, commit count, each test and check, Stop hook counts before and after, the lint on Hard Eng's own files, what was not checked): In scope — The Complete check with `--base origin/develop` passes on the final tree
- Common rules, never write a provider key in one piece: In scope — Logic: the branch history holds no provider key prefix in one piece
- Common rules, owner messages kept word for word with a row each: In scope — Logic: each task owner message has its own row and its words in the scratch file
- Common rules, the plan record checklist (`capture_fresh.TAKING_FILES`, the commit cap, the final head and hooks tree, counts and timing that name their commit): In scope — Logic: the branch changes none of the capture-fresh taking files
- Common rules, the real-project comparison: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the task owner runs one per release group, and message 1 asks for none
- Retired model IDs come from a source, not memory: Proposal — the list is the "Retired Models" table of the Claude API skill's `shared/models.md` (bundled skill 2.1.341, cached 2026-11-03, read 2026-12-10), full IDs only, less Claude Sonnet 4.5, which Amazon Bedrock still serves; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- Instruction files that a project marks generated or vendored in `.gitattributes`: Proposal — skipped, as the other changed-line rules skip them; a project that copies a third-party skill keeps one fact-based way out; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- `check` refuses a state it accepted before (AGENTS.override.md, `install_new` flows of `release_canary.py`): Proposal — the new-project flows run `setup.sh`, which writes only Hard Eng's own instruction text; a scratch setup run proves its instruction files give no finding, so no flow reaches the refusal; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.hooks/gate_runner.py` (`run_limited_gate` prints each gate's CHECK, PASS and FAIL lines and gets the gate's limit as `timeout`); `.hooks/challenge.py` (`review` starts each reviewer with `TIMEOUT_SECONDS`); `.hooks/comments.py` (`validate_suppressions` reads the one diff of a check and runs the changed-line rules, `ui_source_check` among them, in the quick and the full check); `.hooks/rule_files.py` (`prose_lines` and `CODE_SPAN`, the one Markdown reader); `.hooks/agent_hooks.py` (`completion`, the Stop hook output); `.hooks/deliver.py` (`add_deliver_commands`, `deliver`); new `.hooks/instruction_text.py` (the instruction-file set and its forms) and new `.hooks/problems.py` (the problems file).
Same cause: the elapsed lines of a run under a limit are all in `run_limited_gate` (PASS, FAIL and the error FAIL); `COVERED`, the cache-hit PASS of `gate_cache.py`, the changed-Dart PASS of `dart_changed.py` and the twin PASS of `compiler_twin.py` run nothing under that limit, so they keep their form. The challenge limit bounds one reviewer run in `review`. No other place writes an interim report or reads one.
Single source: the gate limit is `gate_times.gate_limit`, which `run_gate` passes on; the reviewer limit is `challenge.TIMEOUT_SECONDS`; the Markdown prose reader is `rule_files.prose_lines`; the problem kinds live only in `problems.py`; the instruction forms live only in `instruction_text.py`. Searched `.hooks/*.py` for other copies of a booster list, a model ID list and a problems path: none.

## Decisions + authorization

Blockers: Reviewer: Pending — the second reader has not run; the common builder rules give the task owner the start of the second reader, so this builder starts none. Will the task owner start the second reader on this plan and its three sources?
Handoff: Clarification
Authority: Autonomous — "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); task owner message 1 scopes the work to #1133 items 3, 4 and 5

## Acceptance + steps

- [ ] A gate's PASS and FAIL lines print the elapsed time and the limit that stops the gate → `tests/test_time_signal.py::test_a_gate_result_line_names_its_limit`: a passing, a failing and a timed-out gate each print `elapsed <seconds>s of <limit>s`, with the limit `run_gate` passes; the Stop hook's failure parser still reads the FAIL line.
- [ ] Each challenge reviewer run prints its elapsed time against the reviewer time limit → `tests/test_time_signal.py::test_a_challenge_reviewer_run_names_its_limit`: a fake reviewer run prints `elapsed <seconds>s of 1800s`, and the `Independent review by ...` line stays the same.
- [ ] `problem add` appends one entry with a new number, a kind and the text, and `problem close` appends a close line for an open number → `tests/test_problems.py::test_add_and_close_append_lines`, `tests/test_problems.py::test_an_unknown_kind_or_number_is_refused`.
- [ ] The Stop hook adds each open problem to its message and never blocks on it, for Claude, Codex and Antigravity → `tests/test_problems.py::test_the_stop_hook_shows_open_problems_for_each_agent`; an open entry changes neither the failure summary nor the repeat count → `tests/test_problems.py::test_an_open_problem_is_not_a_repeat_failure`.
- [ ] `check` prints each open problem after its result line → `tests/test_problems.py::test_check_prints_open_problems`.
- [ ] The HE Build skill names the problem command for a blocker the agent cannot clear → `tests/test_problems.py::test_the_build_skill_names_the_problem_command`: the skill's command line parses with the real `problem` parser.
- [ ] Logic: the Stop hook with no problems file starts no process, imports no module, opens no file and compiles no regex more than develop → N/A — counted, not a test: the count probe runs the real `hard-eng.py stop claude` entry on develop and on the head, with no problems file; counts under Verification.
- [ ] An added line of an instruction file with a listed form fails the quick and the full check; an old line does not → `tests/test_instruction_text.py::test_an_added_line_fails_the_quick_and_full_check`, `tests/test_instruction_text.py::test_an_old_line_passes`.
- [ ] Logic: the instruction-file set holds exactly the listed paths → `tests/test_instruction_text.py::test_the_file_set`: nested `AGENTS.md`, `CLAUDE.local.md`, a symlinked `CLAUDE.md`, `.claude/rules`, `.claude/commands`, `.claude/agents` and `.claude/output-styles` files, a `SKILL.md` and a Markdown file in a folder below one are in; a `references/` file with no `SKILL.md` above it, `README.md` and a non-Markdown file are out.
- [ ] Logic: two or more capital boosters on one prose line fail → `tests/test_instruction_text.py::test_forms_fail` (booster rows); near misses in `tests/test_instruction_text.py::test_near_misses_pass`: one booster, `impact: CRITICAL` front matter, a table row with one, `**MUST read when**`, boosters in a code span or fenced block, `ALWAYS_ON`.
- [ ] Logic: the step-by-step form and a scratchpad or brainstorm tag fail → `tests/test_instruction_text.py::test_forms_fail`; near misses: "a step by step guide", "think about each step", a tag in a code span or fenced block.
- [ ] Logic: the show-your-reasoning form fails → `tests/test_instruction_text.py::test_forms_fail`; near misses: "show the reasoning of the ADR", the phrase in a code span.
- [ ] Logic: a generic check-your-work form fails, and a sentence that names a command passes → `tests/test_instruction_text.py::test_forms_fail`; near misses: "Reverify affected work afterwards", "re-verify before sharing", "double-check the lock file", "re-verify your work with `pytest`".
- [ ] Logic: a token number with a budget or countdown word fails → `tests/test_instruction_text.py::test_forms_fail`; near misses: "Do not impose a token budget", "files over 25,000 tokens", "a 36,000-byte cut".
- [ ] Logic: a retired Claude model ID fails, and a served or cloud-host form passes → `tests/test_instruction_text.py::test_forms_fail`; near misses: `claude-opus-5-5`, `claude-sonnet-4-5-20250929`, `anthropic.claude-3-haiku-20240307-v1:0`, `claude-3-haiku@20240307`, a longer ID that starts with a retired one.
- [ ] Logic: each pass form and each near-miss row passes → `tests/test_instruction_text.py::test_near_misses_pass`.
- [ ] Logic: every tracked instruction file of Hard Eng, read as all added lines, gives no finding → `tests/test_instruction_text.py::test_hard_eng_instruction_files_are_clean`; plus a scratch `setup.sh` run into a new project, its instruction files scanned the same way (Verification).
- [ ] The changed rule text passes the Writing Great Skills Reader and one Claude and one Codex judge case → N/A — model runs, not a test; results under Verification.
- [ ] Logic: no always-loaded file grows, and the requirement file stays under 36,000 bytes → N/A — byte counts before and after under Verification, plus a `tests/test_skill_links.py` run.
- [ ] Logic: the branch changes none of the files of running builders → N/A — a diff fact: `git diff --name-only origin/develop` lists none of them (Verification).
- [ ] Logic: the branch changes none of the capture-fresh taking files → N/A — a diff fact: no file of `capture_fresh.TAKING_FILES` in the diff (Verification).
- [ ] Logic: each fix commit follows its failing test commit → N/A — commit order, listed under Verification.
- [ ] Logic: each task owner message has its own row and its words in the scratch file → N/A — a record fact: `owner-messages.txt` in the scratch folder.
- [ ] Logic: the branch stays local and under 60 commits → N/A — `git rev-list --count origin/develop..HEAD` under Verification; no push.
- [ ] Logic: the branch history holds no provider key prefix in one piece → N/A — the common rules' `git log -p` grep, result under Verification.
- [ ] The Complete check with `--base origin/develop` passes on the final tree → N/A — the check itself; log under Verification.

## Baseline + execution

Result: Passed
Evidence: develop `491e4afc3`: `python3 .hooks/hard-eng.py check --base origin/develop --quick --plan-stage Draft` exit 0 (the change reads no package, so only `secrets-files` ran: PASS); the GitHub check runs of `491e4afc3`: 16 success, 1 skipped, 0 failed (read 2026-12-10).
Execution: one builder (this session), in order: the time signal, the problem channel, the lint; each part a failing test commit, then its fix. Then the rule text with its Reader and judge cases, focused tests, static gates through `check`, one `challenge --local` round and one closing round, then the Complete check. No push, no PR.

## Risks + recovery

A false finding of the lint blocks every project: each form is one exact phrase with near-miss rows, prose only (no code span, no fenced block), added lines only, and Hard Eng's own instruction files must give none. The gate result line gains ` of <limit>s`; the Stop hook's failure parser and the debt line reader match on the start of the line, and a test proves the parser still reads it. Recovery: revert the commits; the problems file is gitignored local state, and deleting it loses only open notes.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — agent tool commands and a hook with no product user journey; the tests drive the real `check`, `problem` and Stop hook entries.
Real service: N/A — no outside service is called.
AI calls: N/A — the change adds no AI call; the judge cases are a check of rule text, not product code.
Retro: Pending

Delivery target: PR
Delivery: Pending — required remote proof.
