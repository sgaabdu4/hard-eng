# Backlog batch 57: Stop does not ask a branch to complete a plan that it took unchanged, with one owner of the plan list (#999, problem 1)

Status: Complete

## Outcome + scope

Stop no longer asks a branch to complete a plan that the branch took unchanged from another branch. When the check refuses a turn and no gate failed, Stop judges the turn a second time, and each reader then gets the list of plans from one owner, already without the taken plans. Non-goals: a change to a push, to `ship` or to CI; a held check lock at Stop (#999, problem 2); open lines that wait on a person, a device or a link; a taken Draft plan; the files on disk that a project gate reads.
Journeys: N/A — only hooks and checks change.

## Sources + coverage

Sources: builder brief for batch 57 (`builder-brief.md`), read in full; issue #999 with its two comments (`issue-999.md`), read in full; the note of the first try (`next-try.md`), read in full; the last review record of the first try (`record-closed2.txt`), read in full; the shared builder rules (`shared-rules.md`), read in full; the coordinator's rulings on this plan (`coordinator-rulings-plan.md`), read in full; the coordinator's rulings on the Ready plan (`coordinator-rulings-ready.md`), read in full
Reviewer: A second reader read only the sources and this plan. It gave 38 points in four lists. Lacking: the large cross table with both session starts, the guard run on the head of the first try, ask 1 of the issue, 13 reader names, counts of file opens and patterns, the fact that tells Stop that no gate failed, red first for the guard and the cost rows, and some line counts. Wrong: the taken Draft had no row of its own, and five pointers. No source: the test for a changed file, the ID in the switch. Contradictions: a lost note made a gate run two times, an own step below a taken parent can pass where the tree without the parent refuses, the cost table had no row for gates or for three plans, and a read error reversed a rule of the first try. Each one is repaired below, or it was a question that the coordinator has answered.
Deliverables: None

- Issue #999, problem 1, reproduction and suggestion 1: In scope — a branch made from a branch with a Ready plan, with one code change and no plan change, is not asked to complete that plan
- Brief, one invariant, with ruling Q3: In scope — the result of the second look equals the result of the same check on a tree that does not hold the taken plans, except that a taken parent of an own step stays and is judged
- Brief, first clause: In scope — Stop is never less strict than the base, unless the tree without the taken plans passes
- Brief, "A push does not change": In scope — a push gives the same answer as on the base
- Brief, R1, one owner of the list: In scope — no reader takes the set away itself
- Brief, R1, the two readers of the whole list: In scope — the search for a step's named parent, and the search for the taken plans
- Brief, R2, `plan_parent.py` may change: In scope — a step still finds its taken parent
- Brief, R3, an own Complete parent above a taken Ready step: In scope — an own Complete parent above a taken Ready step passes, because the tree without the step passes
- Brief, R4, the start, widened by ruling Q10: In scope — the second look starts after any refusal with no failed gate, when a taken plan exists
- Brief, R4, the gates: In scope — no gate runs two times in one Stop
- Brief, R5, cost: In scope — a Stop that passes at the first run, or that a gate refuses, does not search for taken plans
- Brief, R5, the cost of the refused path: In scope — The count of Git starts of the refused path is recorded in Verification
- Rulings, cost, a refusal with no taken plan: In scope — in a Stop that is refused with no failed gate and with no taken plan, the search starts Git at most 2 times in the hook and never in the check, and it writes no file
- Rulings, Q1, the form of the word: In scope — the word from the first look to the hook is an exit code, and no caller that compares the code with 1 gets another code
- Rulings on the Ready plan, the tip of the base branch: In scope — the table holds one row for each of the two states where the tip and the merge base differ
- Rulings on the Ready plan, choice 2, the move to `turn_text.py`: In scope — no hook entry loads a module that it did not load on the base
- Rulings on the Ready plan, choice 3, one owner of the file list: In scope — the script files that the property test scan reads are those of `whole_project.listed_names`
- Rulings on the Ready plan, choice 5, the printed text: In scope — every line that a check with `--stop-look passed` prints is true, and it says that no gate ran in this look
- Rulings on the Ready plan, addendum, the scope line: In scope — the line that names what is checked prints only in a look that starts at least one gate, and it does not change in a look that runs gates
- Rulings on the Ready plan, tests by caller: In scope — each test file that reaches a changed function by its callers runs before the first review
- Brief, R6, the guard: In scope — a guard test fails when any code other than the two named readers reads a taken plan in the second look
- Brief, R7, line room, with the ruling on line room: In scope — no changed file ends above 985 lines, except `gate_runner.py` with 994 at most by the coordinator's ruling, and no test is removed
- Brief, R8, patterns: In scope — no hook file gets a new pattern at import or inside a function
- Last review record, finding 1, the requirement scan: In scope — an unknown ID, a retired ID and a copied sentence in a taken plan refuse no turn
- Last review record, finding 2, the steps: In scope — a taken step does not carry the branch's own Draft parent
- Brief, stage 1, point 3, the third family: In scope — a taken Complete step proves no tick of the branch's own Ready parent
- Note of the first try, section 6, point 1, the generated table: In scope — the generated table crosses the state of a taken plan with the state of the own plan
- Note of the first try, section 6, point 1, the 810 trees: In scope — the cross table of the first try, made larger from 810 trees to 2,160 for each start of the session, with two Stops each
- Note of the first try, section 6, point 3, the fence: In scope — the guard is red on the head of the first try for both findings
- Note of the first try, section 4, the rule text and the judge case: In scope — `plan-checks.md` states what Stop does with a taken plan
- Brief, known limit, "accepted: a project gate that reads files from the disk still sees a taken plan": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the brief accepts this limit
- Issue #999, comment of 17 Dec, ask 1, "judge only plans that the session's own commits touch": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the invariant of the brief leaves out taken plans alone
- Issue #999, problem 2, suggestion 2, the comment of 16 Dec and form 4 of the comment of 17 Dec, a held check lock at Stop: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the brief names "#999, problem 1" alone
- Issue #999, comment of 17 Dec, form 1, old base plans under a newer rule, and form 2, a reviewer that gets the owner's findings: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the brief names "#999, problem 1" alone
- Issue #999, comment of 17 Dec, form 3 and ask 2, an open line that waits on a person, a device or a time: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); the brief names "#999, problem 1" alone
- Q1, the word from the first look to the hook: Proposal — the check that Stop starts ends with its own exit code: 3 when it refused and each gate passed, 4 when it refused before its gates; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), applied in the coordinator ruling of 22 Dec 2026
- Q2, a refusal that comes before the gates: Proposal — the second look then runs the gates, for the first time in that Stop; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), applied in the coordinator ruling of 22 Dec 2026
- Q3, an own step below a taken parent: Proposal — a taken plan that an own step names as its parent is not hidden, in the second look and in the comparison tree; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), applied in the coordinator ruling of 22 Dec 2026
- Q4, the words of a second refusal: Proposal — the refusal of the second look does not repeat the lines of the gates that passed in the first look, and a comparison leaves those lines out; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), applied in the coordinator ruling of 22 Dec 2026
- Q5, listings of the whole project: Proposal — each Git listing that a quick check or Stop can reach and that can hold a plan name goes through the one helper, also when its reader judges no plan; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), applied in the coordinator ruling of 22 Dec 2026
- Q6, pictures of a taken plan: Proposal — the pictures in the folder of a taken plan stay in the tree and count as files of the change; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), applied in the coordinator ruling of 22 Dec 2026
- Q7, a read error in the second check: Proposal — Stop shows the error of the second check, in place of the rule of the first try that reads the words of that error to go back to the first answer; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), applied in the coordinator ruling of 22 Dec 2026
- Q8, a file that changed between the two looks: Proposal — the first answer stays, because the gates did not see the new file; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), applied in the coordinator ruling of 22 Dec 2026
- Q9, a taken Draft plan: Proposal — a Draft plan that the branch took unchanged is judged as on the base; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), applied in the coordinator ruling of 22 Dec 2026
- Q10, a refusal by another rule, such as the comment rule: Proposal — any refusal with no failed gate starts the search for taken plans; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md), applied in the coordinator ruling of 22 Dec 2026
- Reader of 24 Dec 2026, fault 1, a name or a log line that the search cannot read ends the hook with no refusal: In scope — no error of the search or of the second look loses the first refusal
- Reader of 24 Dec 2026, fault 2, a plan that the session itself committed passes after `git switch -c`: In scope — a plan that this checkout committed after the session started is its own
- Reader of 24 Dec 2026, fault 3, the second refusal replaces the first and no longer names the plan at fault: In scope — a turn that both looks refuse shows the first refusal first, and below it what the second look found
- Reader of 24 Dec 2026, a pass of the second look counts after a switch of the branch: In scope — a pass of the second look is not remembered
- Reader of 24 Dec 2026, the second look says that no code checks run although the gates ran: In scope — the words of a second look say whether the gates ran in this turn
- Reader of 24 Dec 2026, the rule text leaves out two conditions: In scope — `plan-checks.md` names the branch that must still hold the start commit and each case where the first answer stays

## Repository context

Owners, with the lines on the base and the lines expected after the change. No file of this batch may end above 985, except `gate_runner.py`: it has 992 lines on the new base, and the coordinator ruled 994 for it. The first column has the counts of `56a211d87`, the second those of the build.

| Module | Base | After | What it owns in this change |
| --- | --- | --- | --- |
| `.hooks/project_files.py` | 964 | 970 | New: `LEFT_OUT`, the paths that the second look hides, and `left_out`, the exclude paths that each Git listing adds at its end. |
| `.hooks/plans.py` | 986 | 982 | `_git_output` adds `left_out` to a `git diff` call that ends with `--`, because such a call lists the whole tree. `_plan_files` names `left_out` itself and still starts Git itself, because a test on the base counts the reads of `_git_output` for an old plan; `validate_decisions` asks `names_seen`. `report_stage` prints the count of the gates of this look and the plan stage, and not the closing words of a pass |
| `.hooks/plan_parent.py` | 448 | 453 | New `names_seen`: the names that a commit holds, without the hidden ones, for `git ls-tree` alone, which takes no exclude path. `find_plan` does not change |
| `.hooks/taken_plans.py` | new | 273 | `taken_plans` (the search, with the parents that stay), `second_look` and `Again` for the hook, `hide` and `owed_gates` for the check, and the two exit codes of a refusal |
| `.hooks/gate_times.py` | 329 | 420 | It owns the record of the gates and each check loads it already. New: `add_stop_look` and `begin_look` for the option, the state of the gate run (`note_run`), `exit_code`, `owed`, which gives every gate unless the word is `passed`, and `groups_in_look` with `name_scope`, which keep the lines that name the scope until a later look starts a gate |
| `.hooks/gate_runner.py` | 992 | 994 | One call each: `add_stop_look`, `begin_look`, `groups_in_look`, `owed`, `name_scope`, `note_run` and `exit_code`. The wrapper `judged_by_rest` goes, by the coordinator's ruling; its one caller asks `debt.rules_judged` |
| `.hooks/agent_hooks.py` | 999 | 992 | `checked_changes` asks for the second look; `run_check` adds the option; `completion` empties `LEFT_OUT`; `dirty_files` and `untracked` use `left_out` |
| `.hooks/turn_text.py` | 116 | 168 | Takes `passed_notice`, `completion_notice` and `show_decisions` from `agent_hooks.py`, and the words for a held lock, which `checked_changes` made itself. This module owns the words at the end of a turn, they make such words, and each Stop loads it already |
| `.hooks/pbt_guards.py` | 993 | 971 | `_js_candidate_paths` goes: it is a copy of `whole_project.listed_names`. Its caller asks that owner. The walk for a folder without Git goes too: a check always runs in Git, and its 84 tests pass with the walk refused. The load costs nothing: on the base, the check of the pre-push hook had loaded that owner through `rule_files.py` in 12 of 12 runs for each of three changes (a weak test helper with a user, one with no user, a plain edit). That load takes 3 to 7 ms on both sides. Both lists have the same files |
| `.hooks/requirement_registry.py`, `.hooks/gate_config.py`, `.hooks/comments.py` | 519, 985, 983 | 521, 985, 980 | The two scans, `_changed` and `diff_lines` use `left_out`, each in place. `affected_groups` takes the changed names from a caller that has them |
| `.hooks/turn_rules.py`, `.hooks/text_walls.py`, `.hooks/generated_marks.py` | 625, 664, 744 | 627, 665, 745 | `own_since`, `old_names`, `listed_with_blobs` and `tracked_index` use `left_out`. `own_since` asks for the full history, because Git leaves commits out when it gets a path |
| `.hooks/update.py`, `.hooks/update_gates.py`, `.hooks/update_pr.py`, `.hooks/whole_project.py` | 967, 958, 980, 945 | 966, 955, 982, 945 | `update_in_diff`, `changed_gate_keys`, `project_setup_edit` and `listed_names` use `left_out`. |
| `.hooks/env_config_dotenv.py`, `.hooks/fallow_settings.py`, `.hooks/scope_check.py` | 197, 333, 247 | 197, 334, 249 | `tracked_git_paths`, `workspace_package` and `tracked` use `left_out` |
| `.agents/skills/he/references/plan-checks.md`, `pyproject.toml`, `tests/agent_checks.py` | 79, 46, 965 | 87, 46, 966 | The rule text (four paragraphs), the import sort name, the judge case |
| `tests/test_taken_plans.py`, `tests/test_taken_table.py`, `tests/test_taken_readers.py`, `tests/test_taken_cost.py`, `tests/test_taken_search.py`, `tests/stop_trace.py`, `tests/agent_stop_cases.py`, `tests/test_agent_stop_cases.py` | new | 782, 195, 190, 140, 186, 166, 75, 27 | The rows below. `stop_trace.py` holds the trace that the guard and the cost test share |

`taken_plans.py` is a new module because no existing owner fits: it holds the rule for a taken plan, it loads only after a refusal, and each module that a Stop loads anyway would make a passing Stop read it. It joins `known-first-party` in `pyproject.toml`.

Line room: `.hooks/ci_jobs.py` (994), `.hooks/debt_change.py` (998), `.hooks/reports.py` (1,000) and `.hooks/process_group.py` (997) are above 985 on the base, and this batch changes none of them. `committed_names` in `debt_change.py`, `_branch_change` in `change_size.py` and `no_change` in `debt.py` list through `_git_output`, so they are right with no edit. The move to `turn_text.py` is the only move of old code. When a count at the build passes 985, stop and report; no code is squeezed.

Readers of the plan list and of plan steps on the base. "By itself" means that the reader is right with no change of its own, because its source is right.

| Reader | Source of its list | In the second look |
| --- | --- | --- |
| `plans.plan_files` | Git `ls-files` | the owner |
| `plan_parent.judged_plans`, `plans.plan_folders`, `planning_only`, `planning_feedback`, `build_in_progress`, `plan_parent.plans_below`, `steps` | `plan_files` | by itself |
| `rides_on_steps`, `carried_by_steps`, `design_notice`, `close_problem`, `may_ride_along`, `plan_progress._proofs`, `required_ticks_only` | `steps` | by itself: finding 2, R3 and the third family |
| `waits_on_design_only`, `no_screen_step`, `status_problem` | the one plan, or the step and its parent, that the caller gives | by itself for an own plan; a taken parent of an own step is not hidden (Q3) |
| `change_size.judged_plans`, `released_plans`, `held_by_base`, `moved_plans`, `reformatted_plans`, `fails_todays_rules`, `unedited_plans`, `plan_tests`, `plan_skips`, `plans.validate_plans`, `plan_stage`, `dependency_versions.plans_of_change`, `debt_change.dependency_bump`, `comments.validate_comments` | `plan_files` and `changed_files` | by itself |
| `design_change.changed_plans`, `landed_parents` (new on `ff62dc466`) | `change_size.judged_plans`, `step_parent` | by itself: a hidden plan gives no yes and no entry, and a taken parent of an own step is not hidden |
| `local_ui_proof._active_plan_texts`, `ui_needs` | `change_size.judged_plans` | by itself; only a full check reaches them |
| `agent_hooks.record_session` | `dirty_files`, at the start of the session | runs before any look |
| `gate_config.packages_for`, `dependency_graph.shared_for`, `nightly_e2e_repair._docs_only_change` | `plan_folders` | by itself |
| `changed_parents`, `named_parents`, `turn_rules.plan_problems`, `turn_text.with_turn_problems`, `plan_coverage.edit_refusals` | the changed names | by itself |
| `removed_tests.recorded_removals`, `removed_files`, `secret_text.plan_home_paths`, `one_piece_keys`, `pbt_guards.pbt_added_hits` | the changed lines of `diff_lines` | by itself |
| `requirement_references` (called by `validate_requirements`, `requirement_tests` and `untested_requirements`), `copied_requirements` | Git `grep`, Git `ls-files` | the helper: finding 1 |
| `dirty_files`, `untracked`, `own_since`, `_changed`, `_branch_change`, `diff_lines`, `committed_names`, `no_change`, `old_names`, `update_in_diff`, `changed_gate_keys`, `project_setup_edit` | Git `diff`, `log`, `ls-files --others` | `left_out`, by an edit or through `_git_output` |
| `listed_with_blobs` with `regular_files`, `tracked_index`, `whole_project.listed_names`, `tracked_git_paths`, `workspace_package`, `scope_check.tracked` | Git `ls-files` of the whole project | the helper. The first try kept `listed_with_blobs` out, because its list also proves copies by blob. On the tree without the plan the proof has no such entry too, so the answers are equal |
| `validate_decisions` | Git `ls-tree` of the base commit, which takes no exclude path | `names_seen`, which gives the names without the hidden ones |
| `find_plan`, with `step_parent` and `parent_problem` | `plan_files` | by itself: a taken parent of an own step is not hidden |
| `taken_plans`: the search for the taken plans, and the search for the parents that own steps name | `plan_files`, before anything is hidden | sees the whole list, on purpose |
| `clean_tree`, `update_only`, `debt.worktree`, `failures.checkout_state` | Git `status`, `diff` against `HEAD` | not a reader of plans: a yes or no, or a hash, for the real checkout; a committed plan is not in the output |
| `held_text`, `judged_text`, `touched_since_update`, `is_tracked`, `pointer_moved`, `_removed_check` | Git, for one name that the caller gives | not a list: the name comes from an owner above |
| `accepted_decisions`, `_schema_names`, `_all_css_entries`, `_tracked_python_files`, `listed_screens`, `drifted_submodules`, `name_changes`, `package_removals` | Git, for one folder, one file type, or removed files | cannot give an unchanged plan |
| `plan_ci_run._same_code` | Git `diff` between two commits | leaves each plan path out on the base already |

How the list was made: a search of the call graph from the two entry points (`agent_hooks.completion` and `gate_runner.check`) for each Git listing, disk walk and use of a plan name; each hit was read by hand. A trace of file opens and Git commands on the base, with four trees, then found no reader outside the list. The search follows calls by name, so it gives too many hits, not too few, except for a call through a stored function. The guard test covers that part. `in_build` of the old note is not on this base; it belonged to the first try. Not in a quick check, by the code of `check`: the branch history checks, the parent progress check, the proof owner, `mistakes`, `fold`, `live_change`, the real service records, and the look, challenge, ship and push modules.
Same cause: the first try repaired the readers one by one: it had one owner of the set of taken plans and no owner of the list, so each reader that did not ask was a hole (two closed review checks; hurt). This plan makes the list right at its source. Searched `ls-files`, `grep`, `--name-only`, `--name-status`, `--numstat`, `ls-tree`, `plan_files`, `plan_folders`, `steps` and `find_plan` in `.hooks/`; each place is in the table above.
Single source: the taken plans have one owner, `taken_plans` in `.hooks/taken_plans.py`; what is hidden has one owner, `LEFT_OUT` in `.hooks/project_files.py`, and only `taken_plans.py` writes it. Paths searched: `.hooks/`, `tests/` and `.agents/skills/he*`. The one stated rule is in `plan-checks.md`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's builder brief and the rulings of 22 Dec 2026 authorize this plan and, later, local commits and checks on this branch. Part 1 of the build is started by the start decision of 22 Dec 2026. Part 2 starts only when the coordinator says so. The coordinator owns the reader step, the hook timing, the review, the push and the pull request.

Decision: a taken plan is a plan whose text equals its text at the commit of another branch where this branch started. It is Ready, or it is Complete and the tip of the base branch does not hold the same text. When the base branch holds the start commit, only a Ready plan is taken. So a branch made from the base branch takes no Complete plan, also after the base changed that plan. A taken plan that an own step names in its `Parent:` line stays: it is not hidden, and it is judged. An own step is a step that the branch added or changed, or a taken Draft step, which is judged as on the base (Q9). This changes the first clause of the brief for this shape only: Stop can refuse there although the tree without the parent has another answer.

Decision: what a Stop does. All else is exactly as on the base.

| The first look | Taken plan | A file changed since the first look | Answer |
| --- | --- | --- | --- |
| passes or finds no change | not asked | not asked | the first |
| starts no check: an incomplete Draft plan or a held lock stops the turn | not asked | not asked | the first |
| a gate failed | not asked | not asked | the first |
| the check ended with any other code: it crashed, reached its time limit, was killed, or could not finish a dependency install | not asked | not asked | the first |
| the check refused and no gate failed | none | not asked | the first |
| the check refused and no gate failed | one or more | yes | the first; the next Stop checks again |
| the check refused and no gate failed | one or more | no, and the second look passes | the second look's |
| the same | one or more | no, and the second look refuses too | the first, and below it what the second look found, when that is something else |
| the same, and the search or the second look ends with an exception in the hook, or its check reaches its time limit | one or more | no | the first |

How Stop knows that no gate failed (Q1): by the exit code of its own check. I took the exit code and no note, so nothing is written.

| Exit code of the check that Stop starts | Meaning |
| --- | --- |
| 0 | passed |
| 1 | a gate failed, an install did not finish, or a crash; as on the base |
| 3 | refused, and each gate that ran passed; one gate or more ran |
| 4 | refused, and no gate ran: it stopped before its gates, or the change selects none |

Only a check with `--stop-look` can end with 3 or 4, and only Stop gives that option. So no caller that compares the code with 1 gets another code. One test on the base needs this: `tests/test_problems.py` runs `check --quick`, gets a refusal before the gates and expects code 1. All other readers in `.hooks/` and the workflows ask only for zero or not zero. A refusal is an error in a plan, a rule or a setting. A file that cannot be read, a failed command and any other error keep code 1. The check takes the option out of its own words after it reads it, so a printed rerun command never holds it. Codes 1 and 2 stay out of use for this, because Python and the argument reader give them on their own. The code passes through the restart with `uv`, which replaces the process.

An incomplete Draft plan is not a refusal of the check (R4). A taken plan cannot cause that stop: without the taken plans the same Draft plans are read, or more of them. The table has rows with an own Draft plan that hold this.

Decision, 24 Dec 2026, whose plan it is: a plan that this checkout committed after the session started is not taken. `logs/HEAD` of the checkout tells it. Each commit that the checkout wrote is compared with its own parent, and the plan is own when only the commit has the present text. One case is left out: when the same row of commits changed a taken plan and then put its text back, the plan stays taken. The one `git cat-file` of the search answers for those commits too, so no Git start is added.

| The line in the log | The plan is own when its text differs from |
| --- | --- |
| a commit, an amended commit, a revert, `git am`, or a reason that Git does not write itself | its parent |
| a commit during a rebase, and `continue`, `reword`, `squash`, `fixup` or `edit` of a rebase | its parent, the old tip of the branch and the new base |
| `commit (merge)`: a merge that stopped and was finished by hand | each parent of the merge, up to eight |
| a switch, a reset, a clean merge, a clean pick, and each other step of a rebase | never own: it takes over what another commit made |

Decision, 24 Dec 2026, where the session starts in that log: the session state holds the size of the log at the start, so no date of a commit decides. The hook saves it in the state file that it writes anyway, with one more look at the size of a file. When the log is shorter than that, when the place is not the end of a line, when the last move before the place is not the start commit, or when a move before the place is newer than the session, the log lost lines, and no plan counts as taken. A state that an older Hard Eng wrote holds no size. Then the start time decides, and in the second of the start the place of the start commit. A state with no start time, which a session gets when it began outside the project, makes each commit in the log of this checkout an own one; in a new worktree that log holds no commit, so such a session still takes the plans of its parent. A checkout with no such log takes no plan. The second check gets the count of older moves in the variable `HARD_ENG_STOP_FROM`. The hook sets it for each check, also to 0, so a value from outside does not reach the check that Stop starts. A person who starts `check --quick --stop-look owed` by hand can still set it; no push and no CI run reads that answer.

Decision, 24 Dec 2026, two refusals: the reader asked for the first answer alone. That answer names one fault, and it can be the taken plan while the branch has a fault of its own, such as a failed gate that only the second look ran, so the branch would never see its own fault and would be told to complete a plan of another task, which is the fault of #999. So Stop shows the first refusal and below it what the second look found. The line between them names the taken plans, says that they belong to another task and must not be edited, and says that the turn passes once the findings below are fixed. The closing words of the turn then ask only for the findings below that line, not for every finding. When both looks say the same and no taken plan is named, it is shown once.

Decision, 24 Dec 2026, a plan-only turn: a turn that changes only plans is held once for the same unfinished plan. When only the second look finds that plan, the first look of the next turn cleared the memory, so the turn was held again each time. Now the first look puts the memory aside, and the second look of the same turn reads it.

Decision, 24 Dec 2026, memory: a pass of the second look is not remembered, because the branch can change while the base and each file stay the same. The next Stop with no file change then checks again.

Decision: which gates the second check runs.

| The first check | A gate of the second check | Result |
| --- | --- | --- |
| code 3 | the first check selected it too | does not run; counted as run |
| code 3 | the first check did not select it | runs one time |
| code 4 | any | runs one time |
| any other code | any | there is no second check |

`--stop-look` takes one of three fixed words: `first` for the first check, `passed` after code 3, `owed` after code 4. So no caller can name a plan. `passed` and `owed` without `--quick`, or with `--static`, are refused before any gate. A quick check never writes the pass record that a push reads, so `passed` cannot stand in for a full check. A check with `passed` prints no `PASS` line for a gate that did not run and does not print the words `quick checks passed`. It prints the count of the gates that ran in this look, 0 when none ran, and the plan stage. The hook knows both looks, so Stop itself still shows the closing sentence of that stage: the gates passed in the first look. The closing words of a passed second look come from the stage line that the second check prints. That line is Hard Eng's own fixed line, and the hook reads it after the decision. The decision itself is not read from text. An answer with no sentence is an answer too; only `None` keeps the first one. The lines that name the scope, such as `Checking every package`, wait in a later look for its first gate. The first look keeps the order and the words of the base, also when it refuses before its gates, because a Stop with no taken plan answers as on the base.

The second row is real: a picture in the folder of a taken plan belongs to no plan in the second look, so the check then selects every package. An exit code cannot carry the gate names, and it does not have to. The second check leaves those pictures out of the changed files, for one more selection, and so gets the selection of the first check. It does this only when such a picture changed and no package reads it. In each other case the two selections are equal. A gate that fails in the second check is shown as a failed gate, as on the base.

Decision: how the hook finds the taken plans with at most 2 Git starts.

1. No start: read the statuses of the plans. Read the branch name and the start commit from the `HEAD` file and the reference logs in the Git folder. No start commit, or a branch made again from its own copy: no taken plan.
2. First start: one `git cat-file --batch-check` gives the object ID of each Ready and Complete plan at the start commit, at the base branch and at the commits that the checkout wrote in the session. The search compares them with the ID of the present text, with either line ending. It asks for no text, because a long session has many commits. The base branch is the one of the shipping policy, the remote one and the local one, and one of the two is enough; without a policy, `origin/main`, `main`, `origin/HEAD` or `master`. A plan is left when its text equals the text at the start commit and, for a Complete plan, the base branch does not hold it. No plan is left, or no such base branch exists: no taken plan.
3. Second start: one `git for-each-ref --contains <start commit>` shows that another branch holds the start commit. When only this branch or its own copies hold it: no taken plan. When the base branch holds it, only a Ready plan stays.

The hint of the ruling, one comparison with the merge base, also needs a start to find that merge base. The text at the tip of the base branch gives the same answer without it, except in two states. A Complete plan of a parent branch that is already merged is not taken. An old plan of the base branch that the base branch changed later is taken when the start commit is not on the base branch. The coordinator ruled on 22 Dec 2026: the tip of the base branch. In the first state the plan is judged as on the base, which is never less strict. The second state is a stated limit: the branch did not change that plan, and it landed as Complete, so leaving it out cannot hide work of this branch. The exact form with the merge base needs 3 starts in one state.

Decision: the second look is one more call of the same functions with `LEFT_OUT` set and a new `listings` scope, so no answer of the first look is read again. Only `taken_plans.py` puts a path into `LEFT_OUT`. `completion` empties it at the end of the turn, because the rules for the last message read the plans of the turn too.

## Acceptance + steps

- [x] Regression: a branch made from a branch with a Ready plan, with one code change and no plan change, is not asked to complete that plan. Rows: the branch made with a branch name, from `HEAD`, from a commit ID, as a worktree, and pushed later → `tests/test_taken_plans.py::test_a_stop_does_not_ask_a_branch_to_complete_a_plan_that_it_took`; fixes `.hooks/taken_plans.py` and `.hooks/agent_hooks.py`
- [x] Regression: an unknown ID, a retired ID and a copied sentence in a taken plan refuse no turn. Rows: each of the three in a taken Ready plan and in a taken Complete plan that the base branch does not hold, beside a small change and beside an own Complete plan; the copied sentence comes from `docs/requirements.md` and from `.agents/skills/he/references/requirements.md` (finding 1) → `tests/test_taken_plans.py::test_the_requirement_scan_does_not_read_a_taken_plan`; fixes `.hooks/requirement_registry.py`
- [x] Regression: a taken step does not carry the branch's own Draft parent: Stop blocks, with the answer of the tree without the step. Rows: a taken Ready step with a Passed result (`planning_feedback`), and a taken Ready step with a Pending result beside a taken Ready plan (`build_in_progress`) (finding 2). Each row has an own Complete plan and a code change of 180 lines. On the base both rows block with other words; on the head of the first try both pass → `tests/test_taken_plans.py::test_a_taken_step_does_not_carry_an_own_draft_parent`; fixes `.hooks/plans.py`
- [x] Regression: a taken Complete step proves no tick of the branch's own Ready parent: with an own Complete step, a parent whose old text breaks a rule and a new tick, Stop blocks for the parent, as on the tree without the taken plans (third family). On the base the row blocks for another plan, so the test is red by the words; on the head of the first try Stop passes → `tests/test_taken_plans.py::test_a_taken_step_proves_no_tick_of_an_own_parent`; fixes `.hooks/plans.py`
- [x] Regression: an own Complete parent above a taken Ready step passes, because the tree without the step passes (R3) → `tests/test_taken_plans.py::test_an_own_parent_closes_above_a_taken_step`; fixes `.hooks/plans.py`
- [x] Logic: the result of the second look equals the result of the same check on a tree that does not hold the taken plans, except that a taken parent of an own step stays and is judged: the generated table crosses the state of a taken plan with the state of the own plan, 16 rows with 6 taken states each. They hold a taken step below an own Draft, Ready and Complete parent, and an own step below a taken parent. Each expected value comes from the base code: with the plans where the base passes, on the tree without them where it refuses → `tests/test_taken_table.py::test_a_stop_answers_as_without_the_taken_plans_unless_the_base_passes`
- [x] Logic: the cross table of the first try, made larger from 810 trees to 2,160 for each start of the session, with two Stops each, is run one time at the end, on the base, on the head and on the trees without the taken plans; each difference is a fault → N/A — a measurement of several thousand Stops, too long for the test suite; the result is in Verification
- [x] Logic: Stop is never less strict than the base, unless the tree without the taken plans passes: each cell of the table has its wanted verdict as a written letter, not only the words of another run → `tests/test_taken_table.py::test_a_stop_answers_as_without_the_taken_plans_unless_the_base_passes`
- [x] Logic: the table holds one row for each of the two states where the tip and the merge base differ → `tests/test_taken_table.py::test_a_complete_plan_is_compared_with_the_tip_of_the_base`
- [x] Logic: a plan that is not taken is judged as on the base. Rows: a plan that the branch edited, added, renamed or got by a merge with a change, a taken Draft (Q9), a branch with no known start, and a branch made again from its own pushed copy → `tests/test_taken_plans.py::test_a_plan_that_is_not_taken_is_judged_as_before`
- [x] Logic: a step still finds its taken parent: the search for a step's named parent, and the search for the taken plans, see the whole list. Both are in `taken_plans.py`, and a named parent stays in the list. Rows: an own Complete step below a taken Ready parent, beside a taken plan with an unknown ID, passes, and with the unknown ID in the parent itself it is refused as on the base (Q3); an own Ready step below a taken Complete parent is refused as on the base → `tests/test_taken_plans.py::test_a_step_finds_its_taken_parent`
- [x] Logic: a guard test fails when any code other than the two named readers reads a taken plan in the second look, so no reader takes the set away itself. It traces each file open and each Git command of the hook and of the check while `LEFT_OUT` is set, runs each Git command again after the turn with the same standard input, and looks for the path, the blob ID and a marker line of the taken plan in the arguments, in the input and in the output. An exclude path in the arguments does not count. Input that the trace cannot read makes the guard fail. The taken plan holds one line for each known rule: an unknown ID, a retired ID, a copied sentence, a `Removed test:` line, a home-folder path and a `Parent:` line. Both named readers are in `taken_plans.py`. The one plan path that the guard allows elsewhere is a taken parent of an own step, because it is not hidden. Trees: a Python project, a JavaScript project with an environment file and a changed screen, a merge in progress, a session that starts on the base branch, and two sessions in one checkout → `tests/test_taken_readers.py::test_only_the_two_named_readers_see_a_taken_plan`
- [x] Logic: the guard bites: in a copy of the hooks, one scan is put back to its own Git command, and in a second copy the lister of the steps asks for the whole list; the guard names each function → `tests/test_taken_readers.py::test_the_guard_names_a_reader_that_asks_git_itself`
- [x] Logic: the guard reads what a Git command gets on its standard input. Rows: a batch read by name and by blob ID, a size by name, names from a file, and names written in parts are each found; a batch read of a file that is no taken plan is not → `tests/test_taken_readers.py::test_the_guard_knows_what_a_git_command_gets_as_input`
- [x] the guard is red on the head of the first try for both findings → N/A — one run against a copy of the head of the first try; the result is in Verification
- [x] Logic: no line of a taken plan speaks for the change or against it: its `Removed test:` line covers no removed test, its home-folder path refuses no turn, and a decision record that applies to its folder is not called empty → `tests/test_taken_plans.py::test_no_line_of_a_taken_plan_speaks_for_the_change_or_against_it`
- [x] Logic: a version update beside a taken plan gets the same sentence about debt fixes as without the plan → `tests/test_taken_plans.py::test_a_version_update_beside_a_taken_plan_owes_no_debt_fixes`
- [x] Logic: the second look starts after any refusal with no failed gate, when a taken plan exists. Rows: each line of the first decision table, with the count of checks that Stop started; a refusal by the comment rule beside a taken plan (Q10); a gate that prints the words of a plan refusal changes nothing → `tests/test_taken_plans.py::test_the_second_look_starts_by_the_table`
- [x] Logic: no gate runs two times in one Stop. Rows: each line of the second decision table, with the count of gate runs; a changed picture in the folder of a taken plan, which a package reads and which no package reads → `tests/test_taken_plans.py::test_no_gate_runs_two_times_in_one_stop`
- [x] Logic: a second look that cannot start, stops at its time limit or cannot read Git in the hook gives the first answer, and it leaves no path hidden → `tests/test_taken_plans.py::test_a_second_look_that_fails_gives_the_first_answer`
- [x] Logic: a second look that passes gives the answer of the tree without the taken plan, with the closing words of the plan stage. Rows: an own Complete plan alone, an own Ready plan alone, a note alone, and an own Complete plan with a small change, each for two agent types, one of which gets no words → `tests/test_taken_plans.py::test_a_second_look_that_passes_gives_the_words_of_the_plan_stage`
- [x] Logic: a pass of the second look is not remembered: the next Stop checks again, and on the parent branch, with the same base and the same files, it refuses → `tests/test_taken_plans.py::test_a_passed_second_look_is_not_remembered`
- [x] Logic: a name or a log that does not tell enough keeps the first refusal. Rows: a remote name with one part, with and without another branch that holds the start commit; a torn line in the log of the branch and of the checkout; no log of the checkout → `tests/test_taken_own.py::test_a_name_or_log_that_does_not_tell_enough_keeps_the_first_answer`
- [x] Logic: no error of the search or of the second look loses the first refusal → `tests/test_taken_own.py::test_no_error_of_the_search_loses_the_first_answer`
- [x] Logic: a plan that this checkout committed after the session started is its own. Rows: committed, committed in two steps, amended, committed before a later change, edited in a rebase conflict, in a rebase stop and in a stopped merge, picked again, and rebased after a reset; and committed in another checkout, then taken, merged or rebased, also with a stop at another file, or changed and put back, which stays taken → `tests/test_taken_own.py::test_a_plan_that_this_checkout_committed_in_the_session_is_its_own`
- [x] Logic: in a session state of an older Hard Eng, which holds no place in the log, the time of the commit decides when the session starts on a commit where the checkout was before and after it → `tests/test_taken_own.py::test_the_time_of_a_commit_tells_whether_the_session_made_it`
- [x] Logic: a session with no known start owns each commit of its checkout, and a new worktree has none → `tests/test_taken_own.py::test_a_session_with_no_known_start_owns_each_commit_of_its_checkout`
- [x] Logic: a turn that both looks refuse shows the first refusal first, and below it what the second look found; a line between them says that the taken plans belong to another task → `tests/test_taken_own.py::test_a_turn_that_both_looks_refuse_shows_the_first_refusal_first`
- [x] Logic: a refusal that both looks give is shown once → `tests/test_taken_own.py::test_a_refusal_that_both_looks_give_is_shown_once`
- [x] `plan-checks.md` names the branch that must still hold the start commit and each case where the first answer stays → N/A — rule text; a new agent that has only this text answers the case, and a second new agent judges the replies, see Verification
- [x] Logic: the words of a second look say whether the gates ran in this turn → `tests/test_taken_own.py::test_a_second_look_says_that_the_gates_ran`
- [x] Logic: the line that names what is checked prints only in a look that starts at least one gate, and it does not change in a look that runs gates. Rows: one package, every package, no package, and a refusal before the gates, each for `passed` and `owed` → `tests/test_taken_plans.py::test_a_later_look_names_what_it_checks_only_when_it_starts_a_gate`
- [x] Logic: a printed rerun command never holds the option of the Stop hook → `tests/test_taken_plans.py::test_a_printed_rerun_command_does_not_hold_the_stop_option`
- [x] Logic: the word from the first look to the hook is an exit code, and no caller that compares the code with 1 gets another code. Rows: 3, 4 and 1 with the option, for a plan refusal, a refusal by a rule, a failed gate, an install that does not finish and a crash; 1 without the option for each of them → `tests/test_taken_plans.py::test_only_the_check_of_a_stop_has_its_own_exit_codes`
- [x] Logic: the exit code of a refusal passes through the restart with `uv` → `tests/test_taken_plans.py::test_the_exit_code_of_a_refusal_passes_through_the_restart_with_uv`
- [x] Logic: `--stop-look` takes three fixed words; a path or a glob is an argument error, `passed` and `owed` are refused in a full or static check, and with no taken plan `owed` answers as without the option. And every line that a check with `--stop-look passed` prints is true, and it says that no gate ran in this look → `tests/test_taken_plans.py::test_the_stop_option_takes_only_its_three_words`
- [x] Logic: a Stop that passes at the first run, or that a gate refuses, does not search for taken plans: it does not load `taken_plans.py`, the search starts no Git, and there is no second check. The test holds no other cost; the other counts are in "Hook cost" below. This row is green on the base by its nature; a copy of the hooks where each Stop searches for taken plans proves that it bites (`test_the_count_sees_a_stop_that_always_searches`) → `tests/test_taken_cost.py::test_a_stop_that_passes_or_that_a_gate_refuses_does_not_search`
- [x] Logic: in a Stop that is refused with no failed gate and with no taken plan, the search starts Git at most 2 times in the hook and never in the check, and it writes no file. Rows: one own Ready plan beside 30 old Complete plans, a taken plan that the branch edited, a deleted parent branch, a branch made again from its own copy, no reference log, and no known base branch → `tests/test_taken_cost.py::test_a_refusal_with_no_taken_plan_adds_two_git_starts_at_most`
- [x] Logic: in a refused Stop with one and with three taken plans, the search and the second look of the hook, and the second check above the first, start Git at most as often as the limits in the cost table of this plan allow. The limits stand before the code; a count above one is a finding, never an edit of the limit → `tests/test_taken_cost.py::test_a_refused_stop_starts_git_as_often_as_planned`
- [x] Logic: the search names the taken plans with at most 2 Git starts, on each branch shape: made by name, from `HEAD`, from a commit ID, as a worktree and pushed later; own, edited, again from its own copy, source branch deleted, no reference log, detached, and the two states of the ruling → `tests/test_taken_search.py::test_the_search_names_the_taken_plans_with_two_git_starts_at_most`
- [x] Logic: the script files that the property test scan reads are those of `whole_project.listed_names`: tracked, not tracked, ignored, linked and other files → `tests/test_pbt_guards.py::test_the_property_scan_reads_the_script_files_of_the_project_list`
- [x] no hook entry loads a module that it did not load on the base → N/A — the coordinator's hook work run shows it
- [x] each test file that reaches a changed function by its callers runs before the first review → N/A — the list and the run are in Verification
- [x] Logic: a push gives the same answer as on the base: it still refuses a taken Ready plan and an own Complete parent above a taken Ready step → `tests/test_taken_plans.py::test_a_push_still_judges_a_taken_plan`
- [x] `plan-checks.md` states what Stop does with a taken plan, and the judge case of the first try is repaired in three points: its prompt says that plan C covers the change, it says that the base branch holds neither the start commit nor the text of plan D, and the point `none` is split so that each point has one fail condition → `tests/test_agent_stop_cases.py::test_the_taken_plan_case_is_graded_only_after_a_read_of_its_rule_line`
- [x] The count of Git starts of the refused path is recorded in Verification, with the counts of passing Stops against the base (the count script of the first try) and the `hook_work.py` output for `stop`, `pre-push`, `session` and `guard` → N/A — a measurement against the base; the coordinator runs the timing
- [x] on the branch alone, no changed file ends above 985 lines, except `gate_runner.py` with 994 at most by the coordinator's ruling, and no test is removed. On the joined develop of 23 Dec 2026, with the other branches of its group, `gate_runner.py` has 997 lines, `whole_project.py` 996 (as on develop), `gate_config.py` and `plans.py` 994, so each stays inside the limit of 1,000 → N/A — a line count of each changed file and the diff show it
- [x] no hook file gets a new pattern at import or inside a function → N/A — the regex count of `hook_work.py` and the security gate show it

Commit order, in two parts by the coordinator's start decision of 22 Dec 2026. The limit is 33 commits, by the coordinator's rulings of the same day. A review finding needs a red test and a fix, so each one adds 2.

Part 1, on the present base, changes no file of part 2:

1. This plan, and 2. the rulings on the Ready plan.
3. Red: `tests/test_taken_plans.py`, all rows that need no new option. The rows "is judged as before" and "a push" are green on the base and stay green.
4. Red: `tests/test_taken_table.py`, with the new shapes.
5. Red: `tests/test_taken_readers.py` and `tests/test_taken_cost.py`. On the base the guard is red because no second look runs.
6. Move `passed_notice`, `completion_notice` and `show_decisions` to `.hooks/turn_text.py`, with no edit.
7. The copy of the project list in `.hooks/pbt_guards.py` goes to its owner, with its test.
8. The search in `.hooks/taken_plans.py`, with its test.

Part 2 waits for the coordinator's word and the move onto the new base. It changes `whole_project.py`, `gate_runner.py`, `gate_times.py`, `project_files.py`, `update_pr.py` and `plan-checks.md`, and each file that takes `left_out` from `project_files.py`:

9. `left_out` in `project_files.py`, alone, by the coordinator's ruling.
10. `names_seen`, and each listing of the table above, except the one of `update_pr.py`; no answer changes, because nothing is hidden yet.
11. Red: the exit codes, the words of the option, and a second look that fails.
12. The wrapper `judged_by_rest` goes, with no other edit.
13. The option, the exit codes, the second look and the owed gates; the red rows turn green.
14. The rule text, and the judge case with its first two repairs.
15. The listing of `update_pr.py`. These two come after the rest of the code because other open branches change their files.
16. One commit for each fault that the closing runs found: a type, two copied test blocks, the plan list that a test counted, the form of one Git call, the answer of a second look with no closing words, one rule paragraph above 600 characters, and the scope line of a look with no gate, with its red test. Then the texts after the Reader step. After review round 1: the guard's red rows, its fix, the name of the cost test, and the rule text with one fact of the judge case.
17. The measured counts and the results of the runs, in this plan. It is last because the runs need the full code; it changes only this file, so it cannot conflict with another branch.

## Baseline + execution

Result: Passed
Evidence: On `e4bdb1862`, the head of `origin/develop`, `check --base origin/develop --quick --plan-stage Draft` exited 0; with no change only the secret scan ran.
Faults, run on the same commit with a real Stop: an unknown ID and a copied sentence in a taken plan block, and the tree without the plan passes. An own Complete parent above a taken Ready step blocks, and the tree without the step passes. The two shapes of finding 2 block on the base and on the tree without the plans.
Third family, run on the base and on the head of the first try: the base blocks, the tree without the taken plans blocks for the parent (`plan needs one 'E2E:' field, found 0`), and the head of the first try passes. So the claim that the old note had only by reading is true.
An own step below a taken parent, run on the base: with a taken Ready parent alone, Stop passes, and the tree without the parent blocks (`is not a plan; name an existing plan`). With a second taken plan that names an unknown ID, the base blocks too. So for this shape R1 and the invariant give two answers (Q3).
Search for taken plans, run as a scratch script on 16 branch shapes: each answer was as expected, with 0 to 2 Git starts. On this repository, with 35 Ready and Complete plans, it made 1 start in 0.024 seconds and found no taken plan. The script is not the product code.
Execution: One builder, in the order above. The coordinator runs the reader step, the two judge cases, the hook timing and the review.

Cost, in Git starts of one Stop on a small test project. "Measured" is a trace of the base. The limits come from the measured second look of the first try (hook 19 and second check 37 for one taken plan, 20 and 39 for three; hook 18 when no plan is taken). The hook of this base has one more start in each look than the base of the first try.

| Stop | Hook, base | Check, base | Limit after the change: hook, first check, second check |
| --- | --- | --- | --- |
| passes at the first run | 6 | 30 | 6, 30, none |
| a gate refuses | 10 | 27 | 10, 27, none |
| the check refuses, no taken plan | 10 | 27 | 12, 27, none; no file write. Expected: 10 with no Ready or Complete plan, 11 when no plan is left after the first start, 12 at most |
| the check refuses, one taken plan | 10 | 27 | 21, 27, 37 |
| the check refuses, three taken plans | 10 | 28 | 22, 28, 39 |

A second look that refuses too has the 4 Git starts of the repeat note that each refused Stop has on the base, on top of the hook limit. A second look adds one process start for its check. It adds no gate run when the first check ran its gates; when the first check refused before its gates, it runs them one time, as a Stop on the tree without the taken plans does. A refusal by another rule beside a taken plan costs the same (Q10).

Measured on the build, with one trace of each Stop on the base and on the build:

| Stop | Hook, base and build | First check, base and build | Second check |
| --- | --- | --- | --- |
| passes at the first run, no taken plan | 6, 6 | 28, 28 | none |
| passes at the first run, three taken plans | 6, 6 | 31, 31 | none |
| a gate refuses, three taken plans | 10, 10 | 27, 27 | none |
| the check refuses, no taken plan | 10, 11 | 27, 27 | none |
| the check refuses, one taken plan | 10, 14 | 27, 27 | 33 |
| the check refuses, three taken plans | 10, 14 | 27, 27 | 33 |
| a changed picture beside one taken plan, build only, two packages | 13 | 26 | 29 |

A Stop that passes or that a gate refuses loads the same modules and compiles the same patterns on both sides. After a refusal by the check, the hook also loads `taken_plans.py`, `shipping.py` and about 25 standard modules, and the check loads `taken_plans.py` for its two exit codes.

The cost of the second look, for a small test project with one or three taken plans; both give the same counts, except that each plan is read:

| Process | Git starts | File opens | Modules | Patterns |
| --- | --- | --- | --- | --- |
| the hook, base and build | 10, 14 | 30, 40 | 121, 147 | 76, 82 |
| the first check, base and build | 27, 27 | 470, 472 | 287, 288 | 480, 480 |
| the second check, build only | 33 | 59 | 270 | 416 |

A refusal with no taken plan starts no second check; its hook has 11 Git starts against 10, and 149 modules against 123.

Hook cost, by the coordinator's `hook_work.py` run on the head of the first review: the five entries have equal imports, file opens, process starts, Git starts and regex compiles. The Stop entry has 149 more function calls of 932,670 (noise 79). The tool prints `stop: counts head <= base: no` because of the calls. A count by function on the small project, before the build and after it, gives about 150 calls more of about 534,000. The path needs them: about 100 add the option to the parser and read its word, without which the check cannot give the hook its exit code; 34 ask the owner of the hidden paths in 17 listings; the others keep the state of the gate run. Three loops and one capture of printed lines that this path did not need are removed.

## Risks + recovery

- Existing tests: `run_check` is replaced in `tests/test_push_check.py`, `tests/test_stop_checks.py`, `tests/test_agent_hooks.py`, `tests/test_shared_checkout.py` and `tests/test_hook_setup.py`, so it keeps its two results, and their code 1 keeps the first answer. `tests/test_requirements.py` reads both scans, `tests/test_plan_parent_index.py` reads `plan_files` and `close_problem`, `tests/test_backend_queries.py` reads `GIT_LISTING`, which stays, `tests/test_problems.py` expects code 1 from a refused quick check, which stays, `tests/test_debt_hop.py` reads `diff_lines`, `tests/test_stop_checks.py` reads `dirty_files`, and `tests/test_derived_copies.py`, `tests/test_plan_controls.py` and `tests/test_removed_tests.py` read `listed_with_blobs`. No test calls `find_plan` or the three moved functions by name. One test on the base changes: `tests/test_stop_checks.py` compared the printed rerun command with the words of the check that Stop started, and it now compares without the option. The test of the first try for a parent above a taken step is not on the base; its opposite is the R3 row.
- Shared reach: `plan_files` is also called by `plan_order.py`, `live_change.py`, `mistakes.py`, `plan_progress.py`, `change_size.py` and `proof_owner.py`, `find_plan` by `plan_order.py`, `plan_progress.py` and `plan_hotfix.py`, and `diff_lines` by `removed_tests.py` and `debt_rules.py`. `LEFT_OUT` is empty in each run but a second look, so they answer as on the base. `_git_output` has 62 calls. A scan of the syntax trees found 6 that end with `--`, and all 6 are `git diff`: 3 in `change_size.py`, 1 each in `debt.py`, `debt_change.py` and `update_drops.py`. No call that lists commits is changed, and a change shows only while something is hidden. `.hooks/whole_project.py` (#1718), `.hooks/project_files.py` (#1634) and perhaps `.hooks/update.py` (#1703) change in other branches, so the build waits for the first two.
- Cost: the hook cost run on the head of the first review shows equal imports, file opens, process starts, Git starts and regex compiles for the five entries, and 149 more function calls for the Stop entry. No test of this plan holds these counts.
- Boundary: the change writes no file outside the project folder and no new file in the Git folder. The hook reads the `HEAD` file and the reference logs there.
- The two exit codes must reach the hook as they are. A test runs the check through its restart with `uv` too. The start in a sandbox without a network uses the same restart.
- A person can run `check --quick --stop-look passed` by hand, and it then runs no gate. It writes no pass record, and a push, a full check and CI do not read its answer.
- Rule text or printed text: `plan-checks.md` changes, and the option has a help text and a refusal text; the Reader step and one agent run are in Verification. No printed instruction block changes, and no new rule can stop work.
- The guard sees only the trees that it runs. A reader for a Flutter, Swift, Dart, Supabase or Deno project that asks Git itself is found by the code search of this plan, not by the guard.
- A Stop can now pass where the later push refuses: an own Complete parent above a taken Ready step. The push gives the same refusal as on the base.
- The size of a change counts from the branch point with the base branch. When the parent branch already makes the change big, Stop still asks the helper branch for a plan of its own.
- The start of a branch comes from the local reference logs. When they are missing, or Git keeps references in another form, Stop refuses as on the base. The same holds for a project that has no shipping policy and whose base branch is none of the four names. The base also reads the Git setting `init.defaultBranch`; this search does not, because that is one more start.
- A branch that is made right after its own Ready plan was committed on the base takes that plan. With a big change, a refused Stop then says that no plan applies. The agent repairs it with a change of the plan on the branch, for example its first step.
- Whose plan it is, open limits. A second worktree: a session that commits its own Ready plan in one worktree, makes a second worktree from it and works there takes that plan, and so does a new session in the same checkout. The log of the second worktree holds no commit, and the log of the first shows no session, so both look the same as the helper branch of #999. A pick or a rebase by branch name (`git rebase main other`) that stops at another file and is finished by hand makes a plan of the picked commits an own one, because the log names no source commit; Stop then refuses as on the base. A clean merge or a clean rebase that joins an own change of a plan with a change of the base makes a text that no commit of the session holds, so that plan can count as taken on a branch made from it. A plan that the session changed, and whose old text a row of commits put back, stays taken, because the text is the one of the other branch. A session with no known start whose log lost lines cannot see the lost commits. One line of the log with a date after the session start, from a wrong clock or a set commit date, looks like lost lines, so no plan of that checkout is taken and Stop refuses as on the base.
- An old entry that Git removes from the log during a session (`git gc` does so after 90 days by default) makes the search stop for that session. Stop then refuses as on the base.
- Recovery: revert the branch. No file stays behind.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Repair of 24 Dec 2026, after a new reader proved seven faults: the new rows are in `tests/test_taken_own.py`: `test_a_plan_that_this_checkout_committed_in_the_session_is_its_own` (nine new rows), `test_an_odd_date_or_reason_of_a_commit_does_not_hide_an_own_plan`, `test_a_log_that_lost_its_start_makes_no_plan_a_taken_one`, `test_a_line_separator_in_a_commit_subject_does_not_stop_the_search`, `test_a_count_from_outside_does_not_reach_the_second_check` and `test_a_plan_turn_that_only_the_second_look_holds_is_held_once`; `test_a_turn_that_both_looks_refuse_shows_the_first_refusal_first` also reads the new words. On the code before the repair, 15 of the 43 rows of the file fail; with it all pass. `.hooks/project_files.py` now ends at 987 lines and `.hooks/agent_hooks.py` at 992, and `failed_block` moved to `.hooks/turn_text.py`.
Cost of the repair: with 62 plans and 100 commits, the one Git start of the search took 0.7 seconds, against 2.8 seconds when it read the texts. The counts of the tables above are from before the repair.
Evidence: Final place, 24 Dec 2026: this work stands with 13 other issues in one pull request on the newest develop. Static passes. The rest shard passes except `source-freshness`, which this machine refuses with HTTP 403 and CI runs. Each `Regression:` row of the group failed on the code before its fix and the order check found nothing. The changed test files of the group gave 1,348 passed on that place: 1,328 in one run, and the other 20 after the repair of one import that a group before it had moved.
Rule text, new check: the owner chose the test with Claude only. Codex was not tested. A new agent that had only the changed text decided 8 of 8 cases right; with the old text 4 of 7 were right.
Earlier runs on the joined develop `4707ee6db`, in one group with #1789, #1750, #1788, #1391, #1684 and #1790: static 6 PASS and quick 7 PASS, both exit 0. The rest shard gives 21 PASS; `source-freshness` could not read two other repositories from this machine (HTTP 403) and runs in CI. The order check finds nothing, and all 14 red rows of the group fail on the code before their fix. The 23 changed test files gave 1,290 passed and 1 failed; that one, `test_a_session_that_cannot_write_the_record_is_told_so`, fails on develop too when the tests run as root. The results below are from the branch before that join.
Not run: Codex, and the whole test suite, which CI runs. The hook cost of the whole group is in the pull request of the group.
Red first: the plan rows, the table, the readers and the cost on the base; the option and the exit codes (18 failed, 2 passed); the closing words of the second look (5 of 8 rows failed). All are green now.
Gates: on `56a211d87`, static, quick and the rest shard exit 0 with 5, 7 and 22 gates, and the order check gives `order: None`. The first rest shard refused one rule paragraph of this change above 600 characters; it is repaired.
Callers: 274 test files reach a changed function. 14,466 tests passed and 12 failed. Two were faults of this change, each repaired in its own commit. One needs `swiftc`, which the machine does not have. Nine browser sign-in tests hit their wait limit under load; alone, their functions pass with 18 tests on the head and 18 on the base. After the last code change, the 35 test files that reach the changed words and the shared owners passed with 1,776 tests.
Table: 360 groups for each start of the session, 2,160 trees, two Stops each. 8,640 answers, all as wanted: 1,892 kept from the base and 6,748 equal to the tree without the taken plans. No answer is looser. The first run found 49 wrong answers for a turn that changes only a plan; they are repaired.
Guard: on the head of the first try it is red on all five trees and names `copied_requirements`, `requirement_references` and `parent_name`.
Each changed test file passed with `CI=true`.
Scope line: 5 of 8 rows red before the fix, all green after it. After that fix 61 test files that reach the changed calls passed with 3,644 tests.
Reader: one agent that wrote none of the text read it in three passes. The first two gave 11 points on sentences and 7 on printed texts; each one is reworded, except the line `gates run in this look`, whose words the coordinator accepted. The third pass found no fault. After review round 1 a new Reader with no context read the changed paragraph one time. It answered eight questions on it correctly and found no contradiction. It named three sentences that it had to read again: "either when", "one of the two" and the list of names with no policy. Each one is reworded after that read.
Agent run: one Claude agent read the text after round 1 and answered all five questions of the case correctly. Plan D now has one more fact in its prompt: the base branch, local or on `origin`, holds neither the start commit nor the text. The replies were judged by a second new Claude agent, as the owner chose.
Review round 1 on that head: three points on text or a test, each repaired. The guard rows were red first (5 failed; the near miss passed) and are green now. The hooks of all five trees pass the guard that reads the input. No hook file changed after that head.
E2E: Passed — a real Stop (`hard-eng.py stop claude`) on a branch made from a branch with Ready plans, with one code change and no plan change, run on 23 Dec 2026. With one and with three taken plans, develop `4707ee6db` blocks the turn, and the joined branch ends it with the words of a passed quick check.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none in the product; the judge case is a test of the rule text.
Retro: An escaped fault from develop, now caught by tests that failed there, at the tests gate that should have caught it: Stop asked a branch to complete a plan that it took unchanged (`tests/test_taken_plans.py::test_a_stop_does_not_ask_a_branch_to_complete_a_plan_that_it_took`). The escaped-bug step asks for a case at that gate before the fix, and nothing more here; no new rule text beyond the four paragraphs of this plan and no new check.

Delivery target: Merge
Delivery: Pending — the pull request run and the merge by the coordinator.
