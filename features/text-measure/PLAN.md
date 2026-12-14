# One sentence measure for PR text

Status: Ready

## Outcome + scope

A PR body that an agent writes now is refused when it is supplied explicitly: a body or body file in a gh or glab create or edit command, a body in the host PR tool, or the file given to `pr-text --body-file` (a write check before the PR text is sent). An edit that sets only a title or labels sends no body, so an older body is not judged. Such a body is refused when a prose sentence has more than 20 words or a prose paragraph has more than 4 sentences, and the refusal names the first words. The sentence measure of HE-NO-TEXT-WALLS moves to one small module that both checks use. Non-goals: CI's `pr text` check, `ship ready` and the GitLab text check keep today's rules; no Stop rule, no word list, no commit message check.
Journeys: N/A — a refusal message of a local command and a hook; no user-facing journey.

## Sources + coverage

Sources: issue #1122 with its triage comment of 12 Dec 2026, read in full; the coordinator's #1122 brief of 13 Dec 2026 (settled points 1 and 2, the leaf module, the paragraph splitter and the 21-word first test), read in full; the coordinator's message of 14 Dec 2026 ("Keep it small: one measure for text people read, reusing what HE-OUTPUT-PLAIN and the pr-text check already do; no new hook work"), read in full; the coordinator's rulings of 14 Dec 2026 (Trello left out with a Later row, build now, trim `requirements.md` before the HE-OUTPUT-PLAIN edit), read in full
Reviewer: a Codex second reader that the coordinator started (sources and plan only, plan 37b787504) found 13 gaps; the coordinator accepted 1 to 11 and 13, each repaired here: the body write is an explicit body (title-only edits pass); open PRs keep passing through CI, `ship ready` and GitLab with a 21-word body and a 5-sentence body; regex and import timing with a positive control; `hook_work` count and timing verdicts on every entry, rerun after any offset; both limits use the one sentence measure; GitLab edit and both bodies on each write path; path and version fixtures near both limits; skipped parts over the limit beside prose that still fails, indented code and closing lines; the red test on unchanged develop before the move; the rule-text order; no always-loaded text; `Closes #1122`. Gap 12 (record the delivery schedule) is declined: the coordinator ruled that the schedule is process in the brief, not plan content.
Deliverables: None

- #1122 Mechanism 1, the `text_walls` sentence measure as the one owner: In scope — Logic: the sentence measure has one owner, and screen-text results stay the same
- #1122 Mechanism 2, `pr-text` refuses a sentence over 20 words or a paragraph over 4 sentences: In scope — Logic: the create hook and `pr-text --body-file` refuse the long sentence
- #1122 Mechanism 2, the paragraph limit of `he-ship/references/checks.md:109`: In scope — Logic: a written PR body refuses a paragraph over 4 sentences
- #1122 Mechanism 2, CI's `pr text` check: Proposal — CI, `ship ready` and the GitLab text check keep today's rules, because they read a body that can be older than the update, and a CI run on each push cannot tell an old body from a new one; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
- #1122 Mechanism 2, pre-push for commit messages: Later — user, issue #1122 triage comment of 12 Dec 2026 ("The Stop measure, the word list and commit messages are dropped")
- #1122 Mechanism 3, Trello calls the same measure with its own limits: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); the coordinator chose to leave Trello out of this PR, so `trello_board/config.py` `refuse_wall` stays a second sentence split: the Trello package imports no `.hooks` module, its split also breaks before a lowercase word, and its limits are 25 and 3
- #1122 Mechanism 4, the Stop rule and a "done" reply with no `Not checked:` line: Later — user, issue #1122 triage comment of 12 Dec 2026 ("The Stop measure, the word list and commit messages are dropped")
- #1122 Mechanism 5, the word list: Later — user, issue #1122 triage comment of 12 Dec 2026 ("The Stop measure, the word list and commit messages are dropped")
- #1122 Tests, an over-limit sentence fails with its first words: In scope — Logic: a written PR body refuses a sentence over 20 words and names its first words
- #1122 Tests, code, tables and form lines pass: In scope — Logic: lists, tables, headings, quotes, form lines, code, folded blocks and Mermaid are not measured
- #1122 Cost, hooks no slower: In scope — Logic: hook work stays at or under develop
- Coordinator settled point 1, an update does not newly block an open PR: In scope — Logic: CI, `ship ready` and the GitLab text check judge an open PR's body as before
- Coordinator settled point 2, no import-time work in the create hook: In scope — Logic: the create hook loads the measure and compiles its regexes only when it judges a body
- HE-OUTPUT-PLAIN and the PR text rule say what is now checked: In scope — Logic: the PR text rule and HE-OUTPUT-PLAIN name the two paths that measure sentences

## Repository context

Owners: `.hooks/text_walls.py:19-161` holds the measure (`WORD`, `word_weight`, `ends_sentence`, `measure_line`) beside screen-file code, and imports `comments`, `flutter_screens`, `generated_marks`, `project_files` and `text_readers` at the top. `comments.py:859` loads it only when a screen file changed. `.hooks/pr_text.py:217` `body_problems` feeds CI (`pull_problem`), `ship ready` (`ship_scope.py:531`) and GitLab (`gitlab_ship.py:614,866,944`), so the new limits stay out of it. The two write paths are `pr_create_check._body_problem` (the create hook and the host PR tool) and `pr_text._local_pr_text` (`pr-text --body-file`).
Same cause: N/A — a new check; no earlier fix of this cause. Searched `.hooks` and `.agents/skills/*/scripts` for other sentence splitters: only `trello_board/config.py:53` (`SENTENCE_END`), see Single source.
Single source: the sentence measure moves to `.hooks/text_readers.py`, the screen-text reader module that `text_walls` already loads first on a screen-change push, so that push loads no new module (coordinator ruling (a), 14 Dec 2026; a separate leaf module added 1 import and 4 file opens there). `text_readers` loads its reader programs, `hashlib`, `fcntl`, `tempfile` and `platform` at their point of use, so `pr_text` can import the measure on a body write without them. The PR text limits (20 and 4) live beside the measure and in `checks.md:109`. Copy found: `.agents/skills/trello-coordinator/scripts/trello_board/config.py:88-112` (`refuse_wall`) splits sentences on its own; it stays, as the Trello Later row says.

## Decisions + authorization

Blockers: None.
Decision: Trello keeps its own split in this PR (the coordinator chose option b over a merge that needs a path from `trello.py` to `.hooks`).
Handoff: Approval
Authority: Autonomous — the coordinator's rulings of 14 Dec 2026 in this session: build #1122 on `fix/text-measure`, red test first, the planned `hook_work` measure, one PR into develop.

## Acceptance + steps

- [ ] Logic: a written PR body refuses a sentence over 20 words and names its first words → `tests/test_pr_text_local.py::test_a_written_body_refuses_a_sentence_over_twenty_words` fails before the change, run through `pr_text_command` (it exists on develop) on unchanged develop before the move commit: a 21-word sentence passes; after it, 21 words fail with the limit and the first words, and the same words split into two sentences, as the refusal advises, pass
- [ ] Logic: a written PR body refuses a paragraph over 4 sentences → `tests/test_pr_text_local.py::test_a_written_body_refuses_a_paragraph_over_four_sentences`: 5 short sentences fail with the limit and the first words, and the same five split into two paragraphs pass; soft line breaks inside a paragraph do not end a sentence
- [ ] Logic: lists, tables, headings, quotes, form lines, code, folded blocks and Mermaid are not measured → `tests/test_pr_text_local.py::test_the_sentence_measure_skips_lists_tables_headings_and_form_lines`: each skipped part is over a limit if it were counted (a list of 25 paths, a 30-word table row, heading, quote, `Undo:` line, `Not checked:` line, a closing line of 21 words, a fenced block, an indented code block, a `<details>` block and a Mermaid label), and a 21-word prose sentence beside them is the one refusal
- [ ] Logic: paths and dotted versions count as one word and do not end a sentence → `tests/test_pr_text_local.py::test_paths_and_versions_count_as_one_word`: a 20-word sentence and a 4-sentence paragraph with paths such as `.hooks/pr_text.py` and versions such as `v1.2.3` and `3.12.1` pass; one more word or sentence fails
- [ ] Logic: Markdown forms are read as prose or skipped as GitHub draws them → `tests/test_pr_text_local.py::test_markdown_forms_are_read_as_prose_or_skipped`: a bold lead, a colon opening such as `In practice:`, and an issue number in prose are measured; emphasis around a sentence end splits; an inline code span is one word, even with a period or space inside; a lazy or indented list line, a table with no outer pipes and an underlined heading are skipped
- [ ] Logic: CI, `ship ready` and the GitLab text check judge an open PR's body as before → `tests/test_pr_text_local.py::test_ci_ship_and_gitlab_pass_an_open_pr_with_long_sentences`: an otherwise valid body with a 21-word sentence, and one with 5 short sentences in a paragraph, pass CI's event check, `pr-text --pr` (`pr_text_command` on a live PR through the fake GitHub), `ready_problem` (`ship ready`), `body_problem` and the GitLab text check entry
- [ ] Logic: the create hook and `pr-text --body-file` refuse the long sentence → `tests/test_pr_create_check.py::test_the_create_hook_refuses_a_sentence_over_twenty_words` (gh create, gh edit, glab create, glab update and the host PR create and update tools) and, for `pr-text --body-file`, the 21-word and 5-sentence tests above; each refusal names its limit and first words
- [ ] Logic: an edit that sends no body is not measured → `tests/test_pr_create_check.py::test_an_edit_that_sends_no_body_is_not_measured`: `gh pr edit 12 --title T`, a glab title edit and a host update tool call with only a title pass, so an open PR whose web body is over a limit is not blocked by a title change
- [ ] Logic: the create hook loads the measure and compiles its regexes only when it judges a body → `tests/test_pr_create_check.py::test_a_non_pr_command_loads_no_sentence_measure`: in a fresh process, after `import polling`, a non-PR command and a PR command with no body, `text_readers` and `pr_text` are not in `sys.modules`; a body write loads `text_readers` (positive control) but never `text_reader_programs`. The paragraph splitter uses string methods only, so the measure's regexes are the only new ones and live in `text_readers`
- [ ] Logic: the sentence measure has one owner, and screen-text results stay the same → N/A — a move, proven by existing tests and a diff read: `tests/test_text_walls.py`, `tests/test_text_walls_update.py`, `tests/test_text_readers.py` and `tests/performance/test_text_walls_speed.py` pass unchanged. The PR paragraph splitter only groups and filters prose lines; the 20-word and 4-sentence counts both call the measure in `text_readers` (one sentence splitter that `measure_line` also uses, and one `tokens` step that puts a space after each CJK sentence end for both callers); the diff holds no other sentence end test; both write paths still run every existing PR body check
- [ ] Logic: hook work stays at or under develop → N/A — a measured run, recorded in Verification: `hook_work.py --base origin/develop` on an installed project, and on an installed project with a changed screen file (the path that loads `text_walls`): every entry reads "counts head <= base: yes" and a passing timing verdict; after any offset, the comparison runs again and the passing result is recorded before Complete. `hook_work` has no PR-body entry, so the body-judging guard path is counted by hand, develop against head, with the same counters (calls, modules, file opens, regex compiles) on a `gh pr create --body-file` call, on a project with screen paths and one without; head must be at or under develop on every count. Offset: `forge` loads `urllib.request` only inside its one GitLab CI API call, which every hook path that loads `forge` was paying for
- [ ] Logic: the PR text rule and HE-OUTPUT-PLAIN name the two paths that measure sentences → edit `checks.md:109` and HE-OUTPUT-PLAIN in `requirements.md` to say the create hook and `pr-text --body-file` refuse it, and CI and `ready` do not, and `checks.md:115` to say `pr-text --pr` and `ready` skip the limits. No trim first: `requirements.md` is 31,998 bytes on develop and 32,123 after the edit (3,877 left of 36,000); the trim order rested on an old count of 39 bytes left, so the coordinator dropped it on 14 Dec 2026. Then on the edited tree each test that reads those files passes, with `tests/test_skill_links.py` and `biome ci .agents/skills`
- [ ] Logic: no always-loaded text grows → N/A — a diff read: the diff changes no `AGENTS.md`, `AGENTS.override.md`, `CLAUDE.md` or `SKILL.md` file; the new words sit only in `requirements.md` and `checks.md`, which `AGENTS.md` and the skill files only link to (no import line), so both load on demand, not always

## Baseline + execution

Result: Passed
Evidence: `check --quick --plan-stage Draft` on develop 94476739e with this plan: exit 0, every gate passed. Reach probe (no repo change), run again after review round 2 with the built `_prose_problems`: over the 60 latest merged PR bodies of this repo it refuses 14 bodies, 16 sentences of 21 to 38 words and 1 paragraph of 5 sentences. Each was read in full: all are real long sentences or a real 5-sentence paragraph; none came from a form line, a closing line, a path, a version, a list, a table or code. Labels other than the three form labels, such as `Open:` or `Not in this PR:`, are now measured, and each such hit was a real long sentence.
Execution: one builder, this session, from the newest develop, which now holds #1277 (its `_body_problem` in `pr_create_check.py` has two branches, `local_body_problems` and `body_problems`; the write-path measure covers both). Order: the 21-word failing test (run red on unchanged develop), the move commit, the measure in the write paths, the other tests, then the rule text (trim `requirements.md` first); each code-defect review runs through `challenge`.

## Risks + recovery

A body edited in the web page or sent by an API call is not measured; CI does not catch it. This is the cost of settled point 1. The leaf module adds one small import where `text_walls` loads (only when a screen file changed); the hook-work row measures it. Recovery: revert the PR; no stored state.

## ux_reference

N/A — no screen; the change is a refusal message of a local command and a hook.

## Verification

Result: Pending
Evidence: PR-body guard path, counted by hand on scratch copies of an installed project with a `gh pr create --body-file` call and this PR's own body, develop 55199eccc against head, the same counters as `hook_work`, 3 runs each with equal numbers. With screen paths: calls 272,840 to 259,955, modules 187 to 159, file opens 176 to 152, regex compiles 807 to 756, process starts 10 to 10. Without screen paths: calls 90,853 to 77,781, modules 142 to 108, file opens 110 to 83, regex compiles 339 to 288, process starts 0 to 0. The measure alone first added 1,887 calls, 1 module, 1 file open and 15 regex compiles; the `forge` offset removes more than that.
Review declined: .hooks/sentence_measure.py:45 a sentence that starts with a bare lowercase tool name such as `gh` does not split from the one before :: a miss, not a false finding; the shared measure keeps the screen-text rule that a lowercase word after a period goes on the sentence, which covers abbreviations, so screen results stay equal after an update; a tool name in backticks now splits, as a code span counts as a word that can start a sentence
Review declined: .hooks/sentence_measure.py:43 a sentence that ends in `a.m.` or another listed abbreviation joins the next one :: a rare form in PR text, and the refusal names the sentence, so the author writes `9am` or splits it; changing the shared rule would change screen-text counts after an update, which settled point 1 forbids
Review declined: .hooks/pr_text.py:139 the prose pass runs the visible-text scan a second time :: one scan of one body per write, a few regex passes over a few KB; sharing it would change the signature of `body_problems`, which CI, `ship ready` and GitLab call
Review declined: .agents/skills/he/references/requirements.md:106 the edit adds bytes without the planned trim :: the coordinator dropped the trim on 14 Dec 2026: the order rested on an old count, and the file keeps 3,877 bytes of room under 36,000
E2E: N/A — no user journey; the hook and command tests run the real entry points.
Real service: N/A — the change calls no outside service.
AI calls: N/A — no AI call.
Retro: Pending

Delivery target: PR
Delivery: Pending — required remote proof; the PR body holds `Closes #1122` (the release PR repeats it, as a PR into develop closes no issue), checked on the opened PR.
