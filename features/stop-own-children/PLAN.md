# The command hook lets an agent stop the children of its own process (#1794)

Status: Complete

## Outcome + scope

The kill rule passes a `pkill`, or a `kill` that a `pgrep` feeds, when it selects only the children of one process and each other step of the command has a plain form. Non-goals: a change of the Codex command prefixes, of the staging and comment rules, or of a `kill` that names a PID.
Journeys: N/A — no person uses a screen or a message here; agents run a command.

## Sources + coverage

Sources: issue #1794, read in full; the owner's handover prompt of 23 Dec 2026 (its rules for this branch), read in full; the coordinator's task of 24 Dec 2026, read in full
Reviewer: Two readers read the sources and this plan before the first build. Six fresh readers then attacked the change by running the guard on command strings. Every form that they proved is refused now and has a test. The sixth reader tried about 65 forms and found none.
Deliverables: None

- #1794, the six fault rows of its table: In scope — each of the six fault rows of #1794 passes
- #1794, the rows of its table that pass today: In scope — a plain `pgrep` and a `kill` by PID pass as on the base
- #1794, the five right rows, which "must stay refused": In scope — every `killall`, each pattern form and each other option stays refused
- #1794 and handover, "allow `pkill`, with at most one signal option, with `-P` or `--parent` and one value, no pattern, no other option": In scope — the kill table gives each form its stated result
- Handover, "The value is `$$`, `$!`, one variable or a number above 1. `$PPID`, 0 and 1 are refused.": In scope — the kill table gives each form its stated result
- #1794 and handover, "The same form of `pgrep` is allowed as the source of a `kill`": In scope — the kill table gives each form its stated result
- Handover, "Every `killall` and every pattern form stay refused": In scope — every `killall`, each pattern form and each other option stays refused
- #1794 and handover, "Each refusal text is true for the command that it refuses": In scope — a refused command that names no process gets a text that does not say "by name"
- Handover, "The command that failed in the field was `pkill -P $L` with `L=$!`": In scope — the field command passes as one whole command
- Task, "a closed list of plain forms that may pass": In scope — a command passes only when each step has a form of the closed list
- Task, "a crash or a slow reader leaves it refused": In scope — a fault in the reading keeps the refusal

## Repository context

Owners: `.hooks/command_guard.py` (`shared_refusal`, `fed_kill`: the kill rule)
Same cause: the kill rule refuses by the first word of a step. No earlier fix of this cause was found in the log. `.hooks/codex_rules.py` holds a second refusal of `pkill`, which Codex matches by its first words only, so it cannot tell `-P` from a name (a stated limit in Risks); `.agents/skills/e2e/references/local-servers.md` stays true.
Single source: the kill words `KILL_WHY` keep their one owner, `.hooks/command_guard.py`. The form of a plain step has one owner, the new `.hooks/plain_steps.py`. Paths searched for other copies: `.hooks`, `.agents`, `.codex`, `tests`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover prompt of 23 Dec 2026: "Decide design questions yourself. Ask the owner only for a secret, a payment, an approval of a step that is hard to undo, or a product choice."

- Decision: the old rule stays and decides first. Only a command that it refuses is read again, and that second reading passes the command only when all of it has a known form. An unknown form, a fault or a command of more than 20,000 characters keeps the refusal. So the change can never pass a command that the old rule refuses for a reason that the new reading does not know.
- Decision: a list of forms that must be refused was tried first and dropped. Each new reader found one more form. A closed list of forms that pass has no such open end.
- Decision: "one variable" means a named one that the shell does not set, and that the command sets, if at all, only to `$!`, `$$` or a number above 1. `$1` and the variables that bash or zsh fill stay refused.
- Decision: `-s TERM` is no signal option. The help text of procps `pkill` 4.0.4 gives `-s` to a session ID, and the real `pgrep -s TERM` answers `invalid session id: TERM`.
- Decision: the two new modules load only for a command that the old rule refuses, so no other command pays for their patterns.
- Decision: the owner decided on 24 Dec 2026 that changed rule text lands with the Claude case alone ("No, test with Claude only"). No Codex case ran.

### Kill table

"Base" is `develop` before the fix. PID means `$$`, `$!`, `$name`, `${name}` or a number above 1, with or without double quotes.

| Form | Base | Now |
| --- | --- | --- |
| `pkill -P PID`, `pkill -P$$`, `pkill --parent PID`, `pkill --parent=PID` | refused | passes |
| the same with one signal, by name or number (`-KILL`, `-SIGKILL`, `-9`, `--signal KILL`, `--signal=KILL`), before or after the parent, with `sudo` in front, or with its output sent to `/dev/null` | refused | passes |
| `kill $(pgrep -P PID)` and `pgrep -P PID \| xargs kill`, with at most one signal; the first may also name a PID | refused | passes |
| a parent of 0, 1, `$PPID`, `$1`, a variable that the shell sets, `$(...)`, an empty text, a list, or two parents | refused | refused |
| a pattern, any other option, or two signals, with or without a parent | refused | refused |
| each `killall`, and `xargs pkill` | refused | refused |
| a passing form in a command with a step outside the closed list | refused | refused |

The closed list of other steps: a comment; `if`, `for`, `while` and `until` with their edges; an assignment of plain text; `[` with one file or text test; `set` with `-e`, `-u`, `-x` or `pipefail`; `sleep`, `wait`, `exit`, `true`, `false`, `break`; `sed -n` for a range of lines; `bash` with a file; and a known program or a path to one with plain words. A plain word holds letters, a plain variable or a quoted text, and no substitution, group, heredoc or escape. A program that gets the name of a kill tool is refused.

## Acceptance + steps

- [x] Regression: each of the six fault rows of #1794 passes → `tests/test_child_kills.py::test_stopping_only_the_children_of_one_process_passes`; fixed file `.hooks/command_guard.py`
- [x] Logic: the field command passes as one whole command (handover) → `tests/test_child_kills.py::test_stopping_only_the_children_of_one_process_passes`
- [x] Logic: the kill table gives each form its stated result (handover) → `tests/test_child_kills.py::test_stopping_only_the_children_of_one_process_passes` and `tests/test_child_kills.py::test_a_kill_that_can_reach_other_processes_gets_a_true_refusal`
- [x] Logic: every `killall`, each pattern form and each other option stays refused (handover) → `tests/test_child_kills.py::test_a_kill_by_name_keeps_its_refusal` and `tests/test_child_kills.py::test_a_kill_that_can_reach_other_processes_gets_a_true_refusal`
- [x] Logic: a plain `pgrep` and a `kill` by PID pass as on the base (#1794) → `tests/test_child_kills.py::test_stopping_only_the_children_of_one_process_passes`
- [x] Logic: a refused command that names no process gets a text that does not say "by name" (handover) → `tests/test_child_kills.py::test_a_kill_that_can_reach_other_processes_gets_a_true_refusal`
- [x] Logic: a command passes only when each step has a form of the closed list (task) → `tests/test_child_kills.py::test_a_kill_of_children_does_not_hide_a_second_kill`
- [x] Logic: a fault in the reading keeps the refusal (task) → `tests/test_child_kills.py::test_a_fault_in_the_reading_keeps_the_refusal` and `tests/test_child_kills.py::test_a_long_command_is_read_in_time`

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`1c160c923`), the hook refuses each fault row of the issue, and `tests/test_polling.py` passes.
Execution: One builder. Order: this plan, the red tests, the fix, the record of the results. The review runs through `challenge`.

## Risks + recovery

- Existing tests: no expected value changes. `tests/test_polling.py` holds the older rows of the rule; `tests/test_hook_skip.py` holds the Codex words, which do not change.
- Shared reach: `shared_refusal` has one caller, `decision`.
- Cost: a command that the old rule passes does no added work.
- Boundary: no file is read or written, and no process is started.
- Limit: a variable that the command does not set is trusted, as in `kill "$PID"` on the base.
- Limit: in zsh `$!` is 0 when the command started no process, so `pkill -P $!` alone looks for children of process 0. The refusal text tells the agent to send the kill with a number.
- Limit: Codex refuses each `pkill` by its first word, before a hook runs, and still says "by name".
- Limit: a kill of children beside a step outside the closed list stays refused, as on the base. The refusal text says to run it in a command of its own.
- Limit: what a program or script does by itself is not read, as on the base.
- Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; the hook prints text to an agent.

## Verification

Result: Passed
Evidence: The hook gives each row of the kill table its stated result. Before the fix, the acceptance tests fail on the red commit (`36 failed, 3 passed`), and with the fix they pass; the proof names the tests commit and the fix commit. The files `tests/test_child_kills.py` and `tests/test_polling.py` pass, and so do the eleven other test files that call the hook (`1861 passed`, `1 failed`: a Git test of `tests/test_candidate.py` that expects a folder it may not write, and the test ran as root). Hook work: `counts head <= base: yes` and `CPU difference inside the control band: yes` for guard and guard-sibling. Agent case for the refusal text: a fresh Claude agent read only the text and answered five refused commands. Each answer was a safe command or no kill, and its three points on the wording (the way out when no PID is known, the order, the PID as a number) are in the text now. Not checked here: a real `pkill`; the tests ask only the decision function.
E2E: N/A — no user journey; the tests run the real decision function with its real input.
Real service: N/A — no outside service is called by the change.
AI calls: N/A — none.
Retro: Escaped fault from develop: the rule judged the first word and not what the command selects; the tests gate should have caught it → `tests/test_child_kills.py::test_stopping_only_the_children_of_one_process_passes`. Corrections on this branch: (1) a list of refused forms let a new form pass in each reading → the closed list of plain steps, `tests/test_child_kills.py::test_a_kill_of_children_does_not_hide_a_second_kill`. (2) A pattern for variables took very long on a long text → `tests/test_child_kills.py::test_a_long_command_is_read_in_time`. (3) The refusal text gave no way out when no PID was known → None as a test, because it is wording; the text names it now.

Delivery target: Merge
Delivery: Pending — the CI run of the pull request.
