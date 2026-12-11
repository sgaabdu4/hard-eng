# A changed line with a one-piece provider key is refused before the push

Status: Complete

## Outcome + scope

A changed line in any project file, tests included, that holds a provider secret value in one quoted piece is refused by the changed-line text rules, in the quick and the full check. Hard Eng's installed folders (`.hooks/`, `.agents/`, `.claude/`) are skipped, as the other changed-line rules skip them. The message names the file and the line, never the value, and shows the split form `"sk_" + "live_" + "..."`. GitHub push protection refuses such a value even when it is fake, after every local check has passed. A value split into parts passes; a line that only names a prefix with no value after it passes. Non-goals: lines that a branch adds and then removes before the push, and old lines.

## Sources + coverage

Sources: hard-eng issue #1128 (no comments), read in full
Reviewer: N/A — one source.
Deliverables: None

- A changed-line text rule refuses a string that starts with a provider key prefix, in any file, tests included: In scope — A changed line with a one-piece provider key is refused, with its place and the split form
- The message names the split form: In scope — A changed line with a one-piece provider key is refused, with its place and the split form
- The rule runs in the same pass as the other changed-line text rules, so it adds no process: In scope — The rule adds no import, process or pattern compile to a push with no changed line
- The split form passes: In scope — A split value and a bare prefix pass
- A prose line that only names the prefix passes: In scope — A split value and a bare prefix pass

## Repository context

Owners: `comments.validate_suppressions` reads the changed lines of the quick and the full check; `secret_text` holds the provider value forms and `one_piece_keys`, which keeps `comments.py` under the file length limit.
Same cause: Gitleaks 8.30.1 skips a fake key whose letters run in order, such as one that holds `abc`; push protection does not.
Single source: the rule builds its search from `SECRET_VALUE_RE`, which the env config check already uses, so a new provider form reaches both.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the owner's standing goal of 10 Dec: fix the open faults; Hard Eng is strict and catches a fault before the push.
Review declined: .hooks/comments.py:977 a plain-text fixture marked `-diff` in `.gitattributes` gives no changed lines, so a key in it is not scanned :: every changed-line rule reads the same lines, a text fixture marked as binary is rare, and the full secret scans still read the file; the owner's standing goal says "For challenging ignore stupid niche cases" (2026-12-10).
Review declined: .hooks/secret_text.py:348 OpenAI project keys (`sk-proj-`) are not among the provider forms :: the rule reuses the forms the env config check already knows, so a new provider form changes both checks in every project and needs its own change with false-positive checks of placeholder values; this plan's source names Stripe keys.

## Acceptance + steps

- [x] A changed line with a one-piece provider key is refused, with its place and the split form → `tests/test_key_literals.py::test_a_changed_line_with_a_one_piece_key_is_refused`: failed before the rule, passes after it.
- [x] A split value and a bare prefix pass → `tests/test_key_literals.py::test_a_split_value_and_a_bare_prefix_pass`: passes.
- [x] The full check refuses it too → `tests/test_key_literals.py::test_the_full_check_refuses_a_one_piece_key`: failed before the rule, passes after it.
- [x] A first push against the empty tree is scanned too → `tests/test_key_literals.py::test_a_first_push_against_the_empty_tree_refuses_a_one_piece_key`: failed while the scan ran only in the changed-line block, passes after it.
- [x] A key is named beside another refusal of the same change → `tests/test_key_literals.py::test_a_one_piece_key_is_named_beside_a_switch_off_in_the_same_change`: failed while the scan ran after the shared refusal, passes after it.
- [x] A change with no added line loads no key scan, even with a new empty file → `tests/test_key_literals.py::test_a_change_with_no_added_line_loads_no_key_scan`: failed while an empty new file counted as an added line, passes after it.
- [x] The key scan builds no pattern on a call → `tests/test_key_literals.py::test_the_key_scan_compiles_no_pattern`: failed while the scan built its pattern on each call (HE-HOT-PATH), passes after it.
- [x] A quoted private key header alone passes → `tests/test_key_literals.py::test_a_quoted_private_key_header_alone_passes`: failed while the header alone counted as a key, passes after it.
- [x] The rule adds no import, process or pattern compile to a push with no changed line → N/A — a measurement, not a test: `hook_work.py --base origin/develop` on an installed project, head 25890db: all four entries count no more than base, and CPU stays inside the control band. A first run found `comments.py` over the 1,000-line limit, which stopped the hooks early; the rule then moved to `secret_text.py`.

## Baseline + execution

Result: Passed
Evidence: 2026-12-11, origin/develop fce86eb42: release PR 1155 passed all its CI checks, and the Complete check passed on its branch.
Execution: The task owner, this session.

## Risks + recovery

A test that needs a whole key form writes it in parts. A key that a branch adds and later removes is not in the diff, so push protection may still refuse that push; the repair is the history rewrite it needs today. Undo: revert the commits.

## ux_reference

N/A — no visible UI; a changed-line text rule.

## Verification

Result: Passed
Evidence: 2026-12-11, head dfb33708b: `tests/test_key_literals.py`, `tests/test_release_push_trigger.py`, `tests/test_ci_setup.py` and the two other test files that name the command guard or the secret text rules: 338 passed.
E2E: N/A — a text rule, proved by tests that run the quick and the full check on a real Git repository.
Real service: N/A — no outside service is called.
AI calls: N/A — no AI call.
Retro: no repeat failure; a Hard Eng push of 99 commits failed at GitHub push protection after every local check, which this rule finds first.
Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to develop.
