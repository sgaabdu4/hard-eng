# Batch 18. Plan sources, home folders and Stop errors

Status: Complete

## Outcome + scope

Require separate plan sources, keep home paths out of added plan lines and PR bodies, and correct Stop punctuation.
Journeys: N/A — local text checks only.

## Sources + coverage

Sources: #1580, read in full; #1618, read in full; #1399, read in full; #1376, read in full; coordinator's batch 18 brief of 21 Dec 2026 including the preparer's report, read in full; review round 1, read in full; repair brief 1, read in full; review round 2, read in full; repair brief 2, read in full; review round 3, read in full; repair brief 3, read in full.
Reviewer: The second reader found three scope conflicts, missing cases, safeguards, workflow and report details, and unsupported claims about rows, prior cleanup and authority. Narrowed scope, added proof rows and checked the existing no-row rule, Git history and AGENTS.md line 11.
Deliverables: None

- #1580, grouped references: In scope — Count the sources of one entry by what it names
- #1580, message: In scope — an entry names one source one time; give each source its own entry.
- #1580, issue forms: In scope — `#<n>`, `…/issues/<n>` and `…/pull/<n>`
- #1580, duplicates: In scope — Two or more citations in one entry are refused, also when both name the same source.
- #1580, links: In scope — Every other link (a markdown `](target)` or a bare `http(s)://` address) counts as one source.
- #1580, valid names: In scope — one source with one link passes; a source name that holds a comma passes.
- #1580, request alone: In scope — Two different issue numbers are refused
- #1580, text: In scope — the request is not the only source
- #1580, near misses: In scope — citations of at most one issue number, any number of times, and no document citation
- #1580, prior plans: In scope — run the new rule over every tracked plan under `features/`
- #1618, timing of refusal: In scope — an added line in a plan file (`plans.is_plan_path`) is refused when it holds a home-folder path.
- #1618, forms: In scope — `/home/<name>`
- #1618, other root: In scope — `/Users/<name>`
- #1618, boundary: In scope — The leading `/` must be at the start of the line or after a character that is not a letter, a digit, `_`, `.`, `~` or `-`.
- #1618, name: In scope — `<name>` starts with `[A-Za-z0-9_]` and goes on with `[A-Za-z0-9._-]`.
- #1618, allowed forms: In scope — `~/…`, `$HOME/…`, `/home/<name>/…` with a placeholder in angle brackets, folder names such as `lib/features/home/…`, and every non-plan file.
- #1618, privacy: In scope — The refusal names the file and line and never prints the path.
- #1618, repair: In scope — write the path relative to the project, or as `~/…`
- #1618, test data: In scope — build the path at run time
- #1618, verify prior cleanup only: In scope — the 5 lines from the 3 old plans
- #1618, disclosure: In scope — The history keeps them; say so in the pull request.
- #1399, home subset: In scope — home-folder path
- #1399, shared rule: In scope — the same two forms, the same allowed forms and the same helper
- #1399, line numbers: In scope — Each body line is checked, and the refusal names `PR body:<line>` without the path.
- #1399, earlier checks: In scope — Everything else in `body_problems` stays as it is.
- #1376, item 2: In scope — Make the check start fail with an error whose text ends in a full stop.
- #1376, four endings: In scope — the error text with its trailing spaces and full stops removed, then exactly one full stop, then ` Report it`
- #1376, verify inapplicability only: In scope — item 3 does not apply to `develop`
- #1376, measurement: In scope — Run the default hook work for Stop and pre-push before review.
- Brief, size: In scope — The smallest change at the owner of the fault.
- Brief, limits: In scope — No new check, no new option, no new dependency.
- Brief, hook work: In scope — No hook becomes slower.
- Brief, helper: In scope — One pattern, compiled once, in one helper.
- Brief, call sites: In scope — `.hooks/comments.py` gets only the import and one line.
- Brief, dependency: In scope — Build it after #1618.
- Brief, Stop: In scope — An edit inside one line of `.hooks/agent_hooks.py`; add no line there.
- Brief, old checks: In scope — No check becomes weaker.
- Brief, forms: In scope — give each form one test row, with one near-miss row per part of the pattern.
- Brief, words: In scope — Every line that a fix prints has a test of its words.
- Brief, privacy: In scope — Use plain made-up names.
- Brief, testing: In scope — One issue, one test commit, one fix commit.
- Brief, proof: In scope — After each fix run only its focused tests
- Brief, order: In scope — static, then quick
- Brief, performance: In scope — two forced runs each side with no cache
- Brief, plan: In scope — commit the plan alone as the first commit
- Brief, reader: In scope — Start no other subagent.
- Brief, prevention: In scope — the regression test is the prevention
- Brief, handover: In scope — Keep it current after each part.
- Brief, delivery: In scope — Do not push. Do not open a pull request.
- Brief, report: In scope — For each pick: fully or partly fixed, and one paragraph that a coordinator can post on the issue.
- #1580, zero: In scope — an entry with zero or one source
- #1580, mixed: In scope — `#12` plus `…/issues/12` in one entry
- #1580, reproduction: In scope — The comma form with `Reviewer: N/A — the issues are small.` is refused
- #1580, sweep: In scope — never to list as an exception
- #1618, mapping: In scope — The helper takes the added-lines mapping
- #1618, module: In scope — Widen its docstring to cover text that must not be published.
- Repair 1 ruling 1, boundaries: In scope — Before: start of text, white space, an opening bracket or parenthesis, or an emphasis mark. After: end of text, white space, sentence punctuation, a closing bracket or parenthesis, or an emphasis mark.
- Repair 2, entry: In scope — An entry holds at most one citation.
- Repair 2, repetition: In scope — Two or more citations in one entry are refused, also when both name the same source.
- Repair 2, words: In scope — an entry names one source one time; give each source its own entry.
- Repair 2, backticks: In scope — Remove the backtick characters from the text first.
- Repair 2, order: In scope — Read in this order, and mask what you have read before the next step:
- Repair 2, links: In scope — One link is one citation, whatever its label holds.
- Repair 2, URLs: In scope — Count starts. The run to the next white space is masked
- Repair 2, paths: In scope — each relative issue path, `/issues/N` or `/pull/N`.
- Repair 2, numbers: In scope — if it holds two such paths, each is a citation with its number
- Repair 2, request: In scope — the acceptance and coverage text may hold citations of at most one issue number, any number of times, and no document citation.
- Repair 2, document: In scope — a linked document is a source; name it on the `Sources:` line.
- Repair 2, reader: In scope — The count of sources for the second reader stays what it is today
- Repair 2, table: In scope — Generated, with the true answer planted by the generator
- Repair 2, review cases: In scope — each of the nine reviewer inputs of the two rounds
- Repair 2, sweep: In scope — The ten tracked plans of the earlier sweep pass.
- Repair 2, owner: In scope — write no second link reader.
- Repair 2, requirements: In scope — If no sentence is false, change nothing there.
- Repair 3, unreadable links: In scope — After the readable links of a text are masked, the text must hold no link mark.
- Repair 3, location: In scope — the check refuses the entry or the row by name
- Repair 3, repair: In scope — write each link on one line as `[label](target)`, with no title.
- Repair 3, plain title: In scope — a title with plain quotes on one line
- Repair 3, reader: In scope — the link parity run (328 files, 773 links, zero differences) must stay equal.
- Repair 3, table: In scope — Add the unreadable forms to the generated table as one more axis, with the oracle value "refused".
- Repair 3, issue paths: In scope — It cites an issue only when its path, after `destination_path` cut the query and the fragment, ends with `/issues/N` or `/pull/N`, or goes on with `/` and more path
- Repair 3, bare paths: In scope — A full stop followed by a letter or a digit is not an end.
- Repair 3, owner: In scope — One function owns this answer.
- Repair 3, exported files: In scope — Add the file-suffix form to the generated table.
- Repair 3, sweep: In scope — The sweep of all tracked feature plans must still pass: 11 of 11.
- Repair 1 ruling 2, cost: In scope — On a text with neither root, the cost is at most two substring tests for the whole text and nothing per line.
- Repair 1 ruling 2, first use: In scope — It is compiled on first use, so a miss compiles nothing and loads nothing.
- Repair 1 ruling 3, imports: In scope — `body_problems` on plain PR text loads the same modules as on `origin/develop`.
- #1618, new file: In scope — An untracked `features/x/PLAN.md`
- #1618, container: In scope — in a Dockerfile
- #1399, size: In scope — changes at most 3 lines of `.hooks/pr_text.py`
- #1399, scope: In scope — changes no file of #1618
- Brief, work: In scope — Added work is allowed only when it is the fix itself and runs only in the fixed case
- Brief, proof: In scope — Name the tests that prove the old stops still stop.
- Brief, length: In scope — No new module unless a file would pass 1,000 lines
- Brief, history: In scope — at most 20 commits on the branch in the first brief; the repair briefs raised the limit to 36, and the branch holds 36 with the Complete commit
- Brief, comments: In scope — No code comment unless one terse line of "why" is needed.
- Brief, deletion: In scope — Remove dead old code only in the functions you touch, and only with proof that nothing calls it.
- Brief, publication: In scope — No project, client or person name and no local path in a test, the plan, a commit message or a fixture.
- Brief, check: In scope — Run the plan check, then commit the plan alone as the first commit.
- Brief, record: In scope — write what it found on the `Reviewer:` line
- Brief, failures: In scope — a test commit that is red on the unchanged code (run it, keep the failing output in your log)
- Brief, assertions: In scope — assert on the one value
- Brief, list: In scope — never run `pytest` with no file argument
- Brief, findings: In scope — Repair every finding in its own commit
- Brief, sequence: In scope — `order: None`
- Brief, summary: In scope — The branch head and the commit count.
- Brief, issue details: In scope — the red test name with one line of its failing output, the fix commit, the files changed, the focused tests run with pass counts, and whether the fix touches a hook path.
- Brief, review: In scope — What the second reader found and what you changed for it.
- Brief, checks: In scope — The static and quick results with exit codes and log paths, and the commit order line.
- Brief, gaps: In scope — Anything you dropped, with the reason. What you did not check.
- Brief, learn: In scope — If the skill asks for more than a test, name what it asks in your report and do not build it.
- Brief, sweep result: In scope — The result of the run over every tracked plan.
- Sources named only in words (no issue number or link) in one entry: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). Coordinator ruling, 20 Dec 2026, brief and preparer's report: "Sources named only in words (no issue number or link) in one entry"
- Home-folder paths in tracked files other than plans: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). Coordinator ruling, 20 Dec 2026, brief and preparer's report: "commit messages and files that are not plans stay open as `Later` rows."
- Home-folder paths in commit messages (item 2): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). Coordinator ruling, 20 Dec 2026, brief and preparer's report: "commit messages and files that are not plans stay open as `Later` rows."
- Windows home paths: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). Coordinator ruling, 20 Dec 2026, brief and preparer's report: "C:\Users\<name>\ form"
- Temp folder paths: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). Coordinator ruling, 20 Dec 2026, brief and preparer's report: "Temp folder paths"
- Agent task or thread IDs (item 2): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). Coordinator ruling, 20 Dec 2026, brief and preparer's report: "Agent task or thread IDs (item 2)"
- Unreachable commit IDs (item 3): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). Coordinator ruling, 20 Dec 2026, brief and preparer's report: "Unreachable commit IDs (item 3)"
- Item 1, offline uv restart: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md). Coordinator ruling, 20 Dec 2026, brief and preparer's report: "item 1 stays open, item 3 does not apply to `develop`."

## Repository context

Owners: `.hooks/plan_coverage.py` counts citations and checks rows. `.hooks/rule_files.py` reads Markdown links. `.hooks/comments.py` gets added lines. `.hooks/pr_text.py` checks the body. `.hooks/agent_hooks.py` builds the Stop error.
Same cause: Searched hooks, tests and history. The reader check counts semicolon entries only. Git search found five lines in three plans before the old plan cleanup and none now. The key scan misses home paths. Only Stop adds that full stop. The snapshot has no Stop signal to drop.
Single source: Searched .hooks for each refusal. Keep source counting in plan_coverage, both path checks in secret_text and punctuation in agent_hooks. The nightly report redacts a broader set of paths, a different rule.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Coordinator's batch 18 brief under the 20 Dec backlog request. Local commits only. Coordinator owns review and delivery.

## Acceptance + steps

- [x] Regression: #1580, grouped references (issue and brief, preparer's report). Count the sources of one entry by what it names → `tests/test_plan_coverage.py::test_sources_in_one_entry`, reject grouped links or numbers, including commas and “and”. Fixed files `.hooks/plan_coverage.py`.
- [x] #1580, message (issue and brief, preparer's report). an entry names one source one time; give each source its own entry. → `tests/test_plan_coverage.py::test_sources_in_one_entry`, separate entries still need a reader.
- [x] #1580, issue forms (issue and brief, preparer's report). `#<n>`, `…/issues/<n>` and `…/pull/<n>` → `tests/test_plan_coverage.py::test_sources_in_one_entry`, count citations.
- [x] #1580, duplicates (issue and brief, preparer's report). Two or more citations in one entry are refused, also when both name the same source. → `tests/test_plan_coverage.py::test_sources_in_one_entry`, refuse a repeated issue in one entry.
- [x] #1580, links (issue and brief, preparer's report). Every other link (a markdown `](target)` or a bare `http(s)://` address) counts as one source. → `tests/test_plan_coverage.py::test_sources_in_one_entry`, reject two links.
- [x] #1580, valid names (issue and brief, preparer's report). one source with one link passes; a source name that holds a comma passes. → `tests/test_plan_coverage.py::test_sources_in_one_entry`, accept both.
- [x] #1580, request alone (issue and brief, preparer's report). Two different issue numbers are refused → `tests/test_plan_coverage.py::test_sources_in_a_request_only_plan`, refuse the claim and retain the existing no-row rule (HE-SOURCE-COVERAGE).
- [x] Regression: #1580, text (issue and brief, preparer's report). the request is not the only source → `tests/test_plan_coverage.py::test_sources_in_a_request_only_plan`, name the reason. Fixed files `.hooks/plan_coverage.py`.
- [x] #1580, near misses (issue and brief, preparer's report). citations of at most one issue number, any number of times, and no document citation → `tests/test_plan_coverage.py::test_sources_in_a_request_only_plan`, check repeated issues and documents.
- [x] #1580, prior plans (issue and brief, preparer's report). run the new rule over every tracked plan under `features/` → N/A — manual proof, compare all plans before editing the checker and repair any finding in its own commit.
- [x] #1618, timing of refusal (issue and brief, preparer's report). an added line in a plan file (`plans.is_plan_path`) is refused when it holds a home-folder path. → `tests/test_key_literals.py::test_home_folder_in_a_plan`, reject tracked edits and new plans.
- [x] #1618, forms (issue and brief, preparer's report). `/home/<name>` → `tests/test_key_literals.py::test_home_folder_in_a_plan`, reject at line start or a boundary.
- [x] #1618, other root (issue and brief, preparer's report). `/Users/<name>` → `tests/test_key_literals.py::test_home_folder_in_a_plan`, reject bare names and file URLs.
- [x] #1618, boundary (issue and brief, preparer's report). The leading `/` must be at the start of the line or after a character that is not a letter, a digit, `_`, `.`, `~` or `-`. → `tests/test_key_literals.py::test_home_folder_in_a_plan`, accept embedded folders.
- [x] #1618, name (issue and brief, preparer's report). `<name>` starts with `[A-Za-z0-9_]` and goes on with `[A-Za-z0-9._-]`. → `tests/test_key_literals.py::test_home_folder_in_a_plan`, check valid and invalid starts.
- [x] #1618, allowed forms (issue and brief, preparer's report). `~/…`, `$HOME/…`, `/home/<name>/…` with a placeholder in angle brackets, folder names such as `lib/features/home/…`, and every non-plan file. → `tests/test_key_literals.py::test_home_folder_in_a_plan`, allow each.
- [x] Regression: #1618, privacy (issue and brief, preparer's report). The refusal names the file and line and never prints the path. → `tests/test_key_literals.py::test_home_folder_in_a_plan`, give only the location and repair. Fixed files `.hooks/comments.py` and `.hooks/secret_text.py`.
- [x] #1618, repair (issue and brief, preparer's report). write the path relative to the project, or as `~/…` → `tests/test_key_literals.py::test_home_folder_in_a_plan`, both repairs pass.
- [x] #1618, test data (issue and brief, preparer's report). build the path at run time → `tests/test_key_literals.py::test_home_folder_in_a_plan`, use synthetic inputs.
- [x] #1618, verify prior cleanup only (issue and brief, preparer's report). the 5 lines from the 3 old plans → N/A — manual proof, compare tracked plans before the old plan cleanup and today.
- [x] #1618, disclosure (issue and brief, preparer's report). The history keeps them; say so in the pull request. → N/A — manual proof, coordinator carries the history warning into the pull request.
- [x] #1399, home subset (issue and brief, preparer's report). home-folder path → `tests/test_key_literals.py::test_home_folder_in_a_plan`, apply the home subset only, as in #1618.
- [x] Regression: #1399, shared rule (issue and brief, preparer's report). the same two forms, the same allowed forms and the same helper → `tests/test_pr_text_local.py::test_home_folder_in_a_pr_body`, check both roots and valid alternatives. Fixed files `.hooks/pr_text.py`.
- [x] #1399, line numbers (issue and brief, preparer's report). Each body line is checked, and the refusal names `PR body:<line>` without the path. → `tests/test_pr_text_local.py::test_home_folder_in_a_pr_body`, report the correct line with repair text.
- [x] #1399, earlier checks (issue and brief, preparer's report). Everything else in `body_problems` stays as it is. → `tests/test_pr_text_local.py::test_home_folder_in_a_pr_body`, preserve other findings.
- [x] Regression: #1376, item 2 (issue and brief, preparer's report). Make the check start fail with an error whose text ends in a full stop. → `tests/test_stop_checks.py::test_stop_error_has_one_full_stop`, block with one full stop. Fixed files `.hooks/agent_hooks.py`.
- [x] #1376, four endings (issue and brief, preparer's report). the error text with its trailing spaces and full stops removed, then exactly one full stop, then ` Report it` → `tests/test_stop_checks.py::test_stop_error_has_one_full_stop`, check no stop, one, two and a trailing space.
- [x] #1376, verify inapplicability only (issue and brief, preparer's report). item 3 does not apply to `develop` → N/A — manual proof, search hooks, tests and their history for the named signal and inspect the snapshot.
- [x] #1376, measurement (issue and brief, preparer's report). Run the default hook work for Stop and pre-push before review. → N/A — manual proof, coordinator checks hook work before review.
- [x] Brief, size (builder brief). The smallest change at the owner of the fault. → N/A — manual proof, review the diff and file lengths, keep shared files untouched.
- [x] Brief, limits (builder brief). No new check, no new option, no new dependency. → N/A — manual proof, inspect diff.
- [x] Brief, hook work (builder brief). No hook becomes slower. → N/A — manual proof, compare forced quick runs and coordinator measurements.
- [x] Brief, helper (builder brief). One pattern, compiled once, in one helper. → N/A — manual proof, inspect the shared implementation and its substring test.
- [x] Brief, call sites (builder brief). `.hooks/comments.py` gets only the import and one line. → N/A — inspect the diff. Repair 1 ruling 2 requires an exception here. Only the diff reader still has the whole tracked and untracked texts before the added lines reach the caller.
- [x] Brief, dependency (builder brief). Build it after #1618. → N/A — manual proof, check order and the three-line limit in the PR checker.
- [x] Brief, Stop (builder brief). An edit inside one line of `.hooks/agent_hooks.py`; add no line there. → N/A — manual proof, compare line counts.
- [x] Brief, old checks (builder brief). No check becomes weaker. → N/A — manual proof, run existing refusal tests, with no exemptions.
- [x] Brief, forms (builder brief). give each form one test row, with one near-miss row per part of the pattern. → N/A — manual proof, inspect cases for both roots and their boundaries.
- [x] Brief, words (builder brief). Every line that a fix prints has a test of its words. → N/A — manual proof, inspect exact refusals and test corrections.
- [x] Brief, privacy (builder brief). Use plain made-up names. → N/A — manual proof, inspect public text and test inputs.
- [x] Brief, testing (builder brief). One issue, one test commit, one fix commit. → N/A — manual proof, check history and failing output before each fix.
- [x] Brief, proof (builder brief). After each fix run only its focused tests → N/A — manual proof, find callers and keep logs.
- [x] Brief, order (builder brief). static, then quick → N/A — manual proof, check exits and commit order, leave the rest shard to the coordinator.
- [x] Brief, performance (builder brief). two forced runs each side with no cache → N/A — manual proof, report four times.
- [x] Brief, plan (builder brief). commit the plan alone as the first commit → N/A — manual proof, check Ready and history.
- [x] Brief, reader (builder brief). Start no other subagent. → N/A — manual proof, one independent source reader before code, repair its findings.
- [x] Brief, prevention (builder brief). the regression test is the prevention → N/A — manual proof, name each on Retro, no new rule text.
- [x] Brief, handover (builder brief). Keep it current after each part. → N/A — manual proof, update the private note.
- [x] Brief, delivery (builder brief). Do not push. Do not open a pull request. → N/A — manual proof, leave Ready for coordinator review without challenge.
- [x] Brief, report (builder brief). For each pick: fully or partly fixed, and one paragraph that a coordinator can post on the issue. → N/A — manual proof, give the requested evidence and exact deferred rows in the final message.

- [x] #1580, zero (brief and preparer's report). an entry with zero or one source → `tests/test_plan_coverage.py::test_sources_in_one_entry`, verify this case.
- [x] #1580, mixed (brief and preparer's report). `#12` plus `…/issues/12` in one entry → `tests/test_plan_coverage.py::test_sources_in_one_entry`, refuse both citations under repair 2.
- [x] #1580, reproduction (brief and preparer's report). The comma form with `Reviewer: N/A — the issues are small.` is refused → `tests/test_plan_coverage.py::test_sources_in_one_entry`, verify this case.
- [x] #1580, sweep (brief and preparer's report). never to list as an exception → N/A — inspect the diff, history and run logs for the handover.
- [x] #1618, mapping (brief and preparer's report). The helper takes the added-lines mapping → N/A — inspect the diff, history and run logs for the handover.
- [x] #1618, module (brief and preparer's report). Widen its docstring to cover text that must not be published. → N/A — inspect the diff, history and run logs for the handover.
- [x] Repair 1 ruling 1, boundaries. Before: start of text, white space, an opening bracket or parenthesis, or an emphasis mark. After: end of text, white space, sentence punctuation, a closing bracket or parenthesis, or an emphasis mark. → `tests/test_plan_coverage.py::test_source_pairs`, compare generated pairs in both paths. Remove backticks first.
- [x] Repair 2, entry. An entry holds at most one citation. → `tests/test_plan_coverage.py::test_source_pairs`, check the planted citations and refusals.
- [x] Repair 2, repetition. Two or more citations in one entry are refused, also when both name the same source. → `tests/test_plan_coverage.py::test_source_pairs`, check the planted citations and refusals.
- [x] Repair 2, words. an entry names one source one time; give each source its own entry. → `tests/test_plan_coverage.py::test_source_pairs`, check the planted citations and refusals.
- [x] Repair 2, backticks. Remove the backtick characters from the text first. → `tests/test_plan_coverage.py::test_source_pairs`, check the planted citations and refusals.
- [x] Repair 2, order. Read in this order, and mask what you have read before the next step: → `tests/test_plan_coverage.py::test_source_pairs`, check the planted citations and refusals.
- [x] Repair 2, links. One link is one citation, whatever its label holds. → `tests/test_plan_coverage.py::test_source_pairs`, check the planted citations and refusals.
- [x] Repair 2, URLs. Count starts. The run to the next white space is masked → `tests/test_plan_coverage.py::test_source_pairs`, check the planted citations and refusals.
- [x] Repair 2, paths. each relative issue path, `/issues/N` or `/pull/N`. → `tests/test_plan_coverage.py::test_source_pairs`, check the planted citations and refusals.
- [x] Repair 2, numbers. if it holds two such paths, each is a citation with its number → `tests/test_plan_coverage.py::test_source_pairs`, check the planted citations and refusals.
- [x] Repair 2, request. the acceptance and coverage text may hold citations of at most one issue number, any number of times, and no document citation. → `tests/test_plan_coverage.py::test_source_pairs`, check the planted citations and refusals.
- [x] Repair 2, document. a linked document is a source; name it on the `Sources:` line. → `tests/test_plan_coverage.py::test_source_pairs`, check the planted citations and refusals.
- [x] Repair 2, reader. The count of sources for the second reader stays what it is today → `tests/test_plan_coverage.py::test_sources_in_one_entry`, check the planted citations and refusals.
- [x] Repair 2, table. Generated, with the true answer planted by the generator → `tests/test_plan_coverage.py::test_source_pairs`, check the planted citations and refusals.
- [x] Repair 2, review cases. each of the nine reviewer inputs of the two rounds → `tests/test_plan_coverage.py::test_review_citations`, check the planted citations and refusals.
- [x] Repair 2, sweep. The ten tracked plans of the earlier sweep pass. → N/A — inspect the shared reader, requirements and tracked plan sweep.
- [x] Repair 2, owner. write no second link reader. → N/A — inspect the shared reader, requirements and tracked plan sweep.
- [x] Repair 2, requirements. If no sentence is false, change nothing there. → N/A — inspect the shared reader, requirements and tracked plan sweep.
- [x] Repair 3, unreadable links. After the readable links of a text are masked, the text must hold no link mark. → `tests/test_plan_coverage.py::test_unreadable_links`, verify both plan checks.
- [x] Repair 3, location. the check refuses the entry or the row by name → `tests/test_plan_coverage.py::test_unreadable_links`, verify both plan checks.
- [x] Repair 3, repair. write each link on one line as `[label](target)`, with no title. → `tests/test_plan_coverage.py::test_unreadable_links`, verify both plan checks.
- [x] Repair 3, plain title. a title with plain quotes on one line → `tests/test_plan_coverage.py::test_plain_title`, verify both plan checks.
- [x] Repair 3, reader. the link parity run (328 files, 773 links, zero differences) must stay equal. → N/A — compare the shared reader and sweep every tracked feature plan.
- [x] Repair 3, table. Add the unreadable forms to the generated table as one more axis, with the oracle value "refused". → `tests/test_plan_coverage.py::test_source_pairs`, verify both plan checks.
- [x] Repair 3, issue paths. It cites an issue only when its path, after `destination_path` cut the query and the fragment, ends with `/issues/N` or `/pull/N`, or goes on with `/` and more path → `tests/test_plan_coverage.py::test_issue_path_ends`, verify both plan checks.
- [x] Repair 3, bare paths. A full stop followed by a letter or a digit is not an end. → `tests/test_plan_coverage.py::test_issue_path_ends`, verify both plan checks.
- [x] Repair 3, owner. One function owns this answer. → `tests/test_plan_coverage.py::test_issue_path_ends`, verify both plan checks.
- [x] Repair 3, exported files. Add the file-suffix form to the generated table. → `tests/test_plan_coverage.py::test_source_pairs`, verify both plan checks.
- [x] Repair 3, sweep. The sweep of all tracked feature plans must still pass: 11 of 11. → N/A — compare the shared reader and sweep every tracked feature plan.
- [x] Repair 1 ruling 2, cost. On a text with neither root, the cost is at most two substring tests for the whole text and nothing per line. → `tests/test_key_literals.py::test_home_path_miss_does_no_line_work`, count text checks and line visits on misses.
- [x] Repair 1 ruling 2, first use. It is compiled on first use, so a miss compiles nothing and loads nothing. → `tests/test_key_literals.py::test_home_path_miss_does_no_line_work`, count text checks and line visits on misses.
- [x] Repair 1 ruling 3, imports. `body_problems` on plain PR text loads the same modules as on `origin/develop`. → `tests/test_pr_text_local.py::test_plain_pr_text_loads_no_plan_modules`, compare fresh processes on the base and head.
- [x] #1618, new file (brief and preparer's report). An untracked `features/x/PLAN.md` → `tests/test_key_literals.py::test_home_folder_in_a_plan`, verify this case.
- [x] #1618, container (brief and preparer's report). in a Dockerfile → `tests/test_key_literals.py::test_home_folder_in_a_plan`, verify this case.
- [x] #1399, size (brief and preparer's report). changes at most 3 lines of `.hooks/pr_text.py` → N/A — inspect the diff, history and run logs for the handover.
- [x] #1399, scope (brief and preparer's report). changes no file of #1618 → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, work (brief and preparer's report). Added work is allowed only when it is the fix itself and runs only in the fixed case → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, proof (brief and preparer's report). Name the tests that prove the old stops still stop. → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, length (brief and preparer's report). No new module unless a file would pass 1,000 lines → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, history (brief and preparer's report). at most 20 commits on the branch in the first brief; the repair briefs raised the limit to 36, and the branch holds 36 with the Complete commit → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, comments (brief and preparer's report). No code comment unless one terse line of "why" is needed. → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, deletion (brief and preparer's report). Remove dead old code only in the functions you touch, and only with proof that nothing calls it. → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, publication (brief and preparer's report). No project, client or person name and no local path in a test, the plan, a commit message or a fixture. → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, check (brief and preparer's report). Run the plan check, then commit the plan alone as the first commit. → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, record (brief and preparer's report). write what it found on the `Reviewer:` line → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, failures (brief and preparer's report). a test commit that is red on the unchanged code (run it, keep the failing output in your log) → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, assertions (brief and preparer's report). assert on the one value → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, list (brief and preparer's report). never run `pytest` with no file argument → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, findings (brief and preparer's report). Repair every finding in its own commit → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, sequence (brief and preparer's report). `order: None` → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, summary (brief and preparer's report). The branch head and the commit count. → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, issue details (brief and preparer's report). the red test name with one line of its failing output, the fix commit, the files changed, the focused tests run with pass counts, and whether the fix touches a hook path. → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, review (brief and preparer's report). What the second reader found and what you changed for it. → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, checks (brief and preparer's report). The static and quick results with exit codes and log paths, and the commit order line. → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, gaps (brief and preparer's report). Anything you dropped, with the reason. What you did not check. → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, learn (brief and preparer's report). If the skill asks for more than a test, name what it asks in your report and do not build it. → N/A — inspect the diff, history and run logs for the handover.
- [x] Brief, sweep result (brief and preparer's report). The result of the run over every tracked plan. → N/A — inspect the diff, history and run logs for the handover.

## Baseline + execution

Result: Passed
Evidence: check --base origin/develop --quick --plan-stage Draft passed the plan and the secret scan. No package read the plan-only change.
Execution: One builder. Check all tracked plans first. Take #1580, #1618, #1399 and #1376 in order. The coordinator runs challenge and the remaining checks.

## Risks + recovery

An overbroad match could reject a valid plan. Test near misses and correct the shared matcher before delivery.

## ux_reference

N/A — no screen change.

## Verification

Result: Passed
Evidence: Each regression failed first. The plan tests passed 76 cases and the source sweep accepted all nine tracked plans. The 27 files using the changed-line check passed 1,839 cases, then the one missing Swift compiler case passed with the local runtime. Quick took 7.477 and 7.693 seconds before the plan path check, 4.250 and 6.074 after it. The PR tests passed 248 cases and the Stop tests passed 575. The coordinator's runs on the final code commit: 25 test files, 1,382 passed; the changed test files once more with `CI=true`, 421 passed; `check --static` 5 gates passed, `check --quick` 7 gates passed and `check --shard rest` 22 gates passed, each with exit 0; the commit order check gave no problem; the red proof gave 5 `RED` lines and `bad: 0`. Hook work against develop for the Stop, pre-push, session, guard and guard-sibling entries, from the builder's run on the same commit: counts at or below the base and CPU inside the control band for each. Review by the other model family: three rounds, then two closed checks by the same reviewer; the record on the final code commit is clean.
E2E: N/A — local validation with no app journey.
Real service: N/A — no service calls.
AI calls: N/A — no model calls in the checks.
Retro: Test gate for each escaped bug. #1580 → `tests/test_plan_coverage.py::test_sources_in_one_entry` and `tests/test_plan_coverage.py::test_sources_in_a_request_only_plan`. #1618 → `tests/test_key_literals.py::test_home_folder_in_a_plan`. #1399 → `tests/test_pr_text_local.py::test_home_folder_in_a_pr_body`. #1376 → `tests/test_stop_checks.py::test_stop_error_has_one_full_stop`. Reader gaps → corrected coverage before build. Quoted reason and test wrapping → existing Ready and format checks. Missing compiler → local runtime only.

Delivery target: Merge
Delivery: Pending — the coordinator owns the PR, CI and merge.
