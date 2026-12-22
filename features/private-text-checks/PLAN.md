# Backlog batch 94: private paths and IDs in tracked text (#1618, #1399)

Status: Ready

## Outcome + scope

An added line that holds a private path or ID is refused at the first check that reads it: home paths in Markdown documents and commit messages, the Windows home form, and in plans temp-folder paths, agent task, thread or session IDs and commit IDs that a rebase replaced. Non-goals: judging code files, judging old lines, a new setting, and any new Git call on a hook path that the fix does not need.
Journeys: N/A — no person uses a screen or a message here; agents run a command.

## Sources + coverage

Sources: the coordinator's builder request for batch 94 of 23 Dec 2026, which holds the shared builder rules, the design rulings, the batch note and the two issue texts with their comments, read in full
Reviewer: N/A — not run: the coordinator's builder rules say "Start no subagent", so no second reader read the sources and this plan; the coordinator's own review owns that read.
Deliverables: None

- #1618, "a changed tracked file that holds a home-folder path", for tracked files that are not plans: In scope — an added line of a Markdown document that holds a home-folder path is refused with the file and the line
- #1618, the same for code and other files that are not Markdown documents: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: code can need such a path
- #1618, "Test files that need such a path as input use a made-up name that the check lists as allowed": In scope — a placeholder account name passes in a Markdown document and in a commit message
- #1618 suggestion 2, "The same check for a commit message": In scope — a commit message of the branch that holds a home-folder path is refused where the check already reads it
- #1618 suggestion 2, a commit message in a project that keeps Claude attribution on, where no check reads it: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: no new Git call on a hook path
- #1618, "the Windows home form": In scope — the Windows home form is refused in a plan, a Markdown document and a PR body
- #1618 suggestion 3, "Remove the 5 lines from the 3 old plans": In scope — The lines are gone since #1625
- #1618 batch note, "count on real projects first": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: installed private projects are not in this checkout, so that count is owed
- #1399, "temp folder paths": In scope — an added plan line that holds a temp-folder path is refused
- #1399, "agent task or thread IDs": In scope — an added plan line that holds an agent task, thread or session ID in a fixed form is refused
- #1399, "commit IDs that are not reachable from HEAD or the base": In scope — an added plan line that names a commit that HEAD and the base do not reach is refused, with one Git call
- #1399 suggestion, "pr-text refuse" for temp paths, IDs and commit IDs: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: these three are judged in tracked plans; home paths in a PR body are refused since #1664

## Repository context

Owners: `.hooks/secret_text.py` (what published text must not hold); `.hooks/source_scan.py` (the home roots that start a scan); `.hooks/comments.py` (`validate_suppressions`, the added lines); `.hooks/commit_attribution.py` (the one read of the branch's commit messages)
Same cause: #1664 added the home-path refusal for plans and PR bodies and helped; it left other documents, commit messages and the Windows form. Searched `.hooks/` for `/home/`, `/Users/` and `home_paths`: `.hooks/nightly_e2e.py` has its own pattern that redacts run output and refuses nothing, so it stays.
Single source: the home-path pattern has one owner, `home_paths`; the roots have one owner, `HOME_ROOTS`. The new patterns live beside them.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026, through the coordinator's builder rules; they authorize local commits and checks on this branch. The coordinator owns review, push and delivery.
Decision: only added lines are judged, so an old line never stops anyone.
Decision: a Markdown document is a `.md`, `.markdown` or `.mdx` file that is not a plan and not under `.hooks/`, `.agents/` or `.claude/`, which an installed project does not own.
Decision: the placeholder account names are `user`, `username`, `you`, `yourname` and `name`; a name in angle brackets passed before and still does. Plans and PR bodies refuse the placeholder names as before, so no check becomes weaker.
Decision: a temp path starts at the file-system root with `/tmp/` or `/var/folders/`, with or without `/private`, and names something below it.
Decision: an ID has a fixed form: a Claude session ID, a Codex task ID, or a UUID next after the word task, thread or session, alone or with `id`.
Decision: a commit ID is a lower-case hex word of 7 to 40 characters with no letter, digit, `_` or `-` beside it. Git judges all words of one check in one `rev-list` call, which runs only when a plan adds such a word. A word that Git cannot resolve to a commit passes. The base is the base of the check and the release references.
Decision: a commit message is judged in `validate_attribution`, which reads the messages only when the project turns Claude attribution off; setup writes that setting.

### Closed table

One added line. "Name" is a made-up or real account name; "placeholder" is one of the five names.

| Where | Home path, name | Home path, placeholder | Temp path | Agent ID | Commit ID that HEAD and base lack |
| --- | --- | --- | --- | --- | --- |
| Plan | refused | refused | refused | refused | refused |
| Markdown document | refused | passes | passes | passes | passes |
| Other file, or under `.hooks/`, `.agents/`, `.claude/` | passes | passes | passes | passes | passes |
| Commit message, attribution off | refused | passes | passes | passes | passes |
| Commit message, attribution on | passes | passes | passes | passes | passes |
| PR body | refused | refused | passes | passes | passes |

The home path columns hold for `/home/`, `/Users/` and the Windows drive form.

### Count for the new rules

At the branch point, in this repository and its two skill submodules: Markdown documents hold 0 home paths; 49 tracked plans hold 0 temp paths, 0 agent IDs and 0 replaced commit IDs (251 hex words); no commit message of the history holds a home path. The added plan lines of the whole history hold 108 different lines with a temp path, 1 with the Windows form and 0 agent IDs. A count on installed private projects is owed.

## Acceptance + steps

- [ ] Regression: published text could hold a private path or ID and each check passed → `tests/test_private_text.py::test_a_home_path_in_a_markdown_document_is_refused`; fixed files `.hooks/secret_text.py`, `.hooks/source_scan.py`, `.hooks/comments.py` and `.hooks/commit_attribution.py`
- [ ] Logic: an added line of a Markdown document that holds a home-folder path is refused with the file and the line → `tests/test_private_text.py::test_a_home_path_in_a_markdown_document_is_refused`
- [ ] Logic: a placeholder account name passes in a Markdown document and in a commit message → `tests/test_private_text.py::test_a_placeholder_account_passes_in_a_document` and `tests/test_private_text.py::test_a_home_path_in_a_commit_message_is_refused`
- [ ] Logic: an old line, a code file and an installed folder are not judged → `tests/test_private_text.py::test_only_added_lines_of_the_projects_own_documents_are_judged`
- [ ] Logic: the Windows home form is refused in a plan, a Markdown document and a PR body → `tests/test_private_text.py::test_the_windows_home_form_is_refused`
- [ ] Logic: a commit message of the branch that holds a home-folder path is refused where the check already reads it → `tests/test_private_text.py::test_a_home_path_in_a_commit_message_is_refused`
- [ ] The lines are gone since #1625 → N/A — `git grep` of the tracked files finds none
- [ ] Logic: an added plan line that holds a temp-folder path is refused → `tests/test_private_text.py::test_a_temp_folder_path_in_a_plan_is_refused`
- [ ] Logic: an added plan line that holds an agent task, thread or session ID in a fixed form is refused → `tests/test_private_text.py::test_an_agent_id_in_a_plan_is_refused`
- [ ] Logic: an added plan line that names a commit that HEAD and the base do not reach is refused, with one Git call → `tests/test_private_text.py::test_a_replaced_commit_id_in_a_plan_is_refused`

## Baseline + execution

Result: Passed
Evidence: On the branch point, `check --base trial-join --static` exits 0 (no changed package). `tests/test_key_literals.py`, `tests/test_pr_text_local.py` and `tests/test_agent_hooks.py` give 158 passed and 1 failed: `test_a_guarded_retry_starts_no_smudge_filter_program` fails on unchanged code on this machine.
Execution: One builder. Order: this plan, the red tests, the fixes, the record of the results. The coordinator runs the review.

## Risks + recovery

- Risk: a new refusal stops a true document. A web route that starts with the home root, after a space or a quote in a Markdown document, reads as a home path, and so does the account of a CI machine. The way past is a relative path, `~/…` or a placeholder name.
- Limit: a plan that describes a fixed temp file by its full path is refused; `$TMPDIR/…` passes.
- Limit: an ID in another form passes, such as a short agent ID or a UUID before the word.
- Limit: a commit of a branch that is not merged, named on purpose in a plan, is refused. A clone that lacks the replaced commit, such as a CI clone, passes it.
- Limit: a commit message is not judged in a project that keeps Claude attribution on.
- Cost: a change that adds no plan line and no home root does one more text search of the diff for the Windows root. No import, file read or process start is added there.
- Recovery: revert the fix commits; no stored state stays behind.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending
E2E: N/A — no user journey changes; the focused tests run the real check functions on real Git repositories.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call is added.

Delivery target: Merge
Delivery: Pending — required remote proof.
