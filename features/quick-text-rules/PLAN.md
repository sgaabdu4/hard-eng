# Run the quick text rules on changed files at the Stop check

Status: Complete

## Outcome + scope

`check --quick`, which the Stop hook runs, refuses in changed files the faults that one file's text decides and that only the full check found before. Non-goals: a rule that reads other project files, a change of any rule, and a change of the full check or CI.
Journeys: N/A — Hard Eng has no app screens; the change is a rule of the check.

## Sources + coverage

Sources: N/A — the request of this session is the only source; `AGENTS.md` is the project rule file.
Deliverables: None

## Repository context

Owners: `.hooks/changed_scans.py` holds what the quick check scans in changed sources; `validate_suppressions` in `.hooks/comments.py` holds the added and removed lines; `.hooks/whole_project.py` and `.hooks/real_clock.py` hold the rules.
Same cause: N/A — a new behaviour: the quick check never held these rules. The rules of `whole_kinds` that read other project files stay in the full check, and comment blocks already ran in the quick check.
Single source: each rule keeps one function. `pipeline_kinds` and `ai_retry_kinds` move out of longer functions so both checks call them.

## Decisions + authorization

Blockers: None
Authority: Autonomous — "push the branch and open a PR to `main` as a hotfix" and "Do NOT merge" (the task of this session).

- Decision: a normal plan, not a `Hotfix:` plan: the tests alone pass the 200 line limit of a hotfix plan. The branch and the target stay as the request says.
- Decision: a file is scanned when it holds an added or removed line, so a deleted file and a rename with no changed line are not scanned.
- Decision: a changed Python file brings its folders' `conftest.py` files, so a shared fake clock counts as in the full check.
- Decision: recorded debt is read with the same function as the full check. The quick check does not report fixed record lines.
- Decision: the freshness gate found a newer `types-pyyaml` release on the unchanged base. Its bump is a commit of its own in this PR, because this task opens one PR and merges none.
- Decision: Git is asked about generated files only after a hit, so a clean Stop check starts no more Git processes than before.
- Decision: the constraint-phrase rule joins too: it needs one file's text and its added lines.

## Acceptance + steps

- [x] Logic: a changed file with a fixed wait, a real clock read, a positional selector, a marker, a constraint phrase, a journey backend write, a stacked retry or a secret upload is refused, and the full check refuses the same lines → `tests/test_quick_text_rules.py::test_the_quick_check_refuses_a_changed_file_that_the_full_check_refuses`
- [x] Logic: a mise token that leaves its command is refused → `tests/test_quick_text_rules.py::test_the_quick_check_names_a_mise_token_that_leaves_its_command`
- [x] Logic: a fault committed since the base is refused → `tests/test_quick_text_rules.py::test_a_committed_fault_since_the_base_is_refused`
- [x] Logic: a fault in an unchanged, deleted or only renamed file passes → `tests/test_quick_text_rules.py::test_a_fault_in_an_unchanged_deleted_or_only_renamed_file_passes`
- [x] Logic: a poll loop, a fake clock and a shared fake clock pass → `tests/test_quick_text_rules.py::test_a_poll_loop_and_a_fake_clock_pass`
- [x] Logic: a generated file passes → `tests/test_quick_text_rules.py::test_a_generated_file_passes`
- [x] Logic: a recorded old finding passes and a new line with the same fault fails → `tests/test_quick_text_rules.py::test_a_recorded_old_finding_passes_and_a_new_line_with_it_does_not`
- [x] The files of the change are `.hooks/changed_scans.py`, `.hooks/comments.py`, `.hooks/whole_project.py`, `tests/test_quick_text_rules.py`, `.agents/skills/he/references/requirements.md`, `README.md`, `pyproject.toml` and `uv.lock` → N/A — the diff shows it

## Baseline + execution

Result: Passed
Evidence: On `0ca6c4a03`, the new tests failed on 12 of 14 cases before the change; the two cases that must pass did.
Execution: One builder. Order: the failing tests, the change, the related tests, the full check.

## Risks + recovery

- Limit: a change of a `conftest.py` can uncover a clock read in an unchanged test; only the full check finds it.
- Limit: the comment block rule of the quick check still refuses a recorded old block in a changed file, as before this change.
- Cost: about 0.01 s of processor time with 1 and with 200 changed files that hold no fault.
- Recovery: revert the change commit.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: `tests/test_quick_text_rules.py`, `tests/test_gate_speed.py` and `tests/test_backend_queries.py`: 85 passed. `check --full` on this Mac before the last fix: each gate passed but `tests`, which stopped at its time limit, and `security`, where Semgrep printed no summary; CI runs both. The first CI run failed on the Git process count of the Stop check, which the last fix repairs.
E2E: Passed — the quick check on a made-up project, in `tests/test_quick_text_rules.py`.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.
Retro: A rule added to the full check had no path to the quick check → the new tests hold both checks to the same lines. The first version started two more Git processes → the existing test `test_stop_after_a_source_edit_starts_few_git_processes` found it in CI; Git is now asked only after a hit.

Delivery target: PR
Delivery: Pending — the checks of the pull request.
