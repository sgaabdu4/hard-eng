# Pin every tool Hard Eng starts (issue 870)

Status: Complete

## Outcome + scope

Every scan tool Hard Eng starts runs one exact version from one table, so a tool release changes no result until a tested PR moves its pin. A daily scheduled job in Hard Eng's own repository reports each pinned tool that trails its newest stable release, and fails until a PR moves the pin or a dated hold names the reason, so each bump arrives as a PR whose tests prove it; PRs are not blocked by a new release. Runs make fewer network calls: no release lookup for a pinned tool. Non-goals: project toolchains that a project declares itself (Flutter, Dart, Deno, Node, Python, the project's own Poetry and package manager), which follow the project's own files; a bot that opens bump PRs; the Semgrep 1.188.0 parser bug, which waits for upstream (semgrep/semgrep#12131).

## Sources + coverage

Sources: issue 870, written by an agent, its suggestions taken as data, read in full; the maintainer's message of 2026-12-05 "can we fix all issues and prioritise 873 and remember Performance, speed, O(1), efficiency without regression  and hard eng is hard ofr a reason, also we need to do least number of calls for most effect and yes, file the semgrep bug report" read in full; the maintainer's earlier session words "It should call the pinned version" read in full. Issue 873, the first priority in that message, shipped first (PR 875, released in PR 876).
Reviewer: A second reader (Opus; the issue, both messages and this plan only) found: a failing pin gate would fail every PR on each tool release, the problem the issue reports, while the issue asks to "report"; a 14-day hold cannot cover an upstream bug of unknown length; `uv` and `agent-browser` had no row; no row kept a project's own tool version; "newest stable", "two days old", "trails" and the `PACKAGES` tools were undefined; the version test looped over the table, so a tool missing from it could not fail; no row named how calls are counted; the real-run pass rule passed on any result; the authority quote added words. Each is repaired below.
Deliverables: None

- Unpinned tools take a new release with no commit (issue 870 problem): In scope — Every tool in the table runs its exact version
- A bump arrives as a tested PR (issue 870 suggestion 2): In scope — The daily pin check fails for a trailing pin unless a hold names it
- Fix the Semgrep rule for 1.188.0 (issue 870 suggestion 3): Proposal — not built: the cause is a Semgrep parser bug that no rule change can repair; the pin stays until a release passes the hot-path test; yes — user, 2026-11-11 standing design authority
- Fewest calls (maintainer): In scope — A pinned tool needs no release lookup
- Speed without regression (maintainer): In scope — No hook gets slower
- A project's own tool version (preserved behavior): In scope — A version a project sets itself is kept

## Repository context

Owners: `.hooks/tool_setup.py` builds every scanner command (`managed_command`, `PINNED_SCANNERS`, `SCANNER_VERSIONS`), looks up and stores scanner versions (`pin_python_scanners`, `stored_scanner_versions`) and installs mise tools at `@latest` with a Bun minimum release age (`PACKAGES`, `bun_age`, `provision_batch`, `MISE_LATEST`); `.hooks/ci_jobs.py` `bootstrap_bun` looks up Bun releases in every CI job; `.hooks/ci_setup.py` writes the installed workflow's mise launcher (`@jdxcode/mise@latest`) and `uv@latest`; `.hooks/browser.py:277` installs `agent-browser@latest`; `.hooks/freshness.py` holds the release lookups (`npm_versions`, `pypi_releases`, `newer`) and the dated holds (`validate_holds`, 14 days at most) that the project `freshness` gate uses.
Same cause: the Semgrep 1.188.0 release reached every project on 2026-12-05 with no commit (PR 872 pinned Semgrep only). Every other tool in `MANAGED_PYTHON_SCANNERS`, `PACKAGES`, Skylos, mise and Bun has the same exposure.
Single source: one table, `TOOL_VERSIONS` in `.hooks/tool_setup.py`, replaces `PINNED_SCANNERS` and `SCANNER_VERSIONS`; every command builder and the pin check read it, and the holds sit beside it (`TOOL_HOLDS`). A Python table, not a data file, so no hook reads a file to start a tool. The release rules come from `.hooks/freshness.py`, the owner of "newest stable release" for the project `freshness` gate.

## Decisions + authorization

Blockers: None
Handoff: Approval
Decisions:
- Table: tool name → exact version, for every tool Hard Eng starts (issue title): the Python scanners in `MANAGED_PYTHON_SCANNERS` (Ruff, Pyrefly, Vulture, Semgrep, Zizmor, and Poetry when a gate runs it as a scanner) and Skylos; every `PACKAGES` entry (uv, gitleaks, osv-scanner, actionlint, shellcheck, trivy, k6 from GitHub releases through mise's `aqua:` backend; biome, typescript, @typescript/native-preview, fallow, dart-decimate, react-doctor, jscpd, @lhci/cli, agent-browser from npm; deno from mise's own backend); the mise launcher npm package; and Bun. First values: the newest stable release at least two days old on the build day, found by one real `tool-pins` run, except Semgrep at 1.187.0.
- Terms, from `freshness.py`: "stable" is a release with a plain version (`version_key(strict=True)`), not a pre-release and not yanked; "two days old" is published at least `RELEASE_AGE_SECONDS` before the run; "trails" is `newer(target, pinned)`.
- Commands: `uvx <tool>@<version>` with no `--exclude-newer` and no lookup; mise installs `<tool>@<version>` with no Bun minimum-age option; the installed workflow's launcher and `uv` use their pinned versions; `bootstrap_bun` prints the pinned Bun version with no release call. The version lookup and its stored file (`pin_python_scanners`, `stored_scanner_versions`, `scanner_store`, `SCANNER_VERSIONS`) are removed when nothing reads them.
- Pin check: `python3 .hooks/hard-eng.py tool-pins` looks up every table tool in parallel through the `freshness.py` lookups (PyPI, npm, GitHub releases for `aqua:` tools, and the mise and Bun releases), prints each trailing tool with its pinned and newest versions, and exits 1 when any trails without a hold. It runs in a new daily scheduled workflow, `.github/workflows/tool-pins.yml`, in Hard Eng's own repository only, on a GitHub-hosted runner (public repository), so a tool release never fails a PR; the red scheduled run reports it. Installed projects do not get the workflow: they cannot move Hard Eng's pins.
- Holds: `TOOL_HOLDS` beside the table, in the `freshness` hold form (`package`, `version`, `reason`, `until`) checked by `validate_holds`, 14 days at most. A hold excuses only the named newer version; a later release fails again. Semgrep starts with a hold for 1.188.0 that names semgrep/semgrep#12131; the pin moves when a release passes the hot-path test, and the hold is renewed by a PR until then.
- Calls: a check makes no release lookup for a tool (today: one PyPI lookup per Python scanner per day, and one Bun release lookup in each of 13 CI jobs). The pin check makes one lookup per pinned tool, in one CI job of Hard Eng's own repository.
- Projects that set a tool version themselves (a `uvx ruff@0.x` gate, a `bun@x` package manager) keep it; only `@latest` and bare tool names take the table.
Authority: The maintainer's words: "can we fix all issues" and "It should call the pinned version". Commits, push and the rebase merge into `develop` are covered by the standing approval to merge task PRs when green; the release follows the release rule.

## Acceptance + steps

- [x] Every tool in the table runs its exact version → new `tests/test_tool_pins.py::test_no_started_tool_takes_a_floating_version` lists every command Hard Eng builds to start a tool (each `MANAGED_PYTHON_SCANNERS` scanner and Skylos through `managed_command`, each `PACKAGES` install line through `provision_batch`, the installed workflow's launcher and `uv`, `browser.py`'s install and `bootstrap_bun`) and fails on `@latest`, a bare tool name, `--exclude-newer` or a version that differs from `TOOL_VERSIONS`; and `test_the_table_names_every_started_tool` fails when a `PACKAGES` or `MANAGED_PYTHON_SCANNERS` name has no table entry.
- [x] A pinned tool needs no release lookup → new `tests/test_tool_pins.py::test_a_check_makes_no_release_lookup` replaces `freshness.fetch_json`, `ci_jobs.bun_releases` and the uvx version call with functions that raise, then builds every command and runs `bootstrap_bun`; the existing lookup tests in `tests/test_tool_setup.py`, `tests/test_storage_hygiene.py` and `tests/test_bootstrap_bun.py` change to expect no lookup.
- [x] The daily pin check fails for a trailing pin unless a hold names it → new `tests/test_tool_pins.py::test_a_trailing_pin_fails_unless_held` with recorded lookups: a newer stable release exits 1 and names the tool; a pre-release, a yanked release or one younger than two days does not; a hold for that version exits 0; a later release exits 1 again; and `test_the_pin_check_runs_daily_in_this_repository_only` reads `.github/workflows/tool-pins.yml` (schedule, `tool-pins` command) and a fresh scaffold (no such workflow).
- [x] A version a project sets itself is kept → new `tests/test_tool_pins.py::test_a_project_tool_version_is_kept`: a `uvx ruff@0.6.0` gate and a `bun@1.1.0` package manager keep their versions.
- [x] The hot-path scan keeps every expected finding → existing `tests/test_hot_paths_reviewer_inputs.py::test_exact_reported_inputs_keep_all_expected_findings` passes.
- [x] No hook gets slower → existing `tests/test_gate_speed.py::test_stop_with_nothing_changed_loads_no_network_module` and `tests/test_gate_speed.py::test_a_session_start_config_load_makes_no_more_calls_than_before` pass; the table is a module constant, so importing `tool_setup` reads no new file.

## Baseline + execution

Result: Passed
Evidence: `python3 .hooks/hard-eng.py check --quick --base origin/develop --plan-stage Draft` on `fix/pin-every-tool` at develop acdf88a40 plus this plan (`--plan-stage Ready`): exit 0, "planning checks passed".
Execution: One builder (Claude implementation role, `sonnet`, from `.agents/models.json`) in a separate worktree on `fix/pin-every-tool`; then `challenge`; then CI as the full check. One PR, one release.

## Risks + recovery

A pin can lag a security fix in a tool → the pin check fails CI two days after each release, so the lag is at most one PR. A bad first table value can fail a gate → the first values are what runs today. Recovery: revert the PR.

## ux_reference

N/A — no screen; the change is tool versions and one gate.

## Verification

Result: Passed
Evidence: After review round 4 (clean), the full suite at the reviewed head: 10192 passed, exit 0. `tests/test_tool_pins.py` passes; each named test was written first and seen to fail on an import error (`tool_pins` missing). `test_a_check_makes_no_release_lookup` makes `freshness.fetch_json`, the uvx version call and every process start raise, builds every command and runs `bootstrap_bun`. All static checks print `failed: none`; `hot-paths` 0 findings.
E2E: N/A — no user journey; the tests build the real commands.
Real service: Passed — PyPI, npm and GitHub releases: one real `tool-pins` run on this branch at the final table looked up 27 tools and exited 0 with only the Semgrep hold; a second run with Ruff set one release back (0.17.5 against 0.17.6) exited 1 and named Ruff. A third run in a sparse checkout of `.hooks` on Python 3.12 exited 0. After review round 1, a real run exited 1 and named Fallow (3.53.0 had just turned two days old); with the pin moved to 3.53.0 it exited 0 with only the Semgrep hold.
Review round 1: repaired the local path in this plan; the warm-up marker now sits in the uv cache the scanner uses; only Hard Eng's own check step moves a uv pin; a pre-release ranks below its release (`freshness.version_key`), so a preview pin trails a stable release and a newer preview does not fail; a `bun@latest` manifest takes the pin; the canary's Bun and the GitLab mise launcher are pinned; the ignore-file judge runs the pinned Gitleaks; pruning keeps the two newest other installs, so checkouts on two Hard Eng revisions stop reinstalling; the npm latest-tag fallback, `lookup_url` and the duplicate uv fallback rewrite are removed; the concurrency group is per branch, so a run on a branch cannot cancel the default branch's report (zizmor requires a group).
Review round 2: a relative `UV_CACHE_DIR` becomes absolute in `scanner_uv_env`, so the warm-up and a package's gate share one cache; only `uv@latest` in a Hard Eng check step takes the pin, and an exact uv moves only in the template's docs-only step, so a project's own Hard Eng step keeps `uv@0.11.28`; pinned launchers live in `pinned-mise-launcher`, because released code keeps only npm's newest mise in `mise-launcher` and deleted the pin on each switch (the old folder stays for old revisions); the run group also names the event, so a manual run cannot cancel the daily one. A real `mise.run` install with `MISE_VERSION=v2026.12.2` printed `2026.12.2`.
Review declined: .hooks/ci_jobs.py:395 a project that edits the uv version inside the template's docs-only step, keeping its name, gets the table pin back on update :: that step is Hard Eng's generated step, found by the template's step name; its uv value is Hard Eng's pin, and moving it is how a pin change reaches installed projects; a project that wants its own uv renames the step, and `test_a_project_tool_version_is_kept` proves a renamed Hard Eng step keeps `uv@0.11.28`.
Limit: a customised workflow in the pre-template form (one step that installs and runs the tools itself) takes the uv pin once from `uv@latest` and keeps it; setup already prints that such a workflow needs the template's steps copied in.
Review declined: .hooks/ci_setup.py:164 .hooks/ci_setup.py:401 a Deno project with no runtime pin gets `deno@latest` in CI :: the plan's non-goals leave a project's own toolchain (Flutter, Dart, Deno, Node, Python) to the project's files, as `flutter@latest` and `dart@latest` are.
Review declined: .github/workflows/tool-pins.yml:6 tests/test_tool_pins.py:312 the manual trigger adds a second run mode :: it runs the same job on GitHub on demand; it is the only way to prove the new workflow on a GitHub runner on the release day and to confirm a pin PR turns the report green.
Review declined: .hooks/ci_setup.py:86 .github/hard-eng.yml:53 .github/hard-eng.yml:59 .github/hard-eng.yml:67 .github/hard-eng.yml:68 .github/hard-eng.yml:75 .github/workflows/hard-eng.yml:53 .github/workflows/hard-eng.yml:59 .github/workflows/hard-eng.yml:67 .github/workflows/hard-eng.yml:68 .github/workflows/hard-eng.yml:75 .github/workflows/hard-eng.yml:121 .github/workflows/hard-eng.yml:127 .github/workflows/hard-eng.yml:135 .github/workflows/hard-eng.yml:136 .github/workflows/hard-eng.yml:143 .github/workflows/canary.yml:102 .github/workflows/canary.yml:103 workflow pin values are literal copies of the table :: a workflow file cannot read the Python table; `test_no_started_tool_takes_a_floating_version` fails when any uv, mise or Bun value in the template, the own workflow or the canary differs from `TOOL_VERSIONS`, so a table-only bump cannot pass, and `migrate_tool_pins` moves installed workflows to the table.
Retro: The plan did not say how a preview-only pin (`tsgo`) or Stryker is pinned; Stryker joined the table, and a preview pin trails only a stable release. A pinned `uvx` scanner with dependencies fails offline when its cache is missing, so quick mode warms each new pin once.

Delivery target: Merge
Delivery: Pending — required remote proof.
