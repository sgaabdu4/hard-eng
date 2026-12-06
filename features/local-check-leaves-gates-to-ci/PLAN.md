# Local check leaves the full gates to CI

Status: Complete

## Outcome + scope

When a project's remote base leaves the push check to CI, a local full `check` on the Mac runs every gate except the three heavy roles (`tests`, `security`, `performance`), which run in CI on the PR; a new `--full` flag keeps the old whole local run. Non-goals: a queue, a limit or a load check on the Mac; any change to what CI runs; any change to the merge rule (ship still waits for `shipping.checks`).

## Sources + coverage

Sources: the maintainer's session messages of 2026-12-05, "Can we skip running on this mac and use CI" read in full; "Whats causing so much load?" read in full; "Yes please, let's prioritise it because I can't push anything for my Mac because this stupid thing keeps on happening, which is really frustrating." read in full; "Okay figire out the issue and fix pls.. we can't have this happening all the time and loading my macbook and also I thought [client project] has ci enabled?" read in full (the client name is removed for publication privacy)
Reviewer: A second reader (Opus, the four messages and this plan only) found: the narrowing to "ci" projects was not stated; message 2, "prioritise" and "loading my macbook" had no row; no row measured the load; the client project row named a probe that Verification lacked; `proven_elsewhere` does not reuse the recorded pass; a push still runs mutation under "ci". Each is repaired in this plan; the priority is an order, not a behavior, so it sits in Execution (next Hard Eng branch after the release of PRs 872 and 869).
Deliverables: None

- Full checks off the Mac ("skip running on this mac and use CI"): In scope — runs every gate except roles `tests`, `security` and `performance`
- Projects whose base says "local": Proposal — they keep the whole local run in this change, because step 2 first needs each project's CI runner and the cost of hosted minutes; yes — user, 2026-11-11 standing design authority ("This codebase is yours: what it's for and how it's built are your call")
- Cause of the load ("Whats causing so much load?"): In scope — The dropped gates hold most of the check time
- Mac load ("loading my macbook"): In scope — The dropped gates hold most of the check time
- Pushes ("I can't push anything for my Mac"): In scope — A push under a CI-owned base runs only the commit secret scan
- Not every time ("we can't have this happening all the time"): In scope — runs every gate except roles `tests`, `security` and `performance`
- The named client project's CI ("I thought [client project] has ci enabled?"): In scope — The rule reaches both CI-owned projects

## Repository context

Owners: `.hooks/gate_runner.py` `check` (lines 716-810) runs every local and CI check; `.hooks/ship_actions.py` `base_leaves_checks_to_ci` (line 530) reads the remote base policy for pre-push; `.hooks/ci_jobs.py` `load_checked_policy` (line 433) refuses "ci" without the secret scan and a PR workflow; `.hooks/process_group.py` `record_pass` records a pass that `spared()` (`.hooks/push_text.py:107`) reuses for a push; `.hooks/change_size.py:868` `plan_skips` fails a run whose own test reports show a plan test as skipped, so a run without the tests gate has no report to fail on and CI's check proves the plan tests; `.agents/skills/he-ship/references/checks.md:34` documents `pre_push_checks`.
Same cause: Evidence 2026-12-05 01:45-02:05Z: load average 145-153 on 16 cores, 18 semgrep-core and about 25 `hard-eng.py check` processes; 6 builder `check --plan-stage Complete` runs (11 to 57 min, attempts up to 7), pushes a minor share. Earlier fix of the same cause: `pre_push_checks: "ci"` (pushes only; helped Hard Eng, not projects left at "local"). Share of the dropped gates (recorded gate times, median of recent passes, 2026-12-05; sums of gate seconds, not CPU time): the GitHub CI-owned project, heavy 1,402 s of 2,110 s (66%); the GitLab CI-owned project, heavy 251 s of 291 s (86%). Where their CI runs: the GitHub project on a self-hosted mini PC (`CI_RUNS_ON`), the GitLab project on GitLab's shared runners (no job tags, Docker images, no runner on this Mac); so the dropped gates leave this Mac. Other places: the Semgrep timeout retry (`gate_runner.py:499-523`, up to 3 scans) multiplies work under load; kept, because it fails when a file is never analysed.
Single source: the "CI owns the full check" decision stays in `base_leaves_checks_to_ci`; the local check calls it, with no second reading of the policy.

## Decisions + authorization

Blockers: None
Handoff: Approval
Review declined: tests/agent_checks.py:774 no judged case runs the local Complete check on a CI-owned base :: the split is made by `check` itself, not by the agent following the text, and the real `check` runs in `tests/test_gate_runner_ci_owned.py` prove it; the judged runs read the changed sentences; a judged build on a CI-owned base needs the secret history gate, a PR workflow and the hot-path scan inside the network-free sandbox, where the hot-path scan cannot download Semgrep (both clients stopped there in `continue-approved`). Stated limit.
Review declined: .hooks/gate_runner.py:762 the remote lookup runs even when no selected gate would be left to CI :: it is one `git ls-remote` call per local check, and a run with nothing to leave prints nothing and records no full pass; under "ci" nothing reads that pass, so skipping the call saves seconds and adds a second selection path.
Decisions:
- Trigger: not in CI, no `--shard`, no `--quick`, no `--full`, and `base_leaves_checks_to_ci` is true. Then `check` drops the gates with role `tests`, `security` or `performance`, records no full pass, and prints one line that names the dropped gates and says CI runs them on the PR.
- Why those three: the 2026-12-05 evidence names Semgrep and the test workers as the load. Semgrep runs in the `security` gate in every template; `tests` and `performance` run the test suites (`bun run test:coverage` and `bun run test:performance` in the JavaScript template). Build step 1 confirms where the hot-path Semgrep rules run (`.hooks/hot_paths.py`) and adds that place if it is not one of the three. A quick run (`QUICK_ROLES`) drops the tests gate entirely, so `quick=True` is not used: format, lint, types, complexity, dead code, duplicates, dependencies, secrets, workflows and the setting judges stay local and catch their faults in seconds, not after a CI queue.
- Offline or an unreadable remote base: `base_leaves_checks_to_ci` returns False, so the whole local run happens.
- `--full` exists to reproduce a red CI gate on the Mac.
- Builders keep running the focused tests of their change by hand, as AGENTS.md asks.
- Step 2 (later, its own plan): projects on "local" and the push mutation default. It needs each project's CI runner first: CI on this Mac moves no load off it, and GitHub-hosted minutes on a private repository cost money, which is the maintainer's call. Six of the 12 "local" projects have no Hard Eng workflow yet. Authority: the standing design authority (2026-11-11, Hard Eng design is Claude's call) for the split; the money part goes to the maintainer.
- Rule text: `.agents/skills/he-ship/references/checks.md:34`, `.agents/skills/he/references/plan-checks.md` and `.agents/skills/he-build/SKILL.md` say that under a CI-owned base the local Complete check leaves those three roles to CI, and the PR's CI run is the full-check proof. Reader runs before the first review.
- A Complete plan's Verification names the CI run as the full-check proof, as `features/pin-semgrep/PLAN.md` and `features/sentry-per-environment/PLAN.md` did.
Authority: the maintainer asked for this fix in the session ("Okay figire out the issue and fix pls"); the release follows the release cadence rule.

## Acceptance + steps

- [x] A local `check --plan-stage Complete` under a CI-owned remote base runs every gate except roles `tests`, `security` and `performance`, records no full pass, and prints the CI line → `tests/test_gate_runner_ci_owned.py::test_a_local_complete_check_leaves_the_heavy_gates_to_ci` (new).
- [x] A push under a CI-owned base runs only the commit secret scan, plus the quick check and the mutation report when `pre_push_mutation_seconds` is above 0 (default 120, `.hooks/shipping.py:353`) → `tests/test_push_check.py::test_a_base_that_leaves_checks_to_ci_runs_only_the_secret_scan_with_mutation_on` (superseded by `features/next-wave/PLAN.md`: the push now runs only the scan, and CI prints the report); the push mutation default is step 2.
- [x] The same check with `--full` runs every gate → `tests/test_gate_runner_ci_owned.py::test_full_runs_every_gate_under_a_ci_owned_base` (new).
- [x] A base that says "local", or a branch that switches itself to "ci", still runs the full local check → `tests/test_gate_runner_ci_owned.py::test_a_branch_cannot_switch_its_own_check_to_ci` (new).
- [x] CI and `--shard` runs are unchanged → existing `tests/test_shard_local.py::test_only_a_merge_inside_the_workflow_skips_the_workflow_check` and `tests/test_gate_runner_ci_owned.py::test_a_ci_run_under_a_ci_owned_base_runs_every_gate` (new) pass.
- [x] The dropped gates hold most of the check time → the recorded gate times of the two CI-owned projects give the share of `tests`, `security` and `performance` in a full check, written in Verification; `tests/test_gate_runner_ci_owned.py::test_a_ci_owned_local_check_starts_no_heavy_gate` counts the gates started.
- [x] The rule reaches both CI-owned projects → N/A — no test can hold private project copies; a read-only probe of `ci_check_gap` and `base_leaves_checks_to_ci` on a copy of each at its base branch is written in Verification.
- [x] A Fallow gate that reads coverage leaves with the tests gate, because it would read old or missing coverage → `tests/test_gate_runner_ci_owned.py::test_a_gate_that_reads_coverage_is_left_to_ci_with_the_tests` (new).
- [x] The mutation baseline still needs every gate to pass before it mutates → `tests/test_ship_actions.py::test_the_mutation_baseline_runs_every_gate_even_when_ci_owns_the_full_check` (new).
- [x] An offline or unreadable remote base, or a clone whose push URL is `no-push` (the Mac canary's installed clone), runs the whole local check → `tests/test_gate_runner_ci_owned.py::test_an_unreadable_remote_base_runs_the_whole_check` (new, two forms).
- [x] The rule text says what the local Complete check leaves to CI → `tests/test_skill_links.py::test_documented_commands_and_flags_exist` passes with `--full` documented, and every other test found by searching `tests/` for each edited file's path passes.
- [x] No hook gets slower: session start and Stop load no new module → existing `tests/test_gate_speed.py::test_stop_with_nothing_changed_loads_no_network_module` and `tests/test_gate_speed.py::test_a_session_start_config_load_makes_no_more_calls_than_before` pass.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --quick --base origin/develop --plan-stage Draft` on this branch at develop c9f314d4a plus this plan: exit 0, quick gates and secret scans pass.
Execution: Next Hard Eng branch after the release of PRs 872 and 869, as the maintainer asked ("let's prioritise it"). One builder after the plan is Ready, on `fix/local-check-leaves-gates-to-ci`; then `challenge`; CI as the full check.

## Risks + recovery

A builder trusts a local quick pass and a CI gate fails later → ship's merge stage still waits for `shipping.checks`, so nothing merges red; the cost is one more CI round. Recovery: `--full`, or revert the commit.

## ux_reference

N/A — no screen; the change is a check's scope and one printed line.

## Verification

Result: Passed
Evidence: Builder run and the maintainer's session, 2026-12-05. Reader: two passes by a new Opus reader over every changed rule sentence; pass 1 found undefined terms ("CI-owned base", "promotion commit"), old neighbour sentences that clashed ("Ordinary `check` (including pre-push/CI) runs every gate", "Pre-push repeats that gate"), the missing GitLab limit and a coordinator rule that forbade the merge it then asked for; pass 2 found three sentences to reread and a push missing in `checks.md`; each was reworded (commit 03f506269 and its parent). Judged cases at the final text, 2026-12-05 (`tests/agent_checks.py --judge`, Claude claude-opus-5-5 and Codex gpt-6-astra): `delivery-promotion` PASS on both; its fixture is the builder's finished, pushed branch with a green PR, and the prompt names no action. Before the last rewording of `checks.md` ("with those words quoted in `Authority:`"), Claude and, in an earlier run, Codex wrote their own summary in `Authority:` and failed. `builder-target` (new: a builder told "Do not merge" for a change the user wants merged) PASS on both. Control runs on the base text (`--source origin/develop`, Claude): both cases PASS too, so they prove the new text keeps the behavior, not that it causes it; the real failures came from briefs that said only "do not merge", which a fair case cannot pose. In this plan they count only as reading the local-check sentences: each of the four runs read `he-build/SKILL.md`, `plan-checks.md` and `he-ship/references/checks.md` (their events name each file), and none ran on a CI-owned base. `continue-approved` was not used as proof: both clients stopped at the hot-path scan, which cannot download Semgrep in the network-free sandbox, and its fixture has no CI-owned base. 345 passed in every test file that reads an edited rule file. The whole full check runs in CI on the PR: with this change a local Complete check under a CI-owned base leaves the heavy gates to CI by design.
- Build step 1: the hot-path Semgrep rules join a scan only inside a `security` gate (`semgrep_options`), and the `hot-paths` command is its own entry; no other place in a full local check runs them, so the dropped set stays `tests`, `security` and `performance`.
- Red first: `tests/test_gate_runner_ci_owned.py` on the hooks of the base commit fails all 6 tests: no CI line was printed, the marker gates still started, and `--full` was an unknown option. The CI-run and unreadable-remote tests fail only at their control step, because "runs every gate" already held on the base.
- Green: the same 6 tests pass on the change; 1,042 focused tests pass (the new file, push check, shard, gate speed, skill links, plan, scaffold and every test that names an edited file).
- Each test runs the real `check` entry on a fixture repository with a real remote; the `tests` and `security` marker gates have no valid report, so the full-run tests count started gates from the `CHECK` lines, and the pass and record tests use the `performance` gate.
- Share of the dropped gates: see Repository context (66% and 86% of gate seconds).
- Fallow: the test reads the Fallow gate of the shipped JavaScript template, so it uses the form `check` accepts; it fails when the Fallow rule is removed and passes with it. Every valid Fallow gate checks health, and the scheduler already counts each one as a coverage reader (`gate_schedule.reads_coverage`), so each Fallow gate leaves with the tests gate (`gate_schedule.left_to_ci`, beside that rule). The new test fails on the builder's commit (the health gate was kept) and passes after.
- Cost: the new test file takes about 40 s on parallel workers; each real `check` run spends 18 to 30 s, mostly where mise prepares gitleaks, actionlint and uv; the secrets-history role needs the real `gitleaks git .` command, so a tool-free gate is refused.
- Callers that read exit 0 as a whole pass: the mutation baseline in `ship_actions.mutate` now runs `check --full` (the new test fails without the flag and passes with it). The Mac canary's installed clone has the push URL `no-push`, so the remote lookup fails and its check runs every gate (the `release-canary-no-push` form of the unreadable-remote test). The push mutation precheck runs `check --quick`, which this change does not touch.
- Local `check --static` still runs the `security` gate, because static counts as quick.
- Reach probe, 2026-12-05, read-only, on a copy of each CI-owned project at its base branch: `ci_check_gap` gives no gap for both; `base_leaves_checks_to_ci` is True for both. A copy 4,684 commits behind read "local", so the probe used a current copy.
- Limit: the remote lookup runs inside the check lock; a hung network holds it up to the git timeouts (about 150 s) for other checks in the same checkout, then the whole check runs.
E2E: N/A — no user journey; the tests run the real `check` entry with a fixture repository.
Real service: Passed — the real GitHub and GitLab remotes of the two CI-owned projects: the reach probe ran `base_leaves_checks_to_ci`, which reads each remote base branch through git, on 2026-12-05; it returned True for both.
Retro: The load came from builder Complete checks, not pushes; my first draft blamed pushes and a client's "local" setting, which a probe on a current copy disproved (a stale copy 4,684 commits behind had read "local") → probe a copy at the base branch before naming a project's setting. A quick run keeps no tests at all, so the first trigger design would have run no tests → read `QUICK_ROLES` before reusing a mode. The builder left two callers that read a pass as whole and a Fallow gate on stale coverage → the mutation baseline passes `--full`, and Fallow gates leave with the tests gate, each with a red-first test. Review round 1 found a Fallow test that used a gate form validation rejects → a test example must pass the same validation as a real gate.

Delivery target: Merge
Delivery: Pending — required remote proof.
