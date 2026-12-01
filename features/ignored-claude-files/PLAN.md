# Take a package's CLAUDE.md in an ignored folder for no rule of the project

Status: Complete

## Outcome + scope

Setup and the update no longer refuse a project because a package inside an ignored folder ships its own `CLAUDE.md`. Before, setup listed every untracked `CLAUDE.md` and `CLAUDE.local.md` of the repository, ignored ones too, and left out only seven folder names such as `node_modules` and `.venv`. A package manager cache that a project keeps in an ignored folder with another name, for example so that CI can save and restore it, holds the files of published packages, and some packages ship a `CLAUDE.md`. Setup took that file for a rule file of the project and refused: "Repository CLAUDE instructions prevent native AGENTS.md loading". The update of that project then failed in CI. Non-goals: which CLAUDE files Hard Eng retires, the seven folder names, and the check of CLAUDE files above the repository. No rule is looser for a file that Claude loads with the project: a tracked file still counts wherever it lies, and so does an untracked file that Git ignores by its own name, such as `CLAUDE.local.md`.

## Sources + coverage

Sources: a report from an installed project, read in full: its update failed in CI with the refusal above, which named a `CLAUDE.md` of a published package inside the ignored cache folder of its package manager. The code of the listing, read in full.
Reviewer: N/A — one source
Deliverables: None

- A package's file in an ignored folder does not stop setup: In scope — A CLAUDE file in an ignored folder is no rule of the project
- A file that Claude loads with the project still stops setup: In scope — A CLAUDE file that Claude loads with the project is still refused
- A file that an ignore rule with an exception keeps in the project still stops setup: In scope — A CLAUDE file that an ignore rule keeps in the project is still refused

## Repository context

Owners:
- `.hooks/claude_files.py` (`claude_files`, new module) lists the CLAUDE files that setup looks at. `configure_instructions` in `.hooks/agent_hooks.py` retires the ones that only import `AGENTS.md` and refuses on the others. The listing was part of `configure_instructions`; the first commit moves it out with no change in behaviour, because `agent_hooks.py` was six lines under the file length limit.

Same cause: the listing ran `git ls-files --cached --others` with no `--exclude-standard`, so it also listed files that Git ignores. That is wanted for one kind of file: a `CLAUDE.local.md` is ignored by its own name on purpose, lies next to project files, and Claude loads it with them; an existing test guards that it is refused. It is wrong for a file inside a folder that is ignored as a whole: nothing in that folder is a file of the project, and the seven folder names in the listing show that such folders were meant to be left out. Searched every other `git ls-files --others` call in `.hooks` (twenty-one): each one has `--exclude-standard`.

Decision: a CLAUDE file counts when Git tracks it or does not ignore it. A file that Git ignores counts too, unless Git also ignores the folder that it lies in. One `git check-ignore` call answers for the folders of the ignored files, and it is asked about the folder itself, with no trailing slash: a rule such as `docs/*` covers what a folder holds and not the folder. A tracked file always counts, also when it was added by force inside an ignored folder. A file directly inside a folder whose content a rule ignores, while the folder itself is not ignored, still counts; a package in a cache lies deeper, inside a folder that the rule ignores. The seven folder names stay, since a project may leave such a folder unignored. Adding `--exclude-standard` to the listing, as the report suggests, was not taken: it would also drop a `CLAUDE.local.md` that is ignored by its own name, which the existing test refuses for a reason.
Single source: one function, `claude_files`.

Escaped bug: the fault is on `main`. The gate that should have caught it is the `dependencies` case of `test_native_instruction_paths_preserve_project_rules`, which puts a package's `CLAUDE.md` only into folders that the listing names. A case with an ignored folder of another name was missing. The new test adds it and failed first.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer asked in session for the faults that reports from this installed project show to be fixed.

## Acceptance + steps

- [x] A CLAUDE file in an ignored folder is no rule of the project → `tests/test_claude_files.py::test_a_claude_file_in_an_ignored_folder_is_no_rule_of_the_project`
- [x] A CLAUDE file that Claude loads with the project is still refused → `tests/test_claude_files.py::test_a_claude_file_that_claude_loads_with_the_project_is_still_refused`
- [x] A CLAUDE file that an ignore rule keeps in the project is still refused → `tests/test_claude_files.py::test_a_claude_file_that_an_ignore_rule_keeps_in_the_project_is_still_refused`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`11feb0383`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session, test first. Two commits: the move, then the fix.

## Risks + recovery

- A project can keep a `CLAUDE.md` of its own inside a folder that Git ignores as a whole, and setup no longer sees it. Claude loads such a file only when it works on files of that folder, and no file there is a file of the project. The seven named folders already allowed the same.
- `git check-ignore` must answer. When it fails, setup stops with its message; it never treats a folder as ignored on a failure.
- A project that hit this fault needs a release with this fix. Whether its failed update then passes on a rerun was not run here.

Recovery: revert the two commits on `develop`.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: Red first: on the code of the first commit, which lists as the release does, the new test failed with the refusal of the report word for word, and the three guard cases passed (not ignored, ignored by its own name, tracked in an ignored folder). The independent review gave one finding in its first round, taken: the first form asked Git about each folder with a trailing slash, and for every untracked file. Under a rule that ignores what a folder holds and keeps one file by an exception (`docs/*` with `!docs/CLAUDE.md`, or an allow list), Git answered for the content of the folder, and a file of the project that Git does not ignore was dropped. Four cases of that kind failed on the first form (4 of 4). The final form never drops a file that Git does not ignore. The new test now also runs with a rule for all that the folder holds and with an ignore file of the folder's own. On the final code the ten cases of the new file pass, and the test files of setup and adoption pass with them, 175 of 175. A real setup on a throwaway project with an ignored cache folder that holds a package's `CLAUDE.md`: the code of an earlier release refused with the same message, and the new code installed the hooks and left the package's file as it was.
E2E: N/A — no interactive journey; the tests run setup's own function on real Git repositories.
Real service: N/A — no outside service; the check reads Git's own answers.
Retro: The listing left out folders by name, and the test used only those names. A list of names cannot know where a project keeps a cache; Git's ignore rules can. A test of "not a file of the project" should use a folder that only the project's own ignore file names.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, `challenge`, PR to `develop`, CI, then a release to `main`.
