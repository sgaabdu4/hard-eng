# Keep a project's rule files small, and say how to split one

Status: Complete

## Outcome + scope

A new rule, HE-LEAN-RULE-FILES, with a check and a writing guide. The full check fails a rule file (`AGENTS.md`, `AGENTS.override.md`, `CLAUDE.md`, in any folder) whose own text holds more than 8,000 bytes. It fails the files that Codex loads together when they hold more than 32,768 bytes. It fails a link of the own text that leads to no file of the project. The guide is a new route of the Writing Great Skills skill: what stays inline, what moves to a linked file, and how a route line reads. Non-goals: the text of the block that Hard Eng installs, a size check for the linked files, a check of `#anchor` targets, Claude rule folders (`.claude/rules/`), and a tool that splits a file.

## Sources + coverage

Sources: the maintainer's request in session, read in full: a project's `AGENTS.md` had grown too large, and each project that uses Hard Eng should keep it small, with linked files, by the rules of the Writing Great Skills skill adapted for a rule file. One measured case from an installed project: its `AGENTS.md` held 34,820 bytes, of which 30,855 were its own text in ten topic sections, the largest 13,755 bytes. The Codex documentation of project instruction files, read in full: Codex stops adding files when their combined size reaches `project_doc_max_bytes`, 32 KiB by default.
Reviewer: a subagent that wrote none of the text read the changed skill texts, the new entry and the check, as the Reader row of the skill asks.
Deliverables: None

- A rule file with too much own text fails: In scope — Own text over the limit fails and the limit itself passes
- The installed block is not the project's text: In scope — The installed block does not count
- Every rule file counts, in every folder: In scope — A nested rule file, an override and a Claude file are measured
- Hard Eng's own folders are left alone: In scope — A rule file inside an installed folder is left alone
- What Codex would drop fails: In scope — Files that Codex loads together fit what Codex reads
- A route must lead somewhere: In scope — A link to a missing file fails
- A route in a nested file starts there: In scope — A link is read from its own folder
- A linked folder and the installed block's links pass: In scope — A linked folder is followed and the installed block's links are skipped
- An agent can find the guide: In scope — The request to trim a rule file picks the writing skill
- The registry file has room for the entry: In scope — The registry keeps its size limit
- A rule file that is a link is measured by its target: In scope — A rule file that is a link counts the bytes of the file it leads to
- CLAUDE.md as a link to AGENTS.md passes with it: In scope — A Claude file that links to the agents file passes when that file passes
- A rule file link to nowhere is a finding: In scope — A rule file link that leads to no file of the project fails
- Only one leading block of a root file is left out: In scope — Only one block at the start of the root AGENTS.md or AGENTS.override.md is left out
- Marker words in prose hide nothing, and a huge block is a finding: In scope — A marker named in prose removes no text, and a block over the limit is a finding
- An absolute path opens on one machine only: In scope — A link that starts with a slash is a finding
- A path counts only when its real path is in the repository and exists: In scope — A link through a link that leaves the project or dangles fails
- The repository folder is a place to link: In scope — A link to the repository folder passes
- A link title does not hide a missing file: In scope — A link with a title is checked
- Parentheses and angle brackets in a path are read whole: In scope — A link with parentheses or angle brackets in its path is read whole
- Code spans and fences end as Markdown ends them: In scope — Code spans and fences hide links by the rules of Markdown
- Sizes are the bytes on disk, as Codex counts them: In scope — The size of a rule file is its bytes on disk
- A rule file that loads through a folder link is not measured there: In scope — A link to a folder that holds a rule file is a finding
- A rule file link must lead to a file that Git lists: In scope — A rule file link to a file that Git ignores or to Git metadata fails
- A file URL and a path with many slashes open on one machine only: In scope — A file URL and a path with many leading slashes are findings
- URL schemes have no case: In scope — A URL scheme in capitals is a URL
- A label with brackets or an image hides no destination: In scope — A label with brackets or an image is checked
- A reference definition is a link: In scope — A reference definition is checked like a link
- A sentence that starts with a bracketed word is no link: In scope — A line is a reference definition only by the rules of Markdown
- A folder link to the repository folder hides nothing: In scope — A folder link to the repository folder holds every file
- A fence in a nested list is code: In scope — A fence indented in a nested list hides its links
- A percent-encoded path names a file: In scope — A percent-encoded path finds the file it names

## Repository context

Owners:
- `.hooks/whole_project.py` (`validate_whole_project`) runs the checks that read every file of a project, old files too. It hands each check the listed names and the texts.
- `.hooks/rule_files.py` (new) owns this check: the names of a rule file, the two limits, and the three findings.
- `.agents/skills/he/references/requirements.md` is the rule registry. `tests/test_skill_links.py` limits it to 36,000 bytes, which is what one read returns in Codex.
- `.agents/skills/writing-great-skills/` owns how agent text is written. Its new reference `references/rule-file.md` is the guide.
- `AGENTS.md` is the block that Hard Eng installs into each project.

Same cause: nothing limited a rule file. The skill files have a limit of 8,000 bytes, with a test, because Codex cuts an invoked skill there. A rule file had no limit and no guide, so topic knowledge collected in it. Searched for other files that every session loads whole and that have no limit: the files of `.claude/rules/` are such files for Claude Code; they are named as a non-goal, because no report shows one that grew.
Single source: the limits live in `OWN_BYTES` and `CODEX_BYTES` of `.hooks/rule_files.py`. The registry entry states them; the guide names the rule by its ID.

The registry file was 4 bytes under its own limit before this change, so no entry could be added. The entry of HE-NO-SWITCH-OFF held 13,424 of its 35,996 bytes in one paragraph. That paragraph moves, word for word, to `references/switch-offs.md`, and the entry points there, as the entry of HE-ENV-CONFIG already does. This is the first commit.

How the check decides:
- Sizes are the raw bytes on disk. A rule file that is a symbolic link counts the bytes of the file it leads to; one that dangles, leads outside the repository or leads to a file that Git does not list is a finding. A link to a folder of the repository that holds a rule file is a finding on the link; `linked_folder_files()` of `.hooks/whole_project.py` finds the files of such a folder, as for the settings files; a link to the repository folder itself holds every other listed file.
- Own text = the file without the one block from `<!-- hard-eng:start -->` to `<!-- hard-eng:end -->` that starts at byte 0 of the root `AGENTS.md` or `AGENTS.override.md` (the form that `agent_hooks.py` writes). Over 8,000 bytes fails; a block over 8,000 bytes fails too.
- Loaded together = for each folder from the root down to the folder of the file, the `AGENTS.override.md` when there is one and else the `AGENTS.md`, each counted whole. Over 32,768 bytes fails, on the deepest file.
- A link of the own text, outside code spans and fenced blocks, must lead to a listed file or to a folder of one. A reference definition line (`[label]: path`) counts as a link: it is read from the whole line, so a code span in its label hides nothing, and after its path it holds at most a title, so a `[Note]: ...` sentence is prose. A link may have a title, `<...>` around its path, parentheses in its path, one level of square brackets in its label, or an image as its label; the destination of both is tested. A fence has any indent, as in a nested list. A path that starts with `/` (also as `//`, or percent-encoded) and a `file:` link fail. A path not found as written is tried again percent-decoded. A path counts only when its real path is inside the repository and exists; the repository folder passes. A URL (its scheme in any letter case) and an `#anchor` link are not tested.
- Rule files inside `.hooks/`, `.agents/` and `.claude/` are skipped.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer asked in session for this rule. The limit of 8,000 bytes is the limit of a skill file; the maintainer may name another number, which changes one constant, one sentence of the entry and one row of the guide.
- Review declined: .hooks/rule_files.py:193 a folder link into `.hooks/`, `.agents/`, `.claude/`, into a folder that Git ignores, or out of the repository holds rule files that the check does not measure :: the check measures the rule files that Git lists; a rule file that is reached only through a link to a folder outside the listed files is as invisible to it as any file that Git ignores, and the same holds for every other check of the whole project; a project gains nothing by it, because agents load that file only when they work inside that linked folder; the part of the finding for a folder link inside the repository is taken

## Acceptance + steps

- [x] Own text over the limit fails and the limit itself passes → `tests/test_rule_files.py::test_a_rule_file_with_more_own_text_than_a_skill_holds_fails`
- [x] The installed block does not count → `tests/test_rule_files.py::test_the_block_that_hard_eng_installs_does_not_count`
- [x] A nested rule file, an override and a Claude file are measured → `tests/test_rule_files.py::test_every_rule_file_in_every_folder_is_measured`
- [x] A rule file inside an installed folder is left alone → `tests/test_rule_files.py::test_a_rule_file_that_hard_eng_installs_is_left_alone`
- [x] Files that Codex loads together fit what Codex reads → `tests/test_rule_files.py::test_rule_files_that_codex_loads_together_fit_what_codex_reads`
- [x] A link to a missing file fails → `tests/test_rule_files.py::test_a_route_to_a_file_that_does_not_exist_fails`
- [x] A link is read from its own folder → `tests/test_rule_files.py::test_a_route_in_a_nested_rule_file_starts_at_its_own_folder`
- [x] A linked folder is followed and the installed block's links are skipped → `tests/test_rule_files.py::test_a_route_through_a_linked_folder_and_a_link_of_the_installed_block_pass`
- [x] The request to trim a rule file picks the writing skill → `tests/test_skill_routing.py::test_every_request_picks_its_own_skill`
- [x] The registry keeps its size limit → `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit`
- [x] A rule file that is a link counts the bytes of the file it leads to → `tests/test_rule_files.py::test_a_rule_file_that_is_a_link_is_measured_by_the_file_it_leads_to`
- [x] A Claude file that links to the agents file passes when that file passes → `tests/test_rule_files.py::test_a_claude_file_that_links_to_the_agents_file_passes_when_that_file_passes`
- [x] A rule file link that leads to no file of the project fails → `tests/test_rule_files.py::test_a_rule_file_link_that_leads_to_no_file_of_the_project_fails`
- [x] Only one block at the start of the root AGENTS.md or AGENTS.override.md is left out → `tests/test_rule_files.py::test_only_one_block_at_the_start_of_a_root_agents_file_is_left_out`
- [x] A marker named in prose removes no text, and a block over the limit is a finding → `tests/test_rule_files.py::test_a_marker_named_in_prose_removes_no_text_and_a_huge_block_is_a_finding`
- [x] A link that starts with a slash is a finding → `tests/test_rule_files.py::test_a_link_that_starts_with_a_slash_is_a_finding`
- [x] A link through a link that leaves the project or dangles fails → `tests/test_rule_files.py::test_a_link_through_a_link_that_leaves_the_project_or_dangles_fails`
- [x] A link to the repository folder passes → `tests/test_rule_files.py::test_a_link_to_the_repository_folder_passes`
- [x] A link with a title is checked → `tests/test_rule_files.py::test_a_link_with_a_title_is_checked`
- [x] A link with parentheses or angle brackets in its path is read whole → `tests/test_rule_files.py::test_a_link_with_brackets_or_parentheses_in_its_path_is_read_whole`
- [x] Code spans and fences hide links by the rules of Markdown → `tests/test_rule_files.py::test_code_spans_and_fences_hide_links_by_the_rules_of_markdown`
- [x] The size of a rule file is its bytes on disk → `tests/test_rule_files.py::test_the_size_of_a_rule_file_is_its_bytes_on_disk`
- [x] A link to a folder that holds a rule file is a finding → `tests/test_rule_files.py::test_a_link_to_a_folder_that_holds_a_rule_file_is_a_finding`
- [x] A rule file link to a file that Git ignores or to Git metadata fails → `tests/test_rule_files.py::test_a_rule_file_link_to_a_file_that_git_ignores_or_to_git_metadata_fails`
- [x] A file URL and a path with many leading slashes are findings → `tests/test_rule_files.py::test_a_link_to_a_file_url_or_with_many_leading_slashes_is_a_finding`
- [x] A URL scheme in capitals is a URL → `tests/test_rule_files.py::test_a_url_scheme_in_capitals_is_a_url`
- [x] A label with brackets or an image is checked → `tests/test_rule_files.py::test_a_link_with_brackets_in_its_label_or_an_image_label_is_checked`
- [x] A reference definition is checked like a link → `tests/test_rule_files.py::test_a_reference_definition_is_checked_like_a_link`
- [x] A line is a reference definition only by the rules of Markdown → `tests/test_rule_files.py::test_a_line_is_a_reference_definition_only_by_the_rules_of_markdown`
- [x] A folder link to the repository folder holds every file → `tests/test_rule_files.py::test_a_folder_link_to_the_repository_folder_holds_every_file`
- [x] A fence indented in a nested list hides its links → `tests/test_rule_files.py::test_a_fence_indented_in_a_nested_list_hides_its_links`
- [x] A percent-encoded path finds the file it names → `tests/test_rule_files.py::test_a_percent_encoded_path_finds_the_file_it_names`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`40a867354`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session, test first. Two commits: the move of the switch-off text, then the rule.

## Risks + recovery

- A project whose rule file is over a limit fails the full check after its next Hard Eng update, until the file is split. The finding names the file, its size and the limit, and its header says what to move. The update PR is where the split is done, as for every new check.
- The limit of 8,000 bytes is a choice. It is the limit of a skill file, and it leaves room: the installed block holds about 4,000 bytes, so a root file of 12,000 bytes and two nested files still fit what Codex reads.
- The check reads sizes and links only. It cannot tell a rule for every task from topic knowledge, so a small file of the wrong kind passes. The guide and review cover that.
- A link to a file that Git ignores fails, also when the file is on this machine. That is intended: the next clone would not have it.
- Limit: a rule file that is reached only through a link to a folder out of the listed files (a folder of Hard Eng, a folder that Git ignores, or a folder out of the repository) is not measured, as no check of the whole project reads a file that Git does not list. Agents load such a file only when they work inside that linked folder.
- The entry of HE-NO-SWITCH-OFF is now one line and a link. The registry check compares only sentences of an entry with other texts, so the moved sentences are no longer compared.

Recovery: revert the two commits on `develop`.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: eight of the nine first test cases failed, seven with `DID NOT RAISE ValueError` and two on the missing message. After the first change the ten test cases of the new file passed; after review round 2 the file holds 35 test cases and all pass. The five test files of the rule, the whole-project check, the registry, the skill links and the skill routing passed then, 314 of 314. The check ran on the measured file of the installed project and gave both size findings: 30,855 bytes of own text against 8,000, and 34,820 bytes against 32,768. It gave no finding on this repository's own two rule files. The registry file holds 23,757 bytes after the move and the new entry, against its limit of 36,000. Reader check: the subagent compared the moved paragraph with the old entry byte for byte and found it identical; it quoted five sentences or labels that it had to reread and five places where the texts and the check did not agree, among them a diagram label that read as "some task" where "every task" was meant, and the missing statement that the installed block counts toward the Codex limit. All were reworded, and the guide gained three rows: what Codex loads together, what the link check tests, and when a rule belongs in the project's requirement list. Review round 1 gave five findings, all taken: symbolic links, the installed block, link targets, link parsing and raw bytes. The twelve new tests hold fifteen test cases, and all fifteen failed first on the old code (logs `rules-r2-red-1.log` to `rules-r2-red-5.log` of the session). The comparison with the real Codex CLI (version 0.171.0-alpha.13.2) ran on fixture repositories whose rule files hold marker words: `codex exec` was started from the deepest folder of each. The account's usage limit stopped each call before the model answered, but Codex had already written the instructions that it loaded into its own session record, and those records were read. Observed: the rule files load from the root folder down, in that order; in a folder with both files only `AGENTS.override.md` loads, and an override alone loads; a rule file that is a link loads the file it leads to; `CLAUDE.md` does not load; and of a chain of 39,656 bytes exactly 32,768 bytes of file content loaded (19,974 of the root file and the first 12,794 of the nested one), with the two-byte gap between files not counted. Each fact matches `codex_file()` and `loaded_together()`, so no code changed. Review round 2 gave five findings: four were taken and the in-repository part of the fifth; one part is declined above. The eight new tests hold ten test cases, and all ten failed first on the old code (logs `rules-r3-red-1.log` to `rules-r3-red-5.log` of the session). Review round 3 gave two findings, both taken: a folder link to the repository folder itself held no file for the check, for rule files and for settings files alike, and a sentence such as `[Note]: Keep rule files short.` was read as a reference definition while a definition with a code span in its label was not read. The two new tests hold three test cases, and all three failed first on the old code (log `rules-r4-red.log` of the session); the file now holds 38 test cases. The final run of the test files of the rule, the agent hooks, the skill links, the skill routing and the ignore-file holes (which cover the linked folder code) passes, 223 of 223.
E2E: N/A — no interactive journey; the tests call the real whole-project check on a real Git repository.
Real service: N/A — the change calls no outside service.
Retro: A limit with a test existed for a skill file and not for the file that every session loads. When a text has a reader that cuts it, give it a limit where the text is checked, not a sentence of advice.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, local `challenge`, PR to `develop`, CI, then a release to `main` with the next change.
