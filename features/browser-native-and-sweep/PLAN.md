# Launch native agent-browser directly and sweep stale browser namespaces

Status: Ready

## Outcome + scope

Fix the root causes left open in #1130 and #974 without touching `.hooks/browser.py` or `.agents/skills/e2e/SKILL.md`: (1) in `.hooks/browser_engine.py` and `.hooks/tool_setup.py`, resolve `agent-browser` on `PATH` directly to its native platform binary (matching `agent-browser`'s `scripts/native.js` lookup across macOS, Linux glibc/musl and Windows including npm `.cmd`/`.ps1` shims, importable without POSIX `fcntl`, falling back to the `PATH` entry when no usable native binary sits beside it), use the same native resolver for `tool_setup.broken_tools()` `--version` probes so warm `browser` commands never launch the JS wrapper, and update `remove_old_browsers()` to match only managed `npm-agent-browser/<version>/{bin,node_modules}/...` layouts; (2) in `.hooks/browser_engine.py`, add a dead-checkout and stale `he-*` namespace sweep across macOS, Linux (`XDG_RUNTIME_DIR`) and `AGENT_BROWSER_SOCKET_DIR` roots that removes namespaces of removed worktrees, dead `he-test-<pid>` folders and idle (>24h, no live daemon) legacy `he-*` leftovers while never removing a namespace with a live session/daemon, a staying worktree of this repository, a recent (<24h) namespace, a symlink or a non-`he-*` name, and wire it into `.hooks/worktree_cleanup.py`, `.hooks/ship_actions.py`, `.hooks/tidy_guards.py` and `.hooks/stale_updates.py` reusing existing worktree listings with at most one sweep per tidy run and zero added hook work on `session`, `guard`, `pre-push` and `stop`. Because `.hooks/browser.py` stays untouched (avoiding overlap with PR #1247) and existing `he-<10hex>` folders hold only ephemeral `run/` daemon sockets/locks (captures and notes live in `<checkout>/.hard-eng/browser/` and `drop_namespace()` already removes an existing checkout's namespace on `close`), removing another repository's 24h-idle dead-daemon namespace loses no state and `agent-browser` recreates it on next launch. Closes #1130, Refs #974. Non-goals: editing `.hooks/browser.py`, editing `.agents/skills/e2e/SKILL.md`, adding cross-repo marker files inside namespace folders, or changing `agent-browser` itself.
Journeys: N/A — Hard Eng CLI tool lookup and local storage hygiene only; no product UI journey.

## Sources + coverage

Sources: hard-eng issues #1130 (2 comments) and #974 (3 comments) as scoped by the coordinator brief, read in full
Reviewer: N/A — one small source (the coordinator brief scoping the remaining work of #1130 and #974).
Deliverables: None

- #1130 launch and probe agent-browser's native binary directly with exact platform/arch/libc parity against `scripts/native.js`, Windows shim support, POSIX-free import and safe fallback: In scope — Regression: `agent_browser()` and `tool_setup.broken_tools()` resolve an installed `agent-browser` package directly to its native platform binary matching `scripts/native.js` across darwin/linux(glibc,musl)/win32
- #1130 update old-version cleanup to read the managed `npm-agent-browser/<version>` folder from native binary paths without pruning unrelated versioned directories: In scope — Regression: `remove_old_browsers()` removes older `agent-browser` versions when given a managed `npm-agent-browser/<version>` native binary path while keeping pinned, in-use and non-managed directories
- #974 sweep `he-*` namespace folders of removed checkouts, dead `he-test-<pid>` workers and stale (>24h) idle `he-*` leftovers across default, Linux `XDG_RUNTIME_DIR` and `AGENT_BROWSER_SOCKET_DIR` roots: In scope — Regression: `remove_stale_namespaces()` removes removed-checkout, dead `he-test-<pid>` and stale idle `he-*` namespaces across default, `XDG_RUNTIME_DIR` and `AGENT_BROWSER_SOCKET_DIR` roots
- #974 wire the namespace sweep into `ship_actions.py`, `worktree_cleanup.py`, `tidy_guards.py` and `stale_updates.py` reusing existing worktree listings with zero added hook work: In scope — Integration: `ship_actions.cleanup()`, `worktree_cleanup.tidy()`, `worktree_cleanup.tidy_worktrees()` and `tidy_guards.prune_shared_caches()` (via `stale_updates.Tidy.run()`) sweep removed-checkout and stale `he-*` namespaces once per run without extra worktree listings
- #974 fixed form for unproven E2E results (`<journey>: needs <prerequisite>; tried <route>.`) in `.agents/skills/e2e/SKILL.md`: Later — coordinator — Authority: "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md); kept separate from open PR #1266 to avoid overlapping `.agents/skills/e2e/SKILL.md`

## Repository context

Owners: `.hooks/browser_engine.py` (owns `agent_browser`, `remove_old_browsers`, `drop_namespace`, `native_target`, `resolve_native_browser`, `namespace_roots`, `checkout_namespace`, `checkout_namespaces` and `remove_stale_namespaces`), `.hooks/tool_setup.py` (`broken_tools` version probe), `.hooks/worktree_cleanup.py` (`_plan_tidy`, `_staying_worktrees`, `old_browser_lines`, `stale_namespace_lines`, `tidy`, `tidy_worktrees`), `.hooks/ship_actions.py` (`cleanup` passing removed task worktree to `tidy`), `.hooks/tidy_guards.py` (`prune_shared_caches`), `.hooks/stale_updates.py` (`Tidy.remove_worktrees`, `Tidy.trim_targets`, `Tidy.run`), `tests/test_browser_engine.py`, `tests/test_worktree_cleanup.py` and `tests/test_storage_hygiene.py`.
Same cause: (1) `agent_browser()` returned `shutil.which("agent-browser")` and `tool_setup.broken_tools()` probed that same entry, which under Bun points to `bin/agent-browser.js` and stays vulnerable to a concurrent Node run swapping the symlink to a native Mach-O binary while also paying ~18 ms Bun startup per call (verified directly against installed `agent-browser@0.45.0` `bin/agent-browser.js`, `scripts/native.js` and `scripts/link-native.js`); `remove_old_browsers()` assumed `Path(tool).parent.parent` was the version folder. (2) `#1180` deleted a namespace only on `browser close`, leaving namespaces of crashed sessions, dead test workers and deleted checkouts on disk forever; searched `.hooks/browser_engine.py`, `.hooks/worktree_cleanup.py`, `.hooks/ship_actions.py`, `.hooks/stale_updates.py` and `.hooks/tidy_guards.py` and found no duplicate namespace sweeper.
Single source: `.hooks/browser_engine.py` owns both native `agent-browser` binary resolution and `he-*` namespace lifecycle (`drop_namespace` + `remove_stale_namespaces`), called by `.hooks/tool_setup.py`, `.hooks/worktree_cleanup.py` and `.hooks/tidy_guards.py`.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — coordinator brief: "build #1130 (direct native agent-browser binary) + #974 (dead-checkout he-* namespace sweep) on the clean branch fix/browser-native-and-sweep... Commit a Ready plan... Write failing red regression tests BEFORE each implementation commit... Hold locally once clean."

## Acceptance + steps

- [ ] Regression: `agent_browser()` and `tool_setup.broken_tools()` resolve an installed `agent-browser` package directly to its native platform binary matching `scripts/native.js` across darwin/linux(glibc,musl)/win32 (including Windows `.cmd`/`.ps1` shims and Windows import without `fcntl`), prefer `bin/<candidate>` then `@agent-browser/cli-*`, skip 0-byte files, add execute permission on POSIX and fall back cleanly to the `PATH` entry when absent (changes `.hooks/browser_engine.py`, `.hooks/tool_setup.py`) → `tests/test_browser_engine.py::test_resolve_native_browser_matches_launcher_lookup_and_falls_back` + `tests/test_browser_engine.py::test_browser_engine_imports_without_fcntl_and_resolves_windows_shim` + `tests/test_browser_engine.py::test_broken_tools_probes_agent_browser_native_binary_directly` + `tests/test_browser_engine.py::test_agent_browser_uses_native_binary_for_real_installed_tool`
- [ ] Regression: `remove_old_browsers()` removes older `agent-browser` versions when given a managed `npm-agent-browser/<version>` native binary path while keeping pinned, in-use and non-managed directories (changes `.hooks/browser_engine.py`) → `tests/test_browser_engine.py::test_remove_old_browsers_finds_version_folder_from_native_binary_path`
- [ ] Regression: `remove_stale_namespaces()` removes removed-checkout, dead `he-test-<pid>` and stale idle `he-*` namespaces across default, `XDG_RUNTIME_DIR` and `AGENT_BROWSER_SOCKET_DIR` roots (including when `XDG_RUNTIME_DIR` links to home) while keeping live sessions/daemons, staying checkouts of this repository, recent namespaces, symlinks, non-`he-*` folders and all namespaces when processes cannot be listed (changes `.hooks/browser_engine.py`) → `tests/test_browser_engine.py::test_namespace_roots_and_live_unix_socket_guard` + `tests/test_browser_engine.py::test_remove_stale_namespaces_sweeps_dead_and_stale_and_keeps_live_or_existing` + `tests/test_browser_engine.py::test_sweep_keeps_a_real_live_agent_browser_session_and_removes_dead_sibling`
- [ ] Integration: `ship_actions.cleanup()`, `worktree_cleanup.tidy()`, `worktree_cleanup.tidy_worktrees()` and `tidy_guards.prune_shared_caches()` (via `stale_updates.Tidy.run()`) sweep removed-checkout and stale `he-*` namespaces once per run without extra worktree listings, preserve staying worktrees' namespaces and live sessions, keep Dart `open_paths()` failures isolated from browser sweeping, and skip sweeping when no staying checkout list is provided (changes `.hooks/worktree_cleanup.py`, `.hooks/ship_actions.py`, `.hooks/tidy_guards.py`, `.hooks/stale_updates.py`) → `tests/test_worktree_cleanup.py::test_cleanup_sweeps_removed_worktree_and_stale_namespaces_and_keeps_staying` + `tests/test_worktree_cleanup.py::test_ship_cleanup_immediately_removes_task_worktree_recent_namespace` + `tests/test_storage_hygiene.py::test_prune_shared_caches_sweeps_stale_browser_namespaces_and_isolates_lsof` + `tests/test_storage_hygiene.py::test_tidy_run_sweeps_namespaces_once_without_extra_worktree_listings`
- [ ] Hook work proof shows zero added imports, file opens, process starts or regex compiles on `session`, `guard`, `pre-push` and `stop` → N/A — `hook_work.py` verdict lines, not a test

## Baseline + execution

Result: Passed
Evidence: Branch `fix/browser-native-and-sweep` reset cleanly onto `origin/develop` `80b8a6480`; `check --base origin/develop --plan-stage Ready` runs on this plan commit before any code edits.
Execution: one builder; commit this Ready plan and verify `--plan-stage Ready`, then commit all failing red regression tests for #1130 and #974 (proving every new test fails red before implementation), then implement #1130 in `.hooks/browser_engine.py` and `.hooks/tool_setup.py`, then implement #974 in `.hooks/browser_engine.py`, `.hooks/worktree_cleanup.py`, `.hooks/ship_actions.py`, `.hooks/tidy_guards.py` and `.hooks/stale_updates.py`, verify focused pytest, static gates, strict Semgrep, `hook_work.py`, `check --plan-stage Complete`, and `challenge --local` until clean.

## Risks + recovery

A wrong platform binary lookup could break `agent-browser` startup on Linux, macOS or Windows; mitigated by matching `agent-browser@0.45.0`'s `scripts/native.js` table and `scripts/link-native.js` Windows shim patterns verbatim, keeping `browser_engine` importable without POSIX `fcntl`, and falling back cleanly to the `PATH` entry whenever no usable native binary is found. An over-aggressive namespace sweep could kill an active session or remove a staying checkout's namespace; mitigated by keeping every namespace with a live `.pid`, listening `.sock`, held `.lock`, running process, staying worktree of this repository, recent (<24h) mtime, symlink, non-`he-*` name, unreadable `ps` output, or unavailable worktree listing. Removing another repository's 24h-idle dead-daemon namespace loses no saved data because namespaces hold only ephemeral `run/` daemon files and `agent-browser` recreates the folder on next launch. Recovery: revert commits; no external service state is touched.

## ux_reference

N/A — no visible UI; CLI binary resolution and local browser namespace hygiene only.

## Verification

Result: Pending
Evidence: Pending — focused pytest, static gates, strict Semgrep, `hook_work.py`, `check --plan-stage Complete`, and `challenge --local` run after implementation.
E2E: N/A — Hard Eng CLI tool lookup and local storage cleanup; real `agent-browser` native binary launch and live-session guard are covered by `tests/test_browser_engine.py`.
Real service: N/A — no external service calls are added or changed.
AI calls: N/A — no AI or paid-media calls are added or changed.
Retro: Pending — filled before marking Complete.

Delivery target: Merge
Delivery: Pending — holding locally for coordinator push slot.
