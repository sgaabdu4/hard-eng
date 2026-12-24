# The merge guards read a command in the way the shell runs it

Status: Complete

## Outcome + scope

The guards for `gh` and `glab` also judge each part of a shell command by what the shell gives to it. Script text that one part gives to another is judged with the part that runs it. The guard for skipped hooks does this for the script text that a shell reads from its own redirect. The old reading stays as it is and decides first; the new reading only adds refusals. Each script text is read one time. When the guards end with an error, take longer than 3.5 seconds, cannot read the call, or run on a Python that cannot load them, the hook refuses each command whose words can land a change, skip a Git hook or stop a process by name. It names the cause and the next step. Non-goals: a new option, the rule for scripts that only hold landing words as data (#1716), and text that a program makes at run time.
Journeys: N/A — an agent runs a command and reads the refusal; no person uses a screen here.

## Sources + coverage

Sources: the coordinator's message of 24 Dec 2026, 01:11 UTC, item 1, read in full; the report of the reader of the joined group, 23 Dec 2026, its section on older findings, read in full
Reviewer: A second reader read the first build of this branch and ran it against `develop`. It found commands that the first build let through and `develop` refused, false stops on ordinary commands, and missing tests. The branch was built again from that: the old reading stays as it is, and a second reading only adds to it. Each point has a row in the tests. Then a third reader ran that second build. They found an error in the new reading that ended the guard without an answer, a time that doubled with each level of nested texts, a time that grew with the square of a pipeline's length, options of a shell that were not read, and one false stop. They also found sentences in this plan that were false. The build after it repaired each point. A fourth reader ran that build on Python 3.10 to 3.13. They found that it did not load on 3.10 and 3.11, that lists inside each other around a long text took more than 5 seconds, a substitution in quotes that the script text lost, and false stops at `eval`. The first two let a command pass because the host runs a command whose hook gives no answer. The next build made a hook that fails refuse, for every cause at once, and repaired the other points. A fifth reader attacked that build with 65 spellings of harmful commands, 3,000 moved time limits and a loaded machine. No spelling got through. They found two narrow cases of time: the clock could end the answer of a failure while the hook wrote it, and many empty lines made one pattern slow. They also found that a call that is no valid JSON passed, that three refusals did not name a way on, and false sentences in this plan. The next build repaired each point. A sixth reader attacked that build with 63,000 made commands and 2,613 failed hooks. Nothing that the base refuses got through. They found that the failure answer itself failed when the guard module was not whole or `.hooks/hard-eng.py` was missing. They found that the hook never loaded the hook guard for a command in backticks or in a quoted substitution. They also found the wrong form of the answer for a call in two-byte text, and false stops in a call that is cut off. This build repairs each point.
Deliverables: None

- Coordinator, "repair both on one branch": In scope — both guards refuse each row of the table of given text
- Reader, "what `develop` refuses must stay refused": In scope — each row of the table of kept refusals stays refused in both guards
- Reader, "ordinary commands that passed must pass": In scope — near misses of that table pass in both guards
- Reader, "the hook skip guard has the same cause": In scope — a skipped hook in the script text of a shell is found
- Third reader, "an error ends the guard without an answer": In scope — an error of the new reading refuses a command only when its words hold landing code or a skipped hook
- Third reader, "nested texts double the time": In scope — nested script texts are each read one time
- Third reader, "a long pipeline is slow": In scope — the time of a long pipeline grows with its length
- Third reader, "the option that a shell takes in a group is not read": In scope — both guards refuse each row of the table of given text
- Third reader, "a list inside shell text is stopped": In scope — near misses of that table pass in both guards
- Fourth reader, "the hook crashes and the command runs": In scope — a guard that fails refuses each command with a harmful word
- Fourth reader, "nested lists take longer than 5 seconds": In scope — lists inside each other around a long text are answered in time
- Fourth reader, "a skipped hook in a quoted substitution is missed": In scope — a skipped hook in the script text of a shell is found
- Fourth reader, "any `eval` counts as running its input": In scope — near misses of that table pass in both guards
- Coordinator, 24 Dec 2026, 05:45 UTC, "refuse when a guard crashes, is too slow or runs on an old Python": In scope — a guard that fails refuses each command with a harmful word
- Fifth reader, "an alarm during the answer loses the refusal": In scope — the clock does not end the answer of a failure
- Fifth reader, "a slow pattern holds the answer": In scope — many empty lines before an eval are read in time
- Fifth reader, "a call that cannot be read passes": In scope — a call that cannot be decoded is refused by its words
- Fifth reader, "the refusal leaves the reader stuck", and the coordinator, "why it came and the next step": In scope — a refusal names the way on
- Sixth reader, "the failure answer itself fails": In scope — a guard module that is broken in any way refuses the command
- Sixth reader, "the hook does not load the hook guard for a backtick or a quoted substitution": In scope — a skipped hook in the script text of a shell is found
- Sixth reader, "two-byte text gets the wrong form of the answer": In scope — a call that cannot be read gets the answer form of its host
- Sixth reader, "a cut call of harmless work is refused": In scope — a cut call of harmless work passes
- Coordinator, "a busy laptop must not stop ordinary commands": In scope — work with no such word passes when the guards fail
- Coordinator, "neutral commit and plan text": In scope — both guards refuse each row of the table of given text

## Repository context

Owners: `.hooks/merge_guard.py` reads a command for both guards (`_BashReader`, `merge_problem`); `.hooks/gitlab_merge.py` (`glab_merge_problem`) and `.hooks/hook_skip.py` (`hook_skip_problem`) use the same reader.
New module: `.hooks/given_text.py` (what gives a part of a command its input?). No owner fits: it is read only in the fixed case, and code in the guard module would load on each `gh` command.
New module: `.hooks/guard_failure.py` (what does the hook answer when its guards fail?). No owner fits: `.hooks/command_guard.py` may be the module that does not load, and `.hooks/polling.py` is compiled on each call.
Same cause: `.hooks/pr_create_check.py` and `.hooks/live_change.py` read a command through `command_segments` or `bash_view`. They judge no text as a script, and their view of a command does not change.
Single source: `may_do_harm` in `.hooks/command_guard.py` says which words count, through the tests that decide whether a guard is loaded at all; the oldest Python stays in `.hooks/hard-eng.py`. The shell words stay in `command_guard._ShellWords`, and the text of a heredoc in `merge_guard._BashReader`; the new module adds only which part gets it. Paths searched: `.hooks`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "get all the 220+ issues done" and "giving you full autonomy right now" (the owner's message, 23 Dec 2026). Scope: local commits and checks on this branch; the coordinator owns review, push and delivery.
Decision: the new reading can only add a refusal. Each guard runs the old reading of a text first, and a text that it refuses is not read again.
Decision: an error of the new reading means that the command cannot be read. The guard then refuses it, but only when the words of the command together hold landing code or a skipped hook. The hook guard has a sentence for this, because its other sentences name a flag that it found.
Decision: the hook guard reads script texts down to 25 levels. Below that, it refuses a text only when its words can skip a hook.
Decision: `.hooks/polling.py` sets one handler for every error before it loads a guard, so no guard needs its own. An error in a guard used to count as "allowed" when it was a value error, and as no answer when it was another one; both now end in the handler. So does a call that is no valid JSON; it is judged by its text.
Decision: the first act of each handler stops the clock, so the clock cannot end an answer.
Decision: the clock starts only for a command that a landing or hook guard or the check of a pull request's text reads, or that has more than 2,000 letters, so a usual command starts no clock. It starts one time for each call. A host with no such clock keeps the limit of the host.
Decision: the words cover a landing, a skipped hook and a kill by name. Blanket staging, a comment body, a change of production data and a wait with `sleep` have no words that are rare enough, so such a command passes when the guards fail, as before.
Decision: on Python 3.9 to 3.11 the guards that load still judge. A command that needs one that does not load is refused with the version that is needed when it holds a harmful word. Other such commands pass unread there, for example a plain `gh pr create`, whose text rules need a newer Python. On a Python where no guard loads, a short list of words decides.
Decision: the same short list decides after any error while the guard module loads or judges, so a module that is empty, cut, older or badly compiled refuses too. Python gives an exit to no error handler, so `.hooks/polling.py` catches it and gives it to the same one.
Decision: a command with a word of a skipped hook and a substitution always goes to the hook guard. The check before that guard reads no substitution, and the guard judges it exactly.
Decision: a call of the tool inside a substitution or before a pipe is judged by itself. Only its output goes on as text, so its name does not count as script text there; its other words do.
Decision: a landing word in a part that gives no text to a program stays allowed, as on the base. So a search of a log, a text written to a file and a JSON reader behind `gh pr view` pass.
Decision: a script file is not read, as on the base.
Decision: this branch is not pushed before the release that carries it.

## Acceptance + steps

- [x] Regression: both guards refuse each row of the table of given text → `tests/test_merge_given_text.py::test_text_that_reaches_a_program_is_judged_with_it`. The fix changes `.hooks/merge_guard.py`, `.hooks/gitlab_merge.py`, `.hooks/given_text.py`.
- [x] Regression: a skipped hook in the script text of a shell is found → `tests/test_merge_given_text.py::test_a_skipped_hook_in_the_script_text_of_a_shell_is_found`. The fix changes `.hooks/hook_skip.py`, `.hooks/given_text.py`, `.hooks/command_guard.py`.
- [x] Regression: a guard that fails refuses each command with a harmful word → `tests/test_guard_failure.py::test_a_guard_that_fails_refuses_the_command`. The fix changes `.hooks/polling.py`, `.hooks/command_guard.py`, `.hooks/guard_failure.py`.
- [x] Regression: guards that do not load refuse the command and name the Python → `tests/test_guard_failure.py::test_guards_that_do_not_load_refuse_the_command_and_name_the_python`. The fix changes `.hooks/polling.py`, `.hooks/command_guard.py`, `.hooks/guard_failure.py`.
- [x] Regression: a slow command is refused before the host stops the hook → `tests/test_guard_failure.py::test_a_slow_command_is_refused_before_the_host_stops_the_hook`. The fix changes `.hooks/polling.py`, `.hooks/command_guard.py`, `.hooks/guard_failure.py`.
- [x] Regression: a guard module that is broken in any way refuses the command → `tests/test_guard_failure.py::test_a_guard_module_that_is_broken_in_any_way_refuses_the_command`. The fix changes `.hooks/polling.py`, `.hooks/guard_failure.py`.
- [x] Logic: a missing entry file does not end the answer → `tests/test_guard_failure.py::test_a_missing_entry_file_does_not_end_the_answer`
- [x] Logic: a call that cannot be read gets the answer form of its host → `tests/test_guard_failure.py::test_a_call_that_cannot_be_read_gets_the_answer_form_of_its_host`
- [x] Logic: a cut call of harmless work passes → `tests/test_guard_failure.py::test_a_cut_call_of_harmless_work_passes`
- [x] Logic: a shell mark in a cut call still counts → `tests/test_guard_failure.py::test_a_shell_mark_in_a_cut_call_still_counts`
- [x] Logic: each command that a guard refuses in the tables of the tests holds a word that says so → `tests/test_guard_failure.py::test_each_command_that_a_guard_refuses_holds_a_word_that_says_so`
- [x] Logic: work with no such word passes when the guards fail → `tests/test_guard_failure.py::test_work_with_no_such_word_passes_when_the_guards_fail`
- [x] Logic: a failure names its cause to each host → `tests/test_guard_failure.py::test_a_failure_names_its_cause_to_each_host`
- [x] Logic: a payload that cannot be read is judged by its text → `tests/test_guard_failure.py::test_a_payload_that_cannot_be_read_is_judged_by_its_text`
- [x] Logic: a call that cannot be decoded is refused by its words → `tests/test_guard_failure.py::test_a_call_that_cannot_be_decoded_is_refused`
- [x] Logic: a refusal names the way on → `tests/test_guard_failure.py::test_a_refusal_names_the_way_on`
- [x] Logic: a call that is cut off is refused with its own cause and blames no file → `tests/test_guard_failure.py::test_a_call_that_is_cut_off_blames_no_file`
- [x] Logic: the clock does not end the answer of a failure → `tests/test_guard_failure.py::test_the_clock_does_not_end_the_answer_of_a_failure`
- [x] Logic: the clock does not end the answer of the worktree guard → `tests/test_guard_failure.py::test_the_clock_does_not_end_the_answer_of_the_worktree_guard`
- [x] Logic: many empty lines before an eval are read in time → `tests/test_merge_given_text.py::test_many_empty_lines_before_an_eval_are_read_in_time`
- [x] Logic: the modules that answer an old Python load there → `tests/test_guard_failure.py::test_the_modules_that_answer_an_old_python_load_there`
- [x] Logic: a guard module that does not load leaves a short list of words → `tests/test_guard_failure.py::test_a_guard_module_that_does_not_load_leaves_a_short_list_of_words`
- [x] Logic: lists inside each other around a long text are answered in time → `tests/test_merge_given_text.py::test_lists_inside_each_other_around_a_long_text_are_answered_in_time`
- [x] Logic: each row of the table of kept refusals stays refused in both guards → `tests/test_merge_given_text.py::test_text_that_was_judged_before_is_still_judged`
- [x] Logic: near misses of that table pass in both guards → `tests/test_merge_given_text.py::test_text_that_no_program_runs_passes`
- [x] Logic: an empty word hides no skipped hook → `tests/test_merge_given_text.py::test_an_empty_word_hides_no_skipped_hook`
- [x] Logic: nested script texts are each read one time → `tests/test_merge_given_text.py::test_nested_script_texts_are_each_read_one_time`
- [x] Logic: a text below the depth limit is refused only when its words can skip a hook → `tests/test_merge_given_text.py::test_script_texts_below_the_depth_limit_are_refused_only_with_skip_words`
- [x] Logic: the time of a long pipeline grows with its length → `tests/test_merge_given_text.py::test_the_time_of_a_long_pipeline_grows_with_its_length`
- [x] Logic: an error of the new reading refuses a command only when its words hold landing code or a skipped hook → `tests/test_merge_given_text.py::test_an_error_of_the_reading_refuses_only_landing_code_or_a_skipped_hook`

## Baseline + execution

Result: Passed
Evidence: On `4707ee6db` the nine test files that call the changed functions pass: 1,355 tests.
Execution: One builder: this plan, the failing test, the fix. A second reader then read it, and the same builder built it again. A third reader read that build, and a builder repaired it. A fourth and a fifth reader each read the build before them, and a builder repaired what they found. A sixth reader attacked the build by running it, and a builder repaired what they found.

## Risks + recovery

- Existing tests that call the changed functions: `tests/test_merge_refusal.py`, `tests/test_merge_guard_files.py`, `tests/test_merge_landing.py`, `tests/test_gitlab_merge_guard.py`, `tests/test_hook_skip.py`, `tests/test_live_change.py`, `tests/test_pr_create_check.py`, `tests/test_production_forms.py`, `tests/test_polling.py`.
- False stop: the new reading runs only when the words of a command together hold landing code. It stops only a part that runs script text which its own redirect, a pipe or a substitution gives. A script that only names such a command as data is stopped there too, as it was before with no pipe (#1716). Such stops are new and stay: a commit in the same command line as a script that only writes landing words, a script that prints them into a file through a pipe, and a script that only reads a pull request and prints a sentence with a landing word, when another command follows it. An `eval` of a program's output in a loop that a search with landing words feeds is stopped too.
- Cost: a command loads the new module only when its words together hold landing code, or when it may skip a hook and holds a heredoc. For such a command the new reading takes about as long as the old one again on usual input. A long command with many lists inside each other counts as one that cannot be read. The old reading of a very long line of commands is still slow; after 3.5 seconds the command is now refused when its words are harmful, where the host let it run before.
- Limit: text that a program changes or builds at run time cannot be read, as on the base. The new reading adds the forms in the tables of the tests, and what else the old reading does not judge stays as on the base.
- Limit: one call into the C code of Python cannot be stopped by the clock. The times under Verification show the longest that was seen.
- Limit: a loaded machine can bring an honest landing or `gh` command to the 3.5 seconds. The refusal says that the machine is busy and to run the command again.
- Limit: when the hook has too little memory to load even the failure answer, there is no answer, as on the base.
- Limit: a project whose hook runs on Python 3.8 to 3.11, which the README does not support, now gets a refusal for commands that ran there unread, such as each `glab` command. The release note must say so.
- Cost: the hook of a usual command takes about 0.5 to 1 millisecond more, on about 25.
- Recovery: revert the fix commit; no stored state stays behind.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: 152 new tests pass. The red replay finds the five regression rows red before the fix, `bad: 0`, `order: None`. The 34 test files that name a changed module: 2,522 passed and 5 failed in one run. Two of the five fail on the base on this machine too. Three came from this build and are repaired: two tests gave the hook an input object with no bytes, and a clock of 3 seconds ended a slow read of GitHub that has its own limit, so the clock stays at 3.5. `check --static`: complexity, duplicates, declarations, dead code and security pass. The types pass for Linux and macOS. Hook work: the tool prints "counts head <= base: yes; CPU difference inside the control band: yes" for guard and guard-sibling.
Compared: 74,000 generated commands for each of the three guards and for the whole decision, on the build before the last repair and on `1e9c5b137`. No command that the base refuses passes. Each of the 272 refused commands in the tables of the guards' tests was given to the final hook with guards that raise an error, with a guard module that does not load, and on real Pythons 3.9 and 3.11, each time whole and as a call cut off by one letter: it is refused each time.
Last repair: 74,826 generated and usual commands went through the whole hook on the base, on the build before this repair and on this build. No refusal is lost, and none of 23,204 usual commands is newly refused. The 272 refused commands went to the real hook on Pythons 3.8, 3.9 and 3.11, whole, cut off, and cut off in two-byte text for Antigravity: each is refused. The four guard test files: 615 passed. The 33 test files that name a changed module ran before the last small edits: 2,752 passed and 3 failed. One of the three was the exit code of the hook and is repaired. The other two fail on the base on this machine too. The red replay finds six regression rows red, `bad: 0`, `order: None`.
Load: 15 usual commands, 12 times each, beside 12 busy loops on 4 processors: none is refused by mistake, and the slowest answer took 1.1 seconds. 120,000 empty lines before an `eval` now take 0.1 seconds.
Not run: the whole suite; the commands in a real shell. The generated commands did not run again after the last repair, which changes no reading of a command but the pattern for empty lines.
E2E: N/A — no user journey; the tests run the guards whole.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Escaped bugs on the base branch: script text was judged with the wrong part of a command → `tests/test_merge_given_text.py::test_text_that_reaches_a_program_is_judged_with_it` and `tests/test_merge_given_text.py::test_a_skipped_hook_in_the_script_text_of_a_shell_is_found`. The first build moved the old reading and so lost refusals → `tests/test_merge_given_text.py::test_text_that_was_judged_before_is_still_judged`. The second build could end with an error or take too long, and its generated commands held no empty word → `tests/test_merge_given_text.py::test_an_error_of_the_reading_refuses_only_landing_code_or_a_skipped_hook`, `tests/test_merge_given_text.py::test_an_empty_word_hides_no_skipped_hook`, `tests/test_merge_given_text.py::test_nested_script_texts_are_each_read_one_time` and `tests/test_merge_given_text.py::test_the_time_of_a_long_pipeline_grows_with_its_length`. A guard that failed or was slow let the command run, on the base too, and each repair closed only one cause → `tests/test_guard_failure.py::test_a_guard_that_fails_refuses_the_command`, `tests/test_guard_failure.py::test_guards_that_do_not_load_refuse_the_command_and_name_the_python` and `tests/test_guard_failure.py::test_a_slow_command_is_refused_before_the_host_stops_the_hook`. The answer to a failure could fail itself → `tests/test_guard_failure.py::test_a_guard_module_that_is_broken_in_any_way_refuses_the_command`. A test called the hook guard alone, so it did not see that the hook never loaded it → `tests/test_merge_given_text.py::test_a_skipped_hook_in_the_script_text_of_a_shell_is_found` now runs the whole hook.

Delivery target: Merge
Delivery: Pending — required remote proof.
