# JavaScript typing-style gates keep every template rule

Status: Complete

## Outcome + scope

A JavaScript package's `typing-style` gate in `hard-eng.gates.json` could drop a template rule such as `--only=suspicious/noExplicitAny`, drop `--error-on-warnings` or narrow the `.` target, and no check refused it. Deno already refused this in `deno_test_guards.validate_deno_biome_typing`. That check moves to `untrusted_input.validate_biome_typing`, which takes each language's template rules from one table, `TYPING_RULES`, and now runs for JavaScript too. The same HE-NO-SWITCH-OFF rules hold for both: bare `biome lint`, every template `--only=` rule, `--error-on-warnings`, the `.` target, and no other flag; extra `--only=` rules stay allowed. The 35 JavaScript and 12 Deno typing-style gates of the installed projects on this Mac match their templates exactly, so none of them is refused; the update migration already adds the one rule added to the template later.
A second fault rides on this branch, a bug already on develop from #1229 (Refs #948): ship from another checkout prints `git switch <PR branch>`, and that step fails when another worktree holds the branch. Ship now names that worktree with `cd <path>` instead, and keeps `git switch` when no worktree holds it.
Journeys: N/A — no product user journey; this is a gate configuration check and a ship message.

## Sources + coverage

Sources: issue #1108 with its two comments, read in full, mechanisms 1 to 4 excluded by the coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)
Reviewer: N/A — one issue and its two comments, read in full; the ship fault comes from the coordinator's follow-up task, read in full
Deliverables: None

- Issue #1108 mechanism 5, a JavaScript typing-style gate that drops a template rule is refused, sharing the Deno check: In scope — A JavaScript typing-style gate keeps every template rule, the warnings flag and the whole-package target
- The coordinator's follow-up task, the printed `git switch` ship step fails when another worktree holds the PR branch: In scope — Ship names the worktree that holds the PR branch

## Repository context

Owners: `.hooks/untrusted_input.py` (`TYPING_RULES`, keyed by the package language with its display name, and `validate_biome_typing`, beside `CAST_RULE` and `strict_typing_rules`); `.hooks/deno_guards.py` (`validate_deno_command`, the per-gate command check that `gate_config.validate_gate` reaches for every language; it checks a typing-style gate before it splits on a `deno` executable, so `deno task biome lint src` cannot skip the check); `.hooks/deno_test_guards.py` (the old Deno-only check, removed); `.agents/skills/he/references/gates.md` (a Bun script no longer passes for a JavaScript `typing-style` gate); `.hooks/ship_actions.py` (`require_checkout`, shared by GitHub and GitLab ship, moved here from `shipping.py` beside `worktrees`, which it now reads, so `shipping.py` stays under 1,000 lines; both callers import it inside the ready check).
Same cause: N/A — the typing gate is a missing check: the Deno typing guard was never applied to JavaScript. The ship step is the only printed branch switch in `.hooks`; `live_change` and `debt_update` print `git switch --detach`, which another worktree cannot block.
Review declined: .hooks/shipping.py:865 .hooks/gitlab_ship.py:601 tests/test_shipping.py:58 ship ready resolves the local plan before the checkout check, so a base checkout without the branch's plan gets a plan error, not the worktree step :: the delivery-target refusal runs before any network call on purpose (`tests/test_shipping.py::test_configured_delivery_checks_refuse_merge_target` asserts no GitHub call); moving the plan check after the PR read broke that test and `test_deploy_readiness_requires_verifier_without_running_it` on #1229, where this same order was declined and accepted; a missing plan already says to check out the PR's head branch
Single source: `untrusted_input.TYPING_RULES` names the rules each language's typing-style gate must keep; the test reads the JavaScript template, so the table and the template cannot drift apart unseen.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator's task: "Give JavaScript typing-style gates the same HE-NO-SWITCH-OFF check, sharing that code: the template's `--only=` rules, `--error-on-warnings` and the `.` target stay."

## Acceptance + steps

- [x] A JavaScript typing-style gate keeps every template rule, the warnings flag and the whole-package target → `tests/test_untrusted_input.py::test_a_javascript_typing_style_gate_keeps_every_template_rule`
- [x] Ship names the worktree that holds the PR branch → `tests/test_ship_actions.py::test_ready_names_the_worktree_that_holds_the_pr_branch`

Estimated commits: 10 (the plan, the red test, the shared check, the review red case, its fix, the plan evidence, the guide wording, the ship plan rows, the ship red test, the ship fix).

## Baseline + execution

Result: Passed
Evidence: Base develop `710100a8b`. The red test fails on develop's code: the template command passes, then dropping `--only=suspicious/noVar` is not refused ("DID NOT RAISE", scratch log `red-1.log`). With the shared check it passes; the Deno guard tests keep their messages.
Execution: the task owner builds it alone; the plan, a red test commit, then the fix commit; focused tests, static checks, `hook_work.py`, `challenge --local` and the Complete check run at the end.

## Risks + recovery

A JavaScript project whose typing-style gate differs from the template now fails its gate check until the gate matches. The ship refusal reads `git worktree list` only on its refusal path. Recovery: revert the fix commit.

## ux_reference

N/A — no screen changes; Hard Eng has no app UI.

## Verification

Result: Passed
Evidence: `tests/test_untrusted_input.py`, `tests/test_deno_jscpd.py`, `tests/test_deno_guards.py` and `tests/test_typing_gate_migration.py`: 118 passed. `tests/test_tool_execution.py`, `tests/test_gate_tools.py` and `tests/test_runner.py`: one failure, a gate-tools fixture whose typing gate was a bare `biome lint`; the fixture now reads the template command, and `tests/test_gate_tools.py` passes (44 passed); the other two files had 187 passing tests. AGENTS.override.md asks for the new-project flows when check refuses a state it accepted before: each `release_canary.install_new` flow runs `setup.sh`, which writes the template command, so none reaches the refusal. Review round 1 found three faults, all fixed: a JavaScript typing gate run through `deno task` skipped the check (red case `deno task biome lint src` gave "DID NOT RAISE", scratch log `red-2.log`, now refused); the gates guide still said a Bun script passes; the language lookup ran for every gate role. Review round 2 found the guide still listed bare `deno` for JavaScript `typing-style`; it now says the bare template tool and flags (35,999 bytes, under the 36,000 cap). The ship fix: after the move, the ship test files gave 189 passed and only the new red test failed; with the fix, both ship tests and the GitLab ship test pass. Review round 3: the `cd` path was not shell-quoted, so a worktree path with a space broke the step; the test now runs the printed step from a path with a space (red: the branch read came back empty, scratch log `red-4.log`), and `shlex.quote` fixes it. Develop's #984 grew `tests/test_shipping.py` past 1,000 lines with this test, so the test moves to `tests/test_ship_actions.py`, beside `require_checkout`. The review, hook work and the Complete check run on the head of this plan; their results are in the PR.
E2E: N/A — a gate configuration check with no user journey; the test runs the real `gate_config.validate_gate` on the real template command.
Real service: N/A — the change calls no outside service.
AI calls: N/A — the change adds no AI call.
Retro: Escaped bug — the #1229 ship test moved the checkout away from the PR branch but never left the branch held by another worktree, so the tests gate missed a printed step that fails. The new ship test is that case: it fails on develop's code (prints `git switch feature/shipping`, scratch log `red-3b.log`).

Delivery target: Merge
Delivery: Pending — required remote proof.
