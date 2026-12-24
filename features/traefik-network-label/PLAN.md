# The compose rule reports a fixed Traefik network label (#1837)

Status: Ready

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

- [ ] Regression: a compose file with no fixed names and the label `traefik.docker.network=appwrite` gives a finding that names the working value `${COMPOSE_PROJECT_NAME}_<network>`, and the same file with the project name in the label gives none → `tests/test_local_stack.py::test_a_fixed_traefik_network_label_fails_naming_the_working_value`; fixed file `.hooks/local_stack.py`
- [ ] Logic: (Proposal row, forms) the list form and the map form are read, quoted or not, also beside a kept fixed `name:`, and one finding names each fixed value one time → `tests/test_local_stack.py::test_each_form_of_a_fixed_traefik_network_label_is_read`
- [ ] Logic: (Proposal row, not judged) no finding for a value that holds a variable, for a comment line, or for a network that the compose file declares `external: true` → `tests/test_local_stack.py::test_a_traefik_label_that_needs_no_change_passes`
- [ ] Stated: the Appwrite script line of the rule text names the label → N/A — rule prose; no test can prove it.

## Baseline + execution

Result: Passed
Evidence: On the branch point, after `git submodule update --init` and `uv sync`, `uv run pytest` of `tests/test_local_stack.py`, `tests/test_local_stack_setup.py`, `tests/test_local_stack_pins.py` and `tests/test_env_config.py` gave 89 passed, exit 0.
Execution: One builder: the failing tests, then the fix.

## Risks + recovery

- Limit: the label is read one line at a time; a flow form such as `labels: [...]` or `labels: {...}` is not read.
- Limit: `external: true` is seen only in the compose file that holds the label.
- Limit: any value with `$` passes; the check does not judge what the variable holds.
- Risk: a project whose check passed before now fails until it edits the label. That is the asked result.
- Recovery: revert the commits of this branch.

## ux_reference

N/A — no screen changes; the change is one check finding and one line of rule text.

## Verification

Result: Pending
Evidence: Pending.
E2E: N/A — no user journey; the finding is covered by the tests above.
Real service: N/A — no outside service is called.
AI calls: N/A — none.

Delivery target: Merge
Delivery: Pending — required remote proof.
