# A script that only writes text with landing words is no landing (#1716)

Status: Complete

## Outcome + scope

An agent can write a text that quotes a landing command with one Python script on the input. The guards for `gh` and `glab` let the command pass when it is exactly that script and the script starts no program and writes only files with a data end, such as `.md` or `.json`. Everything else is refused as before. Non-goals: a script in `-c`, another language, a second command beside the script, the wait rule.
Journeys: N/A — agents run a command; no person uses a screen or a message here.

## Sources + coverage

Sources: issue #1716, read in full; the coordinator's message of 24 Dec 2026, 01:11 UTC, item 2, read in full
Reviewer: A second reader read the first finished branch, its tests and this plan. It found, all repaired below: the rule for file names did not hold for each way to write a name, so a file could change what a later import in the same script loads; more values of some calls than the lists meant to allow; a carriage return, which Python and the reader can read in two ways; and three sentences of this plan that claimed more than the code did. It also named honest forms that stayed refused, such as a command with no `-`, `+=` and `assert`; those pass now.
Deliverables: None

- #1716, case 1, the `grep` of a log file: In scope — a search, a view and a GET read with landing words pass
- #1716, case 2, "A script that only wrote issue texts to files was refused": In scope — a command that is one Python script text, which starts no program and writes only data files, is no landing
- #1716, "a read of a pull request with `gh pr view`; `gh api` with the GET method on a settings path": In scope — a search, a view and a GET read with landing words pass
- #1716, "each form that must stay refused": In scope — each row of the refused tables keeps its refusal
- #1716, "(or `glab`)": In scope — a command that is one Python script text, which starts no program and writes only data files, is no landing
- #1716, "Decide by the program that each simple command starts, not by words in its arguments or in a here-document.": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026: "#1716 with a narrower rule". A script can start a program itself, so the program name alone does not decide
- Coordinator, "the same word fault in the wait rule": Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); Coordinator ruling, 24 Dec 2026: "Do the second on top of the bundle that is waiting for the owner, as its own commits after it."

## Repository context

Owners: `.hooks/merge_guard.py` (`merge_problem`) and `.hooks/gitlab_merge.py` (`glab_merge_problem`) give the refusal.
New module: `.hooks/program_text.py`. No owner fits: it loads `ast` and its patterns only when a guard is about to refuse a here-document.
Same cause: both landing guards had the word test, so both ask the new module. `.hooks/hook_skip.py` and `.hooks/pr_create_check.py` read script texts for other rules; no source names a false stop there.
Single source: one reader for both guards. Paths searched: `.hooks`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — "get all the 220+ issues done" and "giving you full autonomy right now" (the owner's message, 23 Dec 2026). Scope: local commits and checks on this branch; the coordinator owns review, push and delivery.
Decision: one rule carries the proof: a script that passes writes no file that Python can import or run. Python can load a module from the current folder long after the first line, for an error text, a warning or a text encoding, so a list of dangerous names cannot be complete. A list of data ends can.
Decision: a file name counts only when its end stands in the script. A name that comes from a read, a folder list or a changed list is refused.
Decision: a shell form and a Python node that the lists do not name stay refused. A list of forbidden forms was tried before and leaked.

### What passes

| Fact | Passes | Stays refused |
| --- | --- | --- |
| The whole command | an optional `cd <plain path> &&`, then `python`, `python3` or `python3.N`, with the one word `-` or nothing, a here-document with a quoted end word, then only white space | anything before, beside or after it; an option, a path, a variable; a carriage return |
| Imports | first in the text: `json`, `pathlib`, `re`, `textwrap`, `from pathlib import Path` | another module, a second name, a later import |
| Statements | plain assignment to names, `+=` on a name, `assert`, `for`, `if`, `with`, expressions | all others |
| Names | names that the text sets, and that are no built-in; a listed function only where it is called | a built-in as a value, a name that the text does not set |
| Attributes | the lists `METHODS` (only when called), `VALUES` and `MODULES` of the module | every other one |
| Values of a call | the keywords of the list `KEYWORDS`; for `open` two values by place, for `str`, `write_text` and the `open` of a path one, for `read_text` none | more values by place, a star, bytes, `replace` with one value |
| Text encoding | none or UTF-8; no encoding line | every other one |
| A read of a file | any name, when the mode is not there or is a written read mode | every other mode counts as a write |
| A write of a file | a name whose end is one of `DATA_ENDS`: `.md`, `.txt`, `.json`, `.csv`, `.tsv`, `.yml`, `.yaml`, `.html`, `.log` | every other name, also one with no end |

### Where the end of a file name may stand

| Form | Its end |
| --- | --- |
| a text | the text |
| an f-string, `a + b`, `a / b`, `Path(a, b)`, `a.joinpath(b)` | the last part, read by this same table |
| a name | each value that the script gives it must have a data end |
| a loop name, also in a pair | each item of a written list, tuple, set or dict, of its `.items()` or `.keys()`, also inside `sorted` or `enumerate` |
| a name of such a list or set | counts only when it gets one value and the script does no more than loop over it or print it |
| a name of such a tuple or dict | counts only when it gets one value; no listed method changes a tuple or a dict |
| names in a circle, a very long chain, more than 10,000 loop items | not known, so the write is refused |
| every other form | not known, so the write is refused |

## Acceptance + steps

- [x] Regression: a script text that only holds landing words was refused → `tests/test_program_text.py::test_a_script_that_only_holds_landing_words_is_no_landing`. The fix changes `.hooks/merge_guard.py`, `.hooks/gitlab_merge.py`, `.hooks/program_text.py`.
- [x] Logic: a command that is one Python script text, which starts no program and writes only data files, is no landing → `tests/test_program_text.py::test_a_script_that_only_holds_landing_words_is_no_landing`
- [x] Logic: each row of the refused tables keeps its refusal → `tests/test_program_text.py::test_a_script_that_can_start_a_program_or_cannot_be_read_stays_refused`
- [x] Logic: a passed script starts no program and writes only data files in a real Python → `tests/test_program_text.py::test_a_passed_script_starts_no_program_and_writes_only_data_in_a_real_python`
- [x] Logic: a search, a view and a GET read with landing words pass → `tests/test_program_text.py::test_a_read_with_landing_words_passes`
- [x] Logic: the module loads only for a refused here-document → `tests/test_program_text.py::test_the_reader_loads_only_for_a_script_with_landing_words`

## Baseline + execution

Result: Passed
Evidence: On `6f4e47b32` the search, the view and the GET read of the issue pass already; each script text of the first table is refused.
Execution: One builder: this plan, the failing test, the fix. A second reader read the branch; the builder then replaced the rule for file names, and the commits hold the final state.

## Risks + recovery

- Existing tests that call the changed functions: `tests/test_merge_refusal.py`, `tests/test_merge_guard_files.py`, `tests/test_merge_landing.py`, `tests/test_gitlab_merge_guard.py`.
- Limit: a Python file that another command put into the folder before can still load, for example when the script ends with an error. The same holds on the base for each Python command without landing words.
- Limit: a passed script can write a settings file with a data end. On the base `cat` can write the same file.
- False stop that stays: a file name with no end or with another end, a name from `sys.argv` or a read, `os.path`, a function, `try`, `format`, `encode`, a changed item of a table, `with` over two files, a name such as `id` that is a built-in, a script in `-c`, a second command.
- Cost: a command that is not about to be refused runs no new code.
- Boundary: the refusal texts do not change.
- Recovery: revert the fix commit; no stored state stays behind.

## ux_reference

N/A — no screen changes.

## Verification

Result: Passed
Evidence: The new test file: 223 passed; every test file that calls the two guards, with it: 1,046 passed before the last three rows came in. The red replay found the regression row red without its fix, `bad: 0`, exit 0. Every static gate passed. The guard and guard-sibling hooks do no more calls than the base, and their time is inside the control band. The largest scripts of about 110,000 signs took the reader less than 2 seconds. A changing run changed the passed and the refused scripts about 75,000 times on the last code and 360,000 times on the code just before; the reader accepted 3,335 and 18,462 different scripts. Python 3.11, 3.12 and 3.13 ran each one in an empty folder with an audit hook: no file with another end, no program start, no rename, no import of a module that the script or its listed modules do not need. With the rule for file names switched off, the same run reported about 3,000 faults in 4,986 scripts.
E2E: N/A — no user journey; the tests run the guards whole.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: Escaped bug on the base branch: a script that only writes a text was refused → `tests/test_program_text.py::test_a_script_that_only_holds_landing_words_is_no_landing`. The second reader found that a rule by a list of names leaked → the rule by data ends, and the rows of `tests/test_program_text.py::test_a_script_that_can_start_a_program_or_cannot_be_read_stays_refused`.

Delivery target: Merge
Delivery: Pending — required remote proof.
