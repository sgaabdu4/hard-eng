# An environment picked by the event name is production only on the events that pick it (#1823)

Status: Complete

## Outcome + scope

The production rule reports no pull request finding for a job whose environment expression provably gives no production name on any event of the workflow that a pull request can start. Each other verdict stays as on the base. Non-goals: a new verdict on a push, a new refusal, a second reader of event tests, GitLab, the staging rule.
Journeys: N/A — no person uses a screen or a message channel here; `check` prints findings.

## Sources + coverage

Sources: issue #1823 (`issue.md`), read in full; the coordinator's builder brief and task message of 23 Dec 2026 (`brief.md`, `shared2.md`), read in full; the #1823 part of the private reproduction note, read in full.
Reviewer: a second reader read the sources and this plan. It found four faults that let a pull request pass or stay wrongly refused: other events that a pull request starts, a short production name, a name that goes on after its first line, and an arm in brackets. Each is repaired with a red test first. Its last comparison found one more, the events of a called workflow's caller, repaired in the same way.
Deliverables: None

- Issue, "A condition on `github.event_name` in the environment expression limits the events, as `push_only` already does for the job condition": In scope — A pull request finding goes away only where the expression provably gives no production on a pull request
- Issue, "The rule still refuses the reverse form, where a pull request picks production": In scope — An expression where a pull request picks production is still refused
- Issue, "and a push trigger that also admits other branches": In scope — A push trigger that admits other branches is still refused
- Issue, "Tests for both directions": In scope — Each row of the table has its stated result
- Task, "Reuse the reader of the job condition (`push_only`) instead of a second one": In scope — `push_only` alone decides whether a pull request event is ruled out
- Task, "What the reader cannot decide stays refused": In scope — An expression the reader cannot split keeps the verdict of the base
- Task, "no cell goes from refused to accepted except those where a pull request provably gives no production": In scope — Logic: a comparison of base and head over generated expressions finds no other change
- Task, "Write the closed table in the plan": In scope — Each row of the table has its stated result
- Rules, a push event that picks no production name is still reported (cells † below): Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); decider coordinator, 23 Dec 2026: only a pull request cell may go from refused to accepted
- Rules, the base accepts some cells that give production (cells ‡ below), as this reader lets a release ref test joined by `||`, and a limit it cannot read, pass: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md); decider coordinator, 23 Dec 2026

## Repository context

Owners: `.hooks/release_deploys.py`: `chosen` reads only the branch tests of the expression, `clause_ways` gives no limit for an event test, and `push_only` reads event tests for the job condition only. `github_hits` is the one place that keeps or drops the way "a pull request".
Same cause: `.hooks/release_staging.py` reads the job `if` for staging with exact pass forms and reads no environment expression, so it has no copy of this fault. `tests/test_production_conditions.py` lists known misses of the job condition reader (release ref joined by `||`); the ‡ cells are the same limit.
Single source: whether a condition rules out a pull request event has one owner, `push_only`. The name of a job's environment is read by `chosen` and by the new reader through one function. Searched `event_name` and `environment` in `.hooks`; no other reader of an environment expression.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner gave full authority for this backlog on 23 Dec 2026; the coordinator owns review, push and delivery.

### Facts that decide

1. The environment value is exactly one `${{ … }}`. Its `||` arms hold only `==` and `!=` tests (a context name against a quoted text or a name), joined by `&&`, `||` and brackets (no function call). An arm can end in `&& '<name>'`, or be one `'<name>'`; one pair of brackets can stand around such an arm. Anything else, also a name that goes on after its first line: not read.
2. For each arm that names production: the job conditions, the arm's tests, and the opposite of each earlier arm's tests (where those are one `&&` or one `||` chain) rule out each event of the workflow that a pull request can start, as `push_only` judges. Names that count as production here: `production`, `prod`, `prd`, `live`. An event context other than `github.event_name` makes the value not read.
3. A pull request can start each event but `push`, `workflow_dispatch`, `schedule`, `release` and `repository_dispatch`. A `workflow_call` workflow has the event name of its caller, so it counts as each request event and as one that no test names.
4. Fact 2 holds for each production arm → no pull request finding. Not read, or fact 2 fails → the verdict of the base.
5. A job condition that alone rules out `pull_request` and `pull_request_target` drops the finding, as on the base. A push verdict never changes.

### Table

Trigger columns: "develop" is `push: {branches: [main, develop]}`, "request" is `pull_request`. A workflow whose only trigger is a push to `main`, or `workflow_dispatch`, has no finding in any row. A workflow with several triggers gets the findings of each. "main" is the test `github.ref == 'refs/heads/main'`; `||` rows are written `(event || main)`. "unknown" is `vars.DEPLOY`. R = refused, a = accepted, \* = refused on the base and accepted now. † = refused although that push gives no production. ‡ = accepted although that trigger can give production.

| Event test | Join | `… && 'production' \|\| 'staging'`: develop | request | `… && 'staging' \|\| 'production'`: develop | request |
| --- | --- | --- | --- | --- | --- |
| `== 'push'` | alone | R | a\* | R† | R |
| `== 'push'` | `&&` main | a | a | R | R |
| `== 'push'` | `\|\|` main | a‡ | a | R† | R |
| `!= 'pull_request'` | alone | R | a\* | R† | R |
| `!= 'pull_request'` | `&&` main | a | a | R | R |
| `!= 'pull_request'` | `\|\|` main | a‡ | a | R† | R |
| `== 'pull_request'` | alone | R† | R | R | a\* |
| `== 'pull_request'` | `&&` main | a | a | R | R |
| `== 'pull_request'` | `\|\|` main | a | a‡ | R | a\* |
| `!= 'push'` | alone | R† | R | R | a\* |
| `!= 'push'` | `&&` main | a | a | R | R |
| `!= 'push'` | `\|\|` main | a | a‡ | R | a\* |
| unknown | alone | a‡ | a‡ | R | R |
| unknown | `&&` main | a | a | R | R |
| unknown | `\|\|` main | a‡ | a‡ | R | R |

With one more trigger that a pull request can start (`merge_group`, `pull_request_review`, `issue_comment`, `workflow_run`, `workflow_call` and others), each `!= 'pull_request'` row and each `== 'pull_request' && 'staging' || 'production'` row marked a\* stays R; `== 'push'` stays a\*.

Other forms: with a `pull_request_target` trigger, `!= 'pull_request'` rules out one of the two events only, so it stays refused; `== 'push'` rules out both. GitHub compares text with no regard to case, so the reader lowers the case of an event name before it judges.

## Acceptance + steps

- [x] Regression: an environment picked by the event name counted as production on a pull request (#1823) → `tests/test_production_environment.py::test_an_environment_expression_table`; fixed files `.hooks/release_deploys.py`
- [x] Each row of the table has its stated result, with the exact finding line → `tests/test_production_environment.py::test_an_environment_expression_table`
- [x] A pull request finding goes away only where the expression provably gives no production on a pull request, also with `pull_request_target`, a job condition and other spellings → `tests/test_production_environment.py::test_a_pull_request_that_provably_gives_no_production_passes`
- [x] Another event that a pull request can start must be ruled out too → `tests/test_production_environment.py::test_another_event_that_a_pull_request_can_start_must_be_ruled_out_too`
- [x] A called workflow counts as each event of its caller → `tests/test_production_environment.py::test_a_called_workflow_that_picks_production_on_a_caller_event_is_refused`
- [x] A short production name on a pull request stays refused → `tests/test_production_environment.py::test_a_short_production_name_on_a_pull_request_stays_refused`
- [x] A name that goes on after its first line stays refused → `tests/test_production_environment.py::test_a_name_that_goes_on_after_its_first_line_stays_refused`
- [x] An expression where a pull request picks production is still refused → `tests/test_production_environment.py::test_a_pull_request_that_may_give_production_is_refused`
- [x] A push trigger that admits other branches is still refused → `tests/test_production_environment.py::test_an_environment_expression_table`
- [x] An expression the reader cannot split keeps the verdict of the base → `tests/test_production_environment.py::test_a_pull_request_that_may_give_production_is_refused`
- [x] `push_only` alone decides whether a pull request event is ruled out → `tests/test_production_environment.py::test_an_environment_expression_table`
- [x] Logic: a comparison of base and head over generated expressions finds no other change → N/A — the base code is not in the test tree; the run and its counts go in Verification

## Baseline + execution

Result: Passed
Evidence: On the base 4707ee6db, `pytest -n 2` on the four test files that call the release reader: 604 passed, 1 failed (`test_a_reftable_clone_still_names_its_default_branch`: this machine's `git` rejects the option that the test uses; no file of this change).
Execution: One builder: this plan, a red test commit, the fix commit, then the static, quick and rest runs and the red proof.

## Risks + recovery

A false pass would let a pull request deploy to production. Guard: the reader accepts only the forms of fact 1, and each other form keeps the verdict of the base. Recovery: revert the fix commit.
The rule adds no refusal, so no project gets a new finding.

## ux_reference

N/A — nothing visible changes but the absence of one finding line.

## Verification

Result: Passed
Evidence: Red first: 15 failed and 20 passed on the unchanged code. The reader's faults: 13, then 2, then 6 failed before their fixes. After all fixes: the five release test files give 668 passed and the 1 baseline failure. A comparison of base and head, with its own evaluator of the expression, over 90,000 generated workflows, now also with a merge queue, `workflow_run`, `workflow_call`, `prod` and arms in brackets: 4,102 changed, each only by a dropped pull request finding with no production on any tried assignment; 0 new findings; 0 changed push findings. The same comparison with the first two pull request events only reports 171 unsound cases in 20,000, so it can fail. The rule reports 0 findings on this repository and on its two skill submodules, on base and head, and it adds no refusal.
Hook cost: `hook_work.py` on 24 Dec 2026, all five hook entries: no more imports, file opens, process starts or pattern compiles than `origin/develop`, and the CPU time is inside the control band.
Not run: an installed project.
E2E: N/A — no person takes a journey; the tests call the rule that `check` runs on real workflow text.
Real service: N/A — no outside service is called.
AI calls: N/A — no model or paid call.
Retro: A production rule read the job condition for event tests but not the environment expression, so a push-only production choice was refused → `tests/test_production_environment.py::test_an_environment_expression_table`. No rule text.

Delivery target: Merge
Delivery: Pending — required remote proof.
