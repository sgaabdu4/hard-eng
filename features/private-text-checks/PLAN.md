# Backlog batch 94: private paths and IDs in tracked text (#1618, #1399)

Status: Complete

## Outcome + scope

An added line that holds a private path or ID is refused at the first check that reads it: home paths, the Windows form too, in Markdown documents and commit messages; in plans also temp-folder paths, agent task, thread or session IDs and commit IDs that a rebase replaced. A PR body is refused for home paths, temp-folder paths and agent IDs. Non-goals: judging code files, judging old lines, a new setting, and any new Git call on a hook path that the fix does not need.
Journeys: N/A — no person uses a screen or a message here; agents run a command.

## Sources + coverage

Sources: Issue #1618 with its two comments, read in full; Issue #1399 with its comment, read in full; the coordinator's shared builder rules, 23 Dec 2026, read in full; the batch note for batch 94, read in full; the coordinator's rulings after the second reader, 23 Dec 2026, read in full; the findings of an independent review of the built branch, 24 Dec 2026, read in full; the coordinator's task for a fresh reader, 24 Dec 2026, read in full
Reviewer: A second reader and a text reader read the sources, this plan and the built branch, and the coordinator ruled on their points. Found and repaired: the commit rule could start `git config` as a second call; the rule table and the decision disagreed about the release branch; nothing said or tested what happens when the base is unknown; a missing commit in a partial clone could start a fetch; `pr-text` passed temp paths and agent IDs; `/var/tmp/` was no temp folder; one table row said two things about a plan; the table had no column for a name in angle brackets and no exact ID and Windows forms; the rows left out the Windows form in commit messages, the installed folders and the history that keeps the old lines; the placeholder names had no recorded ruling; the issues were not sources of their own. Left open by ruling: commit IDs in a PR body, and Markdown under the installed folders. After the second repair round, one fresh reader, who did not build the branch, probed the real functions on the base and on the branch, then repaired what it found itself, so nobody else has read that last repair. It found: a real home path passed as a link target or after a variable; a home path moved into a plan passed, which the base refuses; system accounts, HTTP routes, link attributes and address fragments were refused; a temp path after `$(…)` or `%…%` was refused; and the commit refusal spoke of every branch where it knows only this clone.
Deliverables: None

Second repair round, 24 Dec 2026, from an independent review of the built branch:

- Review 1, an old published commit message with a home path: In scope — a commit message that the remote base branch or the release branch holds is not judged for home paths, and the refusal says to reword the commit
- Review 2, normal Markdown is refused: In scope — a shared account, a link target and a path glued to a variable pass in a Markdown document and a commit message, and the refusal names a form that passes
- Review 3, the pull request and the base give two answers for a commit of the branch: In scope — a plan commit that only the branch holds is refused, and a push to the base or release branch in CI does not judge the rule
- Review 4, a commit that a release tag or main holds: In scope — it passes, with one Git call
- Review 5, the drive mount forms: In scope — `/mnt/c/Users/<name>` and `/c/Users/<name>` are refused like the Windows form
- Review 6, a moved old line: In scope — a line that the same change removes in one place and adds in another passes
- Review 7, a temp path after a variable: In scope — a temp path after `${…}` or `{…}` passes; a path after `$HOME` passed already, which a test shows
- Review 8, the placeholder in the refusal text: In scope — the text names the placeholder home path only where it passes

Fresh reader, 24 Dec 2026:

- Reader 1, "a link target … is a private path; a web route … is not": In scope — a link target, an address or a path after a variable is refused when it has the shape of a file path
- Reader 2, "what develop refuses must stay refused": In scope — a home path that a change moves into a plan is refused
- Reader 3, "False refusals that remain in normal text of installed projects": In scope — system accounts, HTTP routes, link attributes and address fragments pass in a Markdown document and a commit message, and the refusal names the form for any other web route
- Reader 4, "Every refusal text true in each case that prints it": In scope — the commit refusal speaks of the branches and tags in this clone

- #1618, "a changed tracked file that holds a home-folder path", for tracked files that are not plans: In scope — an added line of a Markdown document that holds a home-folder path is refused with the file and the line
- #1618, the same for Markdown under `.hooks/`, `.agents/` and `.claude/`: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: an installed project does not own those files, so the exclusion stays
- #1618, the same for code and other files that are not Markdown documents: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: code can need such a path
- #1618, "Test files that need such a path as input use a made-up name that the check lists as allowed": In scope — a placeholder account name passes in a Markdown document and in a commit message
- #1618 suggestion 2, "The same check for a commit message": In scope — a commit message of the branch that holds a home-folder path, the Windows form too, is refused where the check already reads it
- #1618 suggestion 2, a commit message in a project that keeps Claude attribution on, where no check reads it: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: no new Git call on a hook path
- #1618, "the Windows home form": In scope — the Windows home form is refused in a plan, a Markdown document, a commit message and a PR body
- #1618 suggestion 3, "Remove the 5 lines from the 3 old plans": In scope — The lines are gone since #1625
- #1618 suggestion 3, "The history keeps them; say so in the pull request": In scope — the PR text says that the Git history keeps the old lines
- #1618 batch note, "count on real projects first": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: installed private projects are not in this checkout; the count ran elsewhere, see Verification
- #1399, "temp folder paths": In scope — an added plan line that holds a temp-folder path is refused
- #1399, "agent task or thread IDs": In scope — an added plan line that holds an agent task, thread or session ID in a fixed form is refused
- #1399, "commit IDs that are not reachable from HEAD or the base": In scope — an added plan line that names a commit which no base branch, release branch or tag holds is refused, with one Git call
- #1399 suggestion, "pr-text refuse" for temp paths and agent IDs: In scope — a PR body line that holds a temp-folder path or an agent ID is refused, and the session link of the closing Claude Code footer passes
- #1399 suggestion, "pr-text refuse" for commit IDs: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 23 Dec 2026: a pull request can name a commit on purpose
- Coordinator ruling, unknown base: In scope — the commit rule says nothing when Git cannot resolve the base of the check or the declared shipping base
- Coordinator ruling, partial clone: In scope — a commit that a partial clone lacks starts no fetch

## Repository context

Owners: `.hooks/secret_text.py` (what published text must not hold); `.hooks/plan_private.py` (new: the plan line rules, which a PR body shares in part; loaded only when a plan adds lines or a PR body is judged, so their module-level patterns cost nothing else); `.hooks/source_scan.py` (the home roots that start a scan, and `private_body_text` for a PR body); `.hooks/comments.py` (`validate_suppressions`, the added lines); `.hooks/commit_attribution.py` (the one read of the branch's commit messages)
Same cause: #1664 added the home-path refusal for plans and PR bodies and helped; it left other documents, commit messages and the Windows form. Searched `.hooks/` for `/home/`, `/Users/` and `home_paths`: `.hooks/nightly_e2e.py` has its own pattern that redacts run output and refuses nothing, so it stays.
Single source: the home-path pattern has one owner, `home_paths`; the roots have one owner, `HOME_ROOTS`. The new patterns live beside them.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026, through the coordinator's builder rules; they authorize local commits and checks on this branch. The coordinator owns review, push and delivery.
Decision: only added lines are judged, so an old line never stops anyone. A line that the same change removes in one place and adds in another is old; each removed line covers one added line of the same text. A home path in a plan is the exception: it is refused also when the line moved, as the base does.
Decision: a Markdown document is a `.md`, `.markdown` or `.mdx` file that is not a plan and not under `.hooks/`, `.agents/` or `.claude/`, which an installed project does not own.
Decision: the placeholder account names are `user`, `username`, `you`, `yourname` and `name`. The shared account names belong to a machine image, a CI service, a container or Windows: `linuxbrew`, `node`, `runner`, `site`, `app`, `appuser`, `vscode`, `codespace`, `gitpod`, `ubuntu`, `debian`, `ec2-user`, `azureuser`, `vagrant`, `circleci`, `jenkins`, `travis`, `vsts`, `jovyan`, `runneradmin`, `Shared`, `Public`, `Default`, `Administrator`, `ContainerAdministrator`, `ContainerUser` and `All Users`. Both lists are closed. They pass in Markdown documents and commit messages, and so does an account of digits only. Plans and PR bodies refuse them as the base does; the drive forms with a shared account pass there too, because the base does not read those forms.
Decision: in a Markdown document and a commit message, a path through `/home/` or `/Users/` can be a web route. The table says when. A link is the text after `](`, `](<`, a reference definition, or `href=`, `src=`, `to=` or `action=` with a quote. An address is the fragment or a query value of an `http` address. A variable is `${…}`, `{…}`, `{{…}}`, `$(…)` or `%…%`.

| Before the path | One part after the root | `/home/`, more parts, web shape | `/home/`, more parts, file shape | `/Users/`, more parts |
| --- | --- | --- | --- | --- |
| HTTP method, such as `GET` | passes | passes | passes | passes |
| Link, address or variable | passes | passes | refused | refused |
| Anything else | refused | refused | refused | refused |

Decision: a path has the file shape when a part starts with a dot, a part is `Desktop`, `Documents`, `Downloads`, `Library`, `Movies`, `Music`, `Pictures`, `Videos`, `repos`, `src` or `workspace`, or the last part ends with a line number or with a suffix that is neither a number nor one of `html`, `htm`, `php`, `asp`, `aspx`, `jsp`, `css`, `js`, `png`, `jpg`, `jpeg`, `gif`, `svg`, `webp`, `avif`, `ico`, `mp4`, `webm`, `pdf` and `xml`.
Decision: a temp path starts at the file-system root with `/tmp/`, `/var/tmp/` or `/var/folders/`, with or without `/private` before it, and a letter, digit or `_` follows. A temp path after `}`, `)` or `%` passes.
Decision: an agent ID has one of four forms, in upper or lower case. A Claude session ID: `session_01` or `cse_01`, then 20 or more letters or digits. A Codex task ID: `task_`, one letter, `_`, then 32 hex digits. A UUID after the word task, thread or session, singular or plural, with 1 to 4 spaces or marks (`:`, `=`, `#`, a quote, `(`, `[`, `/`, `_`, `-`) between them. The same with `id` after the word.
Decision: a commit ID is a lower-case hex word of 7 to 40 characters with no letter, digit, `_` or `-` beside it. Git judges all words of one check in one `rev-list` call, which runs only when a plan adds such a word. The word passes when the base of the check, `origin/<shipping base>`, the local shipping base, `origin/<release branch>` or a tag holds the commit. The release branch is the remote's default branch, or `main` when the clone does not name one. A commit that only the task branch holds is refused, because a rebase or squash merge drops it. A word that Git cannot resolve to a commit passes. When the base of the check or `origin/<shipping base>` cannot be resolved, or the `shipping` block cannot be read, the rule says nothing. The call sets `GIT_NO_LAZY_FETCH=1`, so a missing commit starts no fetch.
Decision: a CI run of a push to the shipping base or the release branch does not judge the commit rule, so the pull request and the base give one answer.
Decision: the commit of a cited CI run (`CI <run URL> on <commit>`) is not judged here, because that cite must name a commit of the branch and has its own check. The two answers still agree: the exact form passes on the pull request, and a push to the base does not judge the rule.
Decision: the closing footer of a PR body is what `without_attribution_footer` removes, so its session link passes in `pr-text` as before. `ship` still refuses that footer where the project turns it off. A session link before the end of the body is refused.
Decision: a commit message is judged in `validate_attribution`, which reads the messages only when the project turns Claude attribution off; setup writes that setting. The home rule skips a commit that `origin/<shipping base>` or `origin/<release branch>` holds, in the same one `git log` read; the Claude attribution rule still judges the whole range.

### Closed table

One added line. One refused item refuses the line. "Name" is a made-up or real account name; "placeholder" is one of the five placeholder names; "angle" is a path whose next part is a name in angle brackets, such as `/Users/<name>/x` or `/tmp/<name>`. "Held" is a commit that the base of the check, the shipping base, the release branch or a tag holds; "own" is a commit that only the task branch or nothing holds.

| Where | Home, name | Home, placeholder | Home or temp, angle | Temp path | Agent ID | Commit ID, held | Commit ID, own |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Plan | refused | refused | passes | refused | refused | passes | refused |
| Markdown document that is no plan | refused | passes | passes | passes | passes | passes | passes |
| Markdown under `.hooks/`, `.agents/`, `.claude/` | passes | passes | passes | passes | passes | passes | passes |
| Other file | passes | passes | passes | passes | passes | passes | passes |
| Commit message, attribution off | refused | passes | passes | passes | passes | passes | passes |
| Commit message, attribution on | passes | passes | passes | passes | passes | passes | passes |
| PR body | refused | refused | passes | refused | refused, but for the closing footer | passes | passes |

A plan is each file that the plan check counts as one: `PLAN.md` at the project root or below `features/`. It is judged as a plan before any other row.

In a Markdown document and a commit message, a shared account and a web route pass too, as the decisions say. A moved line passes, but for a home path in a plan. A commit message that the shipping base or release branch holds is not judged.

The home columns hold for `/home/`, `/Users/`, the drive mount forms `/c/Users/` and `/mnt/c/Users/` (any drive letter) and the Windows form: one drive letter, `:`, one or two backslashes, `Users`, one or two backslashes, then the name. `C:/Users/` counts too, through `/Users/`.

### Count for the new rules

At the branch point, in this repository and its two skill submodules: Markdown documents hold 0 home paths; 49 tracked plans hold 0 temp paths, 0 agent IDs and 0 replaced commit IDs (251 hex words); no commit message of the history holds a home path. The added plan lines of the whole history hold 108 different lines with a temp path (none in `/var/tmp/`), 1 with the Windows form and 0 agent IDs. A count on the text of past pull requests is owed.

At the second repair round, the Markdown files of this repository (405) and of its two skill submodules (47 and 73) hold 0 home paths read as a document, before and after. The 53 plans here hold 1 line with a home path as a plan reads it, which this plan's own earlier commit of the round added and this change takes out, and the new rules find 0 temp paths, agent IDs or own commits in them after it. Before the round they found 1 temp path, the line of this plan about a path after a variable. A count on installed private projects is owed. After the fresh reader's repair the counts here are the same: 0 in documents, 0 in plans.

## Acceptance + steps

- [x] Regression: published text could hold a private path or ID and each check passed → `tests/test_private_text.py::test_a_home_path_in_a_markdown_document_is_refused`; fixed files `.hooks/secret_text.py`, `.hooks/source_scan.py`, `.hooks/comments.py` and `.hooks/commit_attribution.py`
- [x] Logic: an added line of a Markdown document that holds a home-folder path is refused with the file and the line → `tests/test_private_text.py::test_a_home_path_in_a_markdown_document_is_refused`
- [x] Logic: a placeholder account name passes in a Markdown document and in a commit message → `tests/test_private_text.py::test_a_placeholder_account_passes_in_a_document` and `tests/test_private_text.py::test_a_home_path_in_a_commit_message_is_refused`
- [x] Logic: an old line, a code file and an installed folder are not judged → `tests/test_private_text.py::test_only_added_lines_of_the_projects_own_documents_are_judged`
- [x] Logic: the Windows home form is refused in a plan, a Markdown document, a commit message and a PR body → `tests/test_private_text.py::test_the_windows_home_form_is_refused` and `tests/test_private_text.py::test_a_home_path_in_a_commit_message_is_refused`
- [x] Logic: a commit message of the branch that holds a home-folder path, the Windows form too, is refused where the check already reads it → `tests/test_private_text.py::test_a_home_path_in_a_commit_message_is_refused`
- [x] The lines are gone since #1625 → N/A — `git grep` of the tracked files finds none
- [x] the PR text says that the Git history keeps the old lines → N/A — its Limits part says it
- [x] Logic: an added plan line that holds a temp-folder path is refused → `tests/test_private_text.py::test_a_temp_folder_path_in_a_plan_is_refused`
- [x] Logic: an added plan line that holds an agent task, thread or session ID in a fixed form is refused → `tests/test_private_text.py::test_an_agent_id_in_a_plan_is_refused`
- [x] Logic: an added plan line that names a commit which no base branch, release branch or tag holds is refused, with one Git call → `tests/test_private_text.py::test_a_replaced_commit_id_in_a_plan_is_refused` and `tests/test_private_text.py::test_only_a_shipping_block_adds_a_release_branch_to_the_commit_rule`
- [x] Logic: the commit rule says nothing when Git cannot resolve the base of the check or the declared shipping base → `tests/test_private_text.py::test_the_commit_rule_says_nothing_when_a_reference_is_unknown`
- [x] Logic: a commit that a partial clone lacks starts no fetch → `tests/test_private_text.py::test_a_missing_commit_in_a_partial_clone_starts_no_fetch`
- [x] Logic: a PR body line that holds a temp-folder path or an agent ID is refused, and the session link of the closing Claude Code footer passes → `tests/test_private_text.py::test_a_temp_path_or_agent_id_in_a_pr_body_is_refused` and `tests/test_private_text.py::test_the_session_link_of_the_claude_footer_passes_in_a_pr_body`

- [x] Logic: a commit message that the remote base branch or the release branch holds is not judged for home paths, and the refusal says to reword the commit → `tests/test_private_text_ranges.py::test_a_published_commit_message_is_not_judged` and `tests/test_private_text_ranges.py::test_a_published_claude_commit_is_still_refused`
- [x] Logic: a clean commit message reads no branch name and starts no more Git processes → `tests/test_private_text_ranges.py::test_a_clean_message_reads_no_branch_name_and_starts_no_more_git`
- [x] Logic: a shared account, a link target and a path glued to a variable pass in a Markdown document and a commit message, and the refusal names a form that passes → `tests/test_private_text_ranges.py::test_normal_markdown_passes` and `tests/test_private_text_ranges.py::test_plans_and_pr_bodies_get_no_weaker`
- [x] Logic: a plan commit that only the branch holds is refused, and a push to the base or release branch in CI does not judge the rule → `tests/test_private_text_ranges.py::test_a_commit_that_only_the_branch_holds_is_refused` and `tests/test_private_text_ranges.py::test_a_push_to_the_base_or_release_branch_skips_the_commit_rule` and `tests/test_private_text_ranges.py::test_the_commit_of_a_cited_ci_run_passes`
- [x] Logic: it passes, with one Git call → `tests/test_private_text_ranges.py::test_a_commit_that_main_or_a_tag_holds_passes`
- [x] Logic: `/mnt/c/Users/<name>` and `/c/Users/<name>` are refused like the Windows form → `tests/test_private_text_ranges.py::test_the_drive_mount_forms_are_refused`
- [x] Logic: a line that the same change removes in one place and adds in another passes → `tests/test_private_text_ranges.py::test_a_moved_old_line_passes`
- [x] Logic: a temp path after `${…}` or `{…}` passes; a path after `$HOME` passed already, which a test shows → `tests/test_private_text_ranges.py::test_a_temp_path_after_a_variable_passes`
- [x] Logic: the text names the placeholder home path only where it passes → `tests/test_private_text_ranges.py::test_normal_markdown_passes` and `tests/test_private_text_ranges.py::test_plans_and_pr_bodies_get_no_weaker`
- [x] Logic: a link target, an address or a path after a variable is refused when it has the shape of a file path → `tests/test_private_text_ranges.py::test_a_private_path_in_a_link_target_is_refused`
- [x] Logic: a home path that a change moves into a plan is refused → `tests/test_private_text_ranges.py::test_a_moved_home_path_in_a_plan_is_still_refused`
- [x] Logic: system accounts, HTTP routes, link attributes and address fragments pass in a Markdown document and a commit message, and the refusal names the form for any other web route → `tests/test_private_text_ranges.py::test_a_web_route_and_a_system_account_pass_in_a_document` and `tests/test_private_text_ranges.py::test_normal_markdown_passes`
- [x] Logic: the commit refusal speaks of the branches and tags in this clone → `tests/test_private_text_ranges.py::test_a_commit_that_only_the_branch_holds_is_refused`
- [x] Logic: a temp path after `$(…)` or `%…%` passes → `tests/test_private_text_ranges.py::test_a_temp_path_after_a_command_or_windows_variable_passes`

## Baseline + execution

Result: Passed
Evidence: On the branch point, `check --base trial-join --static` exits 0 (no changed package). `tests/test_key_literals.py`, `tests/test_pr_text_local.py` and `tests/test_agent_hooks.py` give 158 passed and 1 failed: `test_a_guarded_retry_starts_no_smudge_filter_program` fails on unchanged code on this machine.
Execution: One builder. Order: this plan, the red tests, the fixes, the record of the results. The coordinator runs the review.

## Risks + recovery

- Risk: a new refusal stops a true document. A home path of a CI machine or container account that is not in the shared list reads as a real one, and so does a web route in a code span, a table cell or a code sample with no HTTP method. The way past is a relative path, `~/…`, a placeholder name, or the route with its host.
- Limit: in a Markdown document and a commit message, a real home path passes as a link target, in an address or after a variable when it is only the account folder, or when it is below `/home/` and has no file shape, such as a folder name with no dot. No text tells these from a web route. Any path after an HTTP method passes.
- Limit: a web route below `/home/` that ends in a document suffix such as `.md`, or below `/Users/<name>/`, is refused as a link target.
- Limit: a temp path as the query value of an address is refused in a plan and a PR body.
- Limit: the commit rule does not judge the commit of a CI run cite on any plan line; the cite check proves only the first cite of the E2E line.
- Limit: a line moved from a file that the check does not judge, such as code, into a document passes as old. A home path in a plan is never old.
- Limit: a local push check against the old remote tip of a task branch passes a commit that the pull request then refuses.
- Limit: a tag that was never pushed lets its commit pass locally. A clone with no name for the remote's default branch reads `main`.
- Limit: a direct local push to the base branch judges the commit rule; only a CI push run skips it.
- Limit: a plan or PR body that describes a fixed temp file by its full path is refused; `$TMPDIR/…` passes.
- Limit: an ID in another form passes, such as a short agent ID or a UUID before the word.
- Limit: a commit of a branch that is not merged, named on purpose in a plan, is refused. A clone that lacks the commit, such as a CI clone, passes it.
- Limit: a project with a `shipping` block and no `origin/<shipping base>` in its clone gets no commit refusal. A Git older than `GIT_NO_LAZY_FETCH` can still fetch in a partial clone.
- Limit: a PR body with text after the Claude Code footer is refused for the footer's session link.
- Limit: the Git history keeps the old lines with home paths.
- Limit: a commit message is not judged in a project that keeps Claude attribution on.
- Cost: a change that adds no plan line and no home root does one more text search of the diff for the Windows root and one plan-path test for each changed file. No import, file read, process start or regex compile is added there. A change that adds a plan line loads one more module.
- Cost of the later rounds: a clean change starts no new Git process and opens no new file. Only when a commit message holds a home path does the check read the published branch names and start one `rev-list`, before the refusal. Moved lines are counted only when a line is refused.
- Recovery: revert the fix commits; no stored state stays behind.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: On 23 and 24 Dec 2026, on the joined `develop`: static and quick pass. In the rest shard all gates pass but `source-freshness`, which gets HTTP 403 on this machine because it cannot read other repositories; CI runs it. `hook_work.py` on all five hook entries: no more imports, file opens, process starts or pattern compiles than the base, and the CPU time is inside the band.
Count: on 24 Dec 2026 the rules read the old text of 34 installed projects as if it were new. Home paths: 18 lines in 577 Markdown documents, all true; none in 36,981 commit messages; 303 lines in 2,400 plans, 290 true, 5 with a server or demo account and 8 with the shared Mac folder, which `develop` refuses in a plan too. Temp-folder paths: 350 plan lines, none false in the 55 that were read. Session IDs: 21 plan lines, all true. Commits that no branch or tag holds: 981 of 5,534 cited, in 322 plans, all dead links today; this part replays the rule's logic on the pull request heads. Most have the form "at commit X, N tests passed", so the refusal now shows a form that passes. The check judges added lines only, so no old line stops a project. This count ran before the fresh reader's repairs.
Second round: on 24 Dec 2026 the new tests failed on the built branch first (17 failed, 2 passed). After the change, static and quick pass, and in the rest shard all gates pass but `source-freshness` (HTTP 403 on this machine). 43 test files that call a changed function gave 2390 passed and 5 failed: four fail on the branch point too or need `swiftc`, and one found that the moved-line rule hid a line from the home-path scan, which was repaired before its test passed.
Fresh reader: on 24 Dec 2026 the new tests failed on the branch before the repair and pass after it. 55 test files that name a changed module ran in three parts: 2846 passed and 4 failed. Three of the four fail the same way on the branch point on this machine, and one needs `swiftc`. After that run one regex became a plain loop, because the security gate asked for it; the tests of this plan and of the PR text ran again after it, the other files did not. Static and quick pass; in the rest shard 21 of 22 gates pass and `source-freshness` gets HTTP 403. The reftable case was not run, because the Git here has no reftable. `hook_work.py` on that code: Stop opened 1 more file than the base and pre-push 3 more, because the check read the published branch names for each clean message. That is repaired; measured again after the repair, all five hook entries have no more imports, file opens, process starts or pattern compiles than the base, and the CPU time is inside the band. One type annotation on the refusal path came after that measurement. On the final code static and quick pass, 21 of 22 gates of the rest shard pass (`source-freshness` gets HTTP 403), and five test files of the commit, plan and PR text rules gave 363 passed and 1 failed: `test_a_guarded_retry_starts_no_smudge_filter_program`, which fails on the base too.
Earlier runs: The first round's new tests failed on the unchanged code (23 failed, 1 passed); the 12 new cases of the repair round failed before the repair. All pass now. The partial clone test uses a real partial clone and fails when the fetch switch is taken out. After the repair, the 19 test files that reach the pull request text, the plan rules or the commit message check gave 956 passed and 1 failed: `test_a_guarded_retry_starts_no_smudge_filter_program`, which fails the same way on the branch point on this machine. Before the repair, all 50 test files that call a changed function passed, but for that test and three more that also fail on the branch point: one needs `swiftc`, and the others are `test_a_git_error_in_the_ignore_lookup_fails_check_with_a_plain_message` and `test_stop_with_nothing_changed_starts_no_more_git_commands_than_before`.
E2E: N/A — no user journey changes; the focused tests run the real check functions on real Git repositories.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call is added.
Retro: The checks of published text read home-folder paths in plans and PR bodies only, so a document, a commit message, a temp path and an agent ID passed → `tests/test_private_text.py::test_a_home_path_in_a_markdown_document_is_refused`. No new rule text.

Delivery target: Merge
Delivery: Pending — the review and the pull request run.
