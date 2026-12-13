# Pre-push snapshots copy imported gitignored Dart files and native Firebase configs

Status: Ready

## Outcome + scope

Pre-push snapshots (`ship_actions.snapshot`) and new linked worktrees (`ship_actions.prepare_checkout`) in `.hooks/ship_actions.py` no longer fail Flutter and native mobile test gates (#1281). Imported gitignored `.dart` files (excluding non-imported `.dart` files and generator-written `gen-l10n` or multi-dot `*.g.dart` outputs) and `.env*.dart` files are copied with `shutil.copy2` instead of symlinked (creating safe parent directories and skipping symlinks resolving outside `root.resolve()`), so `gate_runner.production_files` (called `production_sources` in #1281) accepts every carried `.dart` file inside snapshots while non-`.dart` `.env*` files, `LOCAL_FILES`, and `hooks` folder copying keep their existing behavior untouched. Gitignored `GoogleService-Info.plist` and `google-services.json` regular files at any matching path inside `root.resolve()` discovered by the existing git ignored-files scan are copied via `shutil.copy2` with safe parent directories created and without overwriting existing tracked files or symlinks. Inside `ship_actions.snapshot`, any untracked legacy `.dart` symlink already pointing to the same checkout's `.dart` file (left by an older Hard Eng `post-checkout` hook) is removed before placement so snapshots replace it with a regular copy or drop escaping links, while ordinary worktree creation (`prepare_checkout`) preserves project-hook symlinks. `worktree_cleanup.placed_by_hard_eng` treats copied regular files as placed by Hard Eng only when present as non-symlink regular files inside `root.resolve()` whose bytes match the main checkout, keeping edited copies, replaced symlinks, and independently created files protected during cleanup without changing `.env*` link behavior or adding extra Git commands. Zero new modules, zero extra imports, zero extra file opens, and zero extra Git processes are added to the normal push path. Non-goals: `.worktreeinclude` parsing or directory expansion (deferred as a separate future enhancement per coordinator `HE-YAGNI` steer), linked-worktree main-checkout fallback scanning, copying non-imported or generator-written `.dart` files, touching `freshness_notice` in `.hooks/ship_actions.py`, touching other worktrees, or pushing, opening, merging, or watching the PR before push-slot grant.
Journeys: N/A — Hard Eng CLI snapshot and worktree preparation; no user-facing screens.

## Sources + coverage

Sources: GitHub issue #1281 (0 comments), read in full; coordinator builder task, Slot 8, resume-hold, and `HE-YAGNI` simplification messages of 13 Dec 2026 for #1281, read in full
Reviewer: Independent Plan Second Reader subagent (research, 13 Dec 2026) and coordinator `HE-YAGNI` scope cut to the two minimal root-cause fixes directly in `.hooks/ship_actions.py` and `.hooks/worktree_cleanup.py`.
Deliverables: None

- #1281 bug 1 and coordinator messages, copy imported gitignored `.dart` files and `.env*.dart` files into pre-push snapshots and worktrees via `shutil.copy2` instead of symlinking so `gate_runner.production_files` passes: In scope — imported gitignored `.dart` files and `.env*.dart` files contained inside `root.resolve()` are copied via `shutil.copy2` instead of symlinked into snapshots and worktrees so `gate_runner.production_files` accepts them
- Coordinator messages, replace untracked legacy same-checkout `.dart` symlinks only in snapshots while preserving project-hook symlinks during ordinary worktree creation: In scope — snapshots replace untracked legacy same-checkout `.dart` symlinks cleanly while ordinary `prepare_checkout` preserves project-hook symlinks, custom-target project symlinks stay untouched in snapshots, and clean snapshots run zero extra Git processes
- Coordinator messages, keep non-imported gitignored `.dart` files and generator-written (`gen-l10n`, multi-dot `*.g.dart`) files skipped as before: In scope — non-imported gitignored `.dart` files and generator-written (`gen-l10n`, multi-dot `*.g.dart`) files stay skipped
- #1281 bug 2 and coordinator messages, copy gitignored `GoogleService-Info.plist` and `google-services.json` regular files contained inside `root.resolve()` via `shutil.copy2` without overwriting tracked files or symlinks and with zero extra Git processes or file opens: In scope — gitignored `GoogleService-Info.plist` and `google-services.json` regular files inside `root.resolve()` are copied via `shutil.copy2` without overwriting tracked files or symlinks and with zero extra Git processes or file opens
- #1281 suggestion 2 optional `.worktreeinclude` and linked-worktree main-checkout fallback: Later — user, coordinator `HE-YAGNI` course correction of 13 Dec 2026 ("We will note `.worktreeinclude` as a separate future enhancement if ever needed.")
- Coordinator messages, reject symlinks resolving outside `root.resolve()` for copied `.dart` and native Firebase config files while keeping ordinary `.env*` symlinks preserved: In scope — symlinks resolving outside `root.resolve()` are skipped for copied `.dart` and native Firebase config files while ordinary non-`.dart` `.env*` symlinks stay preserved
- Coordinator messages, keep hook files under 1,000 lines without touching `freshness_notice`, keep public repo privacy clean, keep `hook_work.py` `<= base`, pass `Complete` check and `challenge --local`, validate `pr-body-1281.md`, and hold locally: In scope — both `.hooks/ship_actions.py` and `.hooks/worktree_cleanup.py` stay at or under 1,000 lines without touching `freshness_notice`, no private project names or paths appear anywhere, `pr-body-1281.md` passes `pr-text`, `hook_work.py` stays `<= base`, `check --base origin/develop --plan-stage Complete` passes, and `challenge --local` ends clean while holding locally
- `worktree_cleanup.placed_by_hard_eng` caller of `ship_actions.local_files`: Proposal — treat copied regular files as placed by Hard Eng only when present as non-symlink regular files inside `root.resolve()` whose bytes match the main checkout, keeping edited copies, replaced symlinks, and independently created files protected while preserving `.env*` symlink cleanup; yes — user, "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it." (docs/adr/0003-the-codebase-is-the-agents-own.md)

## Repository context

Owners: `.hooks/ship_actions.py` (`within_root`, `local_files`, `_safe_parents`, `_strip_legacy_dart_links`, `link_local_files`, `prepare_checkout`, `snapshot`) owns carrying gitignored local files into pre-push snapshots and new worktrees; `.hooks/worktree_cleanup.py` (`placed_by_hard_eng`, `checkout_work`) owns recognizing what `link_local_files` placed during worktree cleanup; `.hooks/gate_runner.py` (`production_files`, called `production_sources` in #1281) enforces that every production source resolves inside its package directory.
Same cause: Searched `.hooks/` for `link_local_files`, `local_files`, and `symlink_to`. Only `ship_actions.link_local_files` places ignored files into pre-push snapshots and new worktrees, and only `worktree_cleanup.placed_by_hard_eng` reads `ship_actions.local_files` to distinguish Hard Eng-placed files from user work during cleanup. Updating both closes the full copy path without leaving edited copied files misclassified as disposable during cleanup.
Single source: Ignored local-file selection lives only in `.hooks/ship_actions.py` (`local_files`, `link_local_files`); `NATIVE_CONFIG_FILES` holds the native Firebase basenames in one frozenset; `within_root` holds the root-containment symlink guard in one helper reused by `worktree_cleanup.placed_by_hard_eng`.

## Decisions + authorization

Blockers: None
Authority: Autonomous — coordinator task and `HE-YAGNI` simplification messages of 13 Dec 2026 ("Keep ONLY the exact two minimal root-cause fixes directly in `.hooks/ship_actions.py` + `.hooks/worktree_cleanup.py` ... HOLD LOCALLY once clean").

Decision: Copy imported gitignored `.dart` files (including `.env*.dart`) and `NATIVE_CONFIG_FILES` (`GoogleService-Info.plist`, `google-services.json`) via `shutil.copy2` inside `root.resolve()` with `_safe_parents` checks, while leaving non-`.dart` `.env*` symlinks, `LOCAL_FILES`, `hooks` directory copying, and `post_checkout` untouched from `origin/develop`.
Decision: Scope `_strip_legacy_dart_links` strictly to `snapshot()` (`replace_legacy=True`), checking for `.dart` symlinks in Python before any `root.resolve()` or `git ls-files -z --others` call, and matching only links pointing to the same checkout (`root` / `root.resolve()`) so normal pushes run zero extra Git processes and ordinary worktree creation preserves project-hook symlinks.
Review declined: .hooks/ship_actions.py:194 Automatic discovery misses Dart and Firebase files inside wholly ignored directories :: Pre-existing `git ls-files --directory` intentionally avoids walking wholly-ignored directories (`node_modules/`, `Pods/`, `build/`, `.venv/`) to keep pre-push fast and `hook_work.py` counts `<= base` (any extra `git ls-files` breaks `git starts 25 <= 25`). Standard Flutter Firebase configs sit in tracked `ios/Runner/` and `android/app/` directories. Stated limit.

## Acceptance + steps

- [ ] Regression: imported gitignored `.dart` files and `.env*.dart` files contained inside `root.resolve()` are copied via `shutil.copy2` instead of symlinked into snapshots and worktrees so `gate_runner.production_files` accepts them (#1281 bug 1; coordinator messages) → `.hooks/ship_actions.py` → `tests/test_ship_actions.py::test_snapshot_copies_imported_dart_files_for_production_sources` + `tests/test_snapshot_imports.py::test_an_ignored_file_that_tracked_code_imports_is_linked_into_the_snapshot` + `tests/test_snapshot_imports.py::test_an_ignored_env_dart_file_is_linked_like_any_env_file`
- [ ] Regression: non-imported gitignored `.dart` files and generator-written (`gen-l10n`, multi-dot `*.g.dart`) files stay skipped (coordinator messages) → `.hooks/ship_actions.py` → `tests/test_snapshot_imports.py::test_an_ignored_file_that_no_tracked_file_imports_is_not_linked` + `tests/test_snapshot_imports.py::test_files_that_a_generator_of_the_project_writes_are_not_linked_and_not_scanned_for`
- [ ] Regression: gitignored `GoogleService-Info.plist` and `google-services.json` regular files inside `root.resolve()` are copied via `shutil.copy2` without overwriting tracked files or symlinks and with zero extra Git processes or file opens (#1281 bug 2; coordinator messages) → `.hooks/ship_actions.py` → `tests/test_snapshot_imports.py::test_snapshot_copies_native_firebase_configs_without_overwriting_tracked`
- [ ] Regression: symlinks resolving outside `root.resolve()` are skipped for copied `.dart` and native Firebase config files while ordinary non-`.dart` `.env*` symlinks stay preserved (coordinator messages) → `.hooks/ship_actions.py` → `tests/test_snapshot_imports.py::test_snapshot_skips_symlinks_escaping_root`
- [ ] Regression: `worktree_cleanup.placed_by_hard_eng` recognizes unedited copied regular files inside `root.resolve()` and preserves `.env*` symlink cleanup while keeping edited copies, replaced symlinks, and independently created files protected (Proposal: `worktree_cleanup.placed_by_hard_eng`) → `.hooks/worktree_cleanup.py` → `tests/test_ship_cleanup.py::test_cleanup_keeps_edited_copied_local_file_and_dir_and_drops_unchanged`
- [ ] Regression: snapshots replace untracked legacy same-checkout `.dart` symlinks cleanly while ordinary `prepare_checkout` preserves project-hook symlinks, custom-target project symlinks stay untouched in snapshots, and clean snapshots run zero extra Git processes (coordinator messages) → `.hooks/ship_actions.py` → `tests/test_snapshot_imports.py::test_snapshot_replaces_legacy_dart_symlink_and_preserves_project_hooks`
- [ ] Logic: both `.hooks/ship_actions.py` and `.hooks/worktree_cleanup.py` stay at or under 1,000 lines without touching `freshness_notice`, no private project names or paths appear anywhere, `pr-body-1281.md` passes `pr-text`, `hook_work.py` stays `<= base`, `check --base origin/develop --plan-stage Complete` passes, and `challenge --local` ends clean while holding locally (coordinator messages) → N/A — verified by `git diff`, `wc -l`, privacy scan, `pr-text`, `hook_work.py --base origin/develop --case <installed-project-case>`, `check --base origin/develop --plan-stage Complete`, and `challenge --local` recorded in Verification

## Baseline + execution

Result: Passed
Evidence: 123 passed in 60.20s on `origin/develop` via `uv run --no-sync pytest tests/test_ship_actions.py tests/test_snapshot_imports.py tests/test_ship_cleanup.py tests/test_worktree_ignored.py`.
Execution: Pending — Ready plan commit first, followed by failing red regression tests commit, minimal fix commit in `.hooks/ship_actions.py` and `.hooks/worktree_cleanup.py`, and Complete plan commit with full verification on `origin/develop` (`4df9b446e`).

## Risks + recovery

- Risk: Copying instead of symlinking `.dart` or native Firebase config files could cause worktree cleanup to delete user-edited copies or accept escaping symlinks. Recovery: `worktree_cleanup.placed_by_hard_eng` matches copied entries only when `not path.is_symlink()`, `path.is_file()`, `source.is_file()`, `within_root(source, resolved)`, and `path.read_bytes() == source.read_bytes()`.
- Risk: Adding native config checks or legacy symlink cleanup could add work to `pre-push`. Recovery: `local_files` reuses the existing single `git ls-files` and hoists `hooks.resolve()` + `str.rsplit`; `_strip_legacy_dart_links` returns before `root.resolve()` or `git ls-files` whenever no `.dart` symlink exists in the snapshot, keeping `hook_work.py` counts strictly `<= base`.
- Undo: Revert this PR's commits; no stored state or schema changes.

## ux_reference

N/A — no screen or visible UI changes; Hard Eng snapshot and worktree plumbing only.

## Verification

Result: Pending
Evidence: Pending — run focused pytest, `check --base origin/develop --plan-stage Complete`, `hook_work.py --base origin/develop --case <installed-project-case>`, privacy scan, `pr-text`, and `challenge --local`.
E2E: N/A — Hard Eng snapshot and worktree plumbing tested by driving `ship_actions.snapshot`, `ship_actions.prepare_checkout`, `ship_actions.link_local_files`, `gate_runner.production_files`, and `worktree_cleanup.checkout_work` on real temporary Git repositories.
Real service: N/A — no external network service is called.
AI calls: N/A — no AI call is added or changed.

Delivery target: Merge
Delivery: Pending — required remote proof.
