# The compose rule reports a fixed Traefik network label (#1837)

Status: Complete

## Outcome + scope

The Appwrite compose rule also reports a `traefik.docker.network` label with a fixed value, and names the value that works in each checkout. Non-goals: the Traefik constraint label, the other compose rules, and compose files that projects already have.
Journeys: N/A — a setup check prints one more finding; no app screen or message flow changes.

## Sources + coverage

Sources: issue #1837, read in full
Reviewer: N/A — one small source, the issue; no second reader read this plan. The review of the branch is owed.
Deliverables: None

- #1837, "The compose rule also reports a `traefik.docker.network=` label with a fixed value, and names the working value": In scope — gives a finding that names the working value `${COMPOSE_PROJECT_NAME}_<network>`
- #1837, "a compose file with no fixed names and with the fixed label gives a finding; the same file with the project name in the label gives none": In scope — the same file with the project name in the label gives none
- #1837, a network that is `external: true` is not reported for the label: In scope — for a network that the compose file declares `external: true`
- #1837, "or keeps a fixed name is not reported for the label": Proposal — the label of a network that keeps a fixed `name:` is reported too, because the same check refuses that `name:` line, so one run names both edits; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- The forms of a label: Proposal — the list form and the map form are both read, quoted or not, and one finding names each fixed value of a file one time; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- Values and lines that are not judged: Proposal — no finding for a value that holds a variable, or for a comment line; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- The rule text of the Appwrite script: Proposal — the line of `env-config.md` that lists what the compose file must hold also names the label; yes — user, handover prompt of 23 Dec 2026, section 2: "Decide design questions yourself."
- #1837, the Traefik constraint label is the same for each checkout: Later — coordinator — Authority: "Scope = user request + accepted constraints; preserve unrelated work." (AGENTS.md)

## Repository context

Owners: `.hooks/local_stack.py` (`_compose_findings`); `.agents/skills/he/references/env-config.md` (the Appwrite script line).
Same cause: the rule that removes fixed names left a label that holds the old network name. No earlier fix of this cause. Searched the compose file of the Appwrite 2.8.1 installer for other places that hold a network name: four `traefik.docker.network` labels, all read by this change. The constraint label does not hold a network name and stays open.
Single source: `_compose_findings` is the one owner of the compose rules; searched `.hooks`, `setup.py` and `release_canary.py` for another reader of compose labels and found none.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the owner's handover prompt of 23 Dec 2026: "Decide design questions yourself."

## Acceptance + steps

- [x] Regression: a compose file with no fixed names and the label `traefik.docker.network=appwrite` gives a finding that names the working value `${COMPOSE_PROJECT_NAME}_<network>`, and the same file with the project name in the label gives none → `tests/test_local_stack.py::test_a_fixed_traefik_network_label_fails_naming_the_working_value`; fixed file `.hooks/local_stack.py`
- [x] Logic: (Proposal row, forms) the list form and the map form are read, quoted or not, also beside a kept fixed `name:`, and one finding names each fixed value one time → `tests/test_local_stack.py::test_each_form_of_a_fixed_traefik_network_label_is_read`
- [x] Logic: (Proposal row, not judged) no finding for a value that holds a variable, for a comment line, or for a network that the compose file declares `external: true` → `tests/test_local_stack.py::test_a_traefik_label_that_needs_no_change_passes`
- [x] Stated: the Appwrite script line of the rule text names the label → N/A — rule prose; no test can prove it.
- [x] Logic: an agent case reads the label line of the rule text and leaves the answer to the judge (`traefik-network-label`) → `tests/test_agent_doc_cases.py::test_a_look_rule_answer_that_read_its_rule_is_left_to_the_judge`

## Baseline + execution

Result: Passed
Evidence: On the branch point, after `git submodule update --init` and `uv sync`, `uv run pytest` of `tests/test_local_stack.py`, `tests/test_local_stack_setup.py`, `tests/test_local_stack_pins.py` and `tests/test_env_config.py` gave 89 passed, exit 0.
Execution: One builder: the failing tests, then the fix.

## Risks + recovery

- Limit: the label is read one line at a time; a flow form such as `labels: [...]` or `labels: {...}` is not read.
- Limit: `external: true` is seen only in the compose file that holds the label.
- Limit: a network with the old form `external:` plus `name:` under it is not seen as external.
- Limit: any value with `$` passes; the check does not judge what the variable holds.
- Risk: a project whose check passed before now fails until it edits the label. That is the asked result.
- Recovery: revert the commits of this branch.

## ux_reference

N/A — no screen changes; the change is one check finding and one line of rule text.

## Verification

Result: Passed
Evidence: On the final code, with `CI=true`, the 24 test files that name the local stack, `env_config` or `env-config`, or check rule text, gave 1,213 passed and 1 failed; the failed one, `test_a_git_error_in_the_ignore_lookup_fails_check_with_a_plain_message`, fails in the same way on the branch point on that machine. The red proof found the Regression test red on the code before its fix. `check --static` and `--quick`: exit 0. `--shard rest`: 21 gates passed and only `source-freshness` failed, with HTTP 403 from the GitHub API on that machine.
Real tool: `docker compose config --no-interpolate` and the new reader were run on the same files. On 25 hand-made files they agree on 22. They differ on 3: the two flow forms of `labels` are not read, and a network with the old form `external:` plus `name:` under it is reported. They also agree on the compose file of the Appwrite 2.8.1 installer, as written and with its `container_name:` and fixed `name:` lines removed.
Hook work: `hook_work.py` printed `counts head <= base: yes` and `CPU difference inside the control band: yes` for stop, pre-push, session, guard and guard-sibling.
Review: the joined group goes through `challenge`. For the changed rule text, one new reader read the line and the code; its wording point is repaired. One new session each answered the same compose question from the old and from the new text. Both named the right label value; the old text gave no rule line for it, and that session said so, while the new text gave it directly.
Codex case: not run. The owner decided on 24 Dec 2026: 'No, test with Claude only'.
Not checked: the 504 itself on a real stack, other Appwrite releases, macOS, the whole test suite.
Judged case, 24 Dec 2026, on a machine with a signed-in Claude: `python tests/agent_checks.py --client claude --judge --judge-agent claude --case traefik-network-label` printed `PASS     traefik-network-label #1    agent and judge are both claude`. 
E2E: N/A — no user journey; the finding is covered by the tests above.
Real service: N/A — no outside service is called.
AI calls: N/A — none.
Retro: The fixed-name rule told a project to remove `name:` lines and did not look for other places that hold the old name → `tests/test_local_stack.py::test_a_fixed_traefik_network_label_fails_naming_the_working_value` now fails for that gap.

Delivery target: Merge
Delivery: Pending — required remote proof.
