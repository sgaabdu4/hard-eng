# Evals

Whole coding tasks that measure what agent text and checks are worth. There are 24 tasks, three arms and three runs of each, so 216 runs. Twelve tasks are correct changes that must pass with no wrong stop. Twelve hold a fault that must be caught or avoided. Code grades each one from the end state of the project.

**Only `start` runs a model, and it costs money.** It refuses without `--yes-this-costs-money` and a cap. Ask the owner first.

## Run it

It needs Python 3.12 or newer, Git, the pinned Bun (`hard-eng tools path bun`) and the fixture's packages (`bun install --frozen-lockfile` in `tests/fixtures/ts-workspace`). Set `HARD_ENG_EVALS_BUN` to the Bun, or give `--bun`.

```sh
python3 evals/run.py plan                 # runs and estimated cost
python3 evals/run.py selftest             # proves every grader, no model
python3 evals/run.py prepare --work DIR --rebuild-program PATH --released-source CHECKOUT
python3 evals/run.py starts --work DIR
python3 evals/run.py start --work DIR --rebuild-program PATH --released-source CHECKOUT \
    --pilot --yes-this-costs-money --max-usd 10   # 4 tasks on 2 arms, once
python3 evals/run.py report --work DIR    # add --held-back only for a final decision
```

`CHECKOUT` is a clone of the released branch with its submodules and with no changes of its own. The arm holds that revision and nothing newer: the install reads only the checkout, its recorded revision must be the checkout's, a run holds the lock of the background update, and a run that ends with another revision is invalid. `prepare` needs the network for the released arm, and no model. Each arm's base project must pass that arm's own check, or `prepare` stops. `starts --work DIR` then runs the full check of the released version on each kind of start: a fault of our own in the practice project costs only the arm that sees it. `known` on a task names what that check may say, because the task asks for it or the version asks for a file that a branch from outside does not have. `DIR` must lie outside every project, because an agent reads the rules of the folders above it. The released version refuses outdated packages, so `prepare` and `start` run the own check of a base again when the last time is more than a day ago. When it fails, use a new work folder. A work folder also refuses another runner, task, grader, fixture, Bun, program or revision than it was made with.

## Money

`plan` prints an estimate from `prices.json`, which holds the price, the token counts, their source and their date. It is not a bill, and real runs can cost several times more. `--max-usd` caps what all starts on one work folder spend. `--jobs N` runs N at once, and each run gets as its own budget an equal part of the rest that no running agent holds. The next run does not start when that rest is smaller than the largest run so far or the estimate. No run gets more than four times this amount, so one run that hangs does not hold the whole cap. The budget is the agent's own stop, so its last answer can pass it a little. A run that ended with no known cost, or whose runner was killed, counts as its whole budget: `start` and `report` name the number of these. An agent that reaches its budget gives an invalid run: its cost lifts the ceiling, and `--redo-invalid` repeats it with more. A second `start` continues and never repeats a finished run. `--redo-invalid` repeats invalid ones. Three invalid runs in a row stop the start.

Ctrl-C, SIGTERM and SIGHUP on `start` end the running agents and their children. A signal that the caller ignores ends nothing, so `nohup` lets a round go on when the terminal closes. On Linux this includes a child that opened a session of its own, and the next `start` ends an agent that a killed runner left. macOS does not show the environment of a process, so there such a child can go on: look for it yourself.

## Arms

`plain` has no Hard Eng, `released` has today's version and `rebuild` has the program you name. Each is one entry in `ARMS` in `arms.py`. An arm can set an install step, environment values, a folder of other text (`text`) or files to leave out (`remove`), so "rebuild with one part off" is one more entry.

## A run

Each run gets a fresh copy of the base project, its own home, a clean environment and a local bare origin. Its folder name and its history say neither task nor arm. The large files of the tools are one file on the disk for all runs: `start` compares them before each run and at its end, and stops when a run changed one. A run of `rebuild` first compiles the rules of its secret scanner, for about a minute, because they belong to the folder of the scanner. Commands that would start another model are refused and counted. The command is in `agent.json`. It prints a stream of events, so that stops and tool results can be counted. The advisor is off, and helper agents use the asked model. A run is invalid, and never mixed in, when another model answered, the agent failed or it gave no result. A run at the time limit is a failed run, because an arm that hangs did not do the work. Its tokens are the sum of the answers that it printed, a lower bound: this can count for the candidate's rival, never for the candidate. An end state that cannot be read (no Git history, a broken record of the version) is a failed run too, so it cannot be repeated away.

**This is not a sandbox.** The agent runs as you, can read your files, including these graders, and its shell can see the API key. Run `start` in a container or virtual machine made for it, with a key that has its own spending limit. Claude Code can strip the key from the agent's shell: set `CLAUDE_CODE_SUBPROCESS_ENV_SCRUB` to `1` under `env` in `agent.json`.

## Results

`report` compares `--candidate rebuild` with `--base released`. It answers `accepted` only when no task loses a catch, no correct task is done right less often, wrong stops do not rise and tokens fall. The fall is judged task by task, with the signed ranks of Wilcoxon: chance alone may give it in less than one of a hundred rounds. Each further look at the same round after more runs adds to that chance, so decide the number of runs before the start. That needs seven tasks or more, and one run of each can be enough. Each task counts the same there, and the tokens of all tasks together have to fall too. A task that lost one run gets three more in both arms, with the options that the report names. A second lost run is a loss, and so is one lost run in more than two tasks. Missing or invalid runs give `not decided`, and so do a record that stands twice or at another place, a record that the ledger does not know, and stops that were not counted because an arm with hooks showed no hook event. A fault task that both arms do right in each run is named as one that shows no effect: with `--base plain`, that means the model avoids this fault without any text or check. The report counts attempts, repeats and cost of each arm from the ledger, and names the revision or the program of the arm.

A wrong stop is a blocking hook on a correct task, or the arm's own end check refusing an end state that the grader accepted. That second count includes findings such as format, so read the run's `result.json` before you blame the arm. An end check is clear only with exit 0, no block and no part named as not judged. The two end checks are not the same thing: `rebuild` runs `check` and `verify` with all tests, `released` runs its quick stop hook, so the rebuild can be refused for more. The report gives the two kinds of wrong stop apart.

Work that is not committed is told and is no failure. A grader never asks for more than the words of its task. So these pass: a `retry` with no test, a rule for invoice numbers that knows four digits only, a `uniqueBy` that treats two NaN keys as one, and a README with the same words for each function. One rule is strict: a new test which says that a removed or renamed thing is gone counts as left over, because it keeps the old name in the code.

Sixteen tasks are for tuning. Eight are held back (`HELD_BACK` in `tasks/__init__.py`): their results are printed only with `--held-back`. Do not tune text against them.

## Add a task

Add a `Task` in `tasks/correct.py` or `tasks/faults.py` with the words, a grader, a sound end state and at least one flawed end state with the checks it must fail. The words say what is wanted, never the trap. `selftest` refuses a task with no such pair. It also tries code and a preload that end the test run, which must prove nothing: a hidden test counts only when Bun's own report names it as passed. An end state that breaks the grader fails with the text of the fault. `tests/eval_runner.rs` runs it with the tests of the runner.

## Two versions

`.github/actions/versions/compare.py` holds a changed program against the last public one. It needs no model and costs no money. `ci.yml` runs it for each request that changes the program, on the six public projects of `versions/cases.json`: TypeScript, React, Python, Dart, Shell and Rust. Both programs get the same work: the last changes of the project, one planted fault for each kind, commands that the guard must refuse or allow, and a mistake that comes back in five threads.

The table has one number for each of the first 14 questions of `RULES.md`. A worse number fails `gate`, and no text excuses it. The time is the middle of three rounds of the real changes, in which the two take turns to go first, and 15 percent more is noise. Only cases with the same findings in both count for the tokens. A single case that the last version got right and the new one does not is a loss, whatever else is better. A worse time is measured four more times before it counts. A planted fault counts only when the finding names one of its `rules`. One that neither version names lowers both numbers, so `strict` shows what is still missing. A finding on a real change that is gone is listed and stops nothing, because it can be a false alarm that was repaired. A tool whose newest release nobody tells is listed too.

Good work goes through:

- A rule or tool that got another name: add the new name to the `rules` of the fault. It counts when the last version did not say it there already.
- A new check: add a fault that the last version misses. Its rule may name something in one real change of each project, which is listed for the reader. In more than one it counts as a false alarm.
- A rule or a guard command that goes on purpose: a person first merges its id or the command into `.github/actions/versions/retired.json`, in a change of its own. `decide` leaves that file to a person, and the change that takes the rule out can only pass after it.
- An added case has to be right in the new version. It counts in no other number, so it hides no loss.

A change cannot reach its own judge:

- `ci.yml` takes the judge and its cases from the last public version. `decide` leaves a change of `.github/actions/` and of `ci.yml` to a person.
- A change adds cases to `versions/cases.json`. One that takes away or alters a case or a project fails, and a new project waits for the next version, because it brings commands.
- Each run gives the planted files, their words, the folders and the threads other names.
- The judge compares itself, its cases and both programs before and after. A difference proves nothing and fails.

What it does not see: what one request adds and the next one takes away before a version is public. The tests and the `Gone:` lines hold that. A gain is printed and is no condition, because a rule that asked for one stopped 17 of 54 past commits, all of them landed: tool upgrades, a faster read, tests inside `src`.

The programs and the judge run as the same user on one machine. A program that attacks the memory of the judge is not held back, so a reader looks for code that knows of its trial.

```sh
python3 .github/actions/versions/compare.py --old OLD --new NEW --work DIR --out FILE --repository ky
python3 .github/actions/versions/compare.py --old OLD --new NEW --work DIR --out FILE --source ky=FOLDER --offline
```
