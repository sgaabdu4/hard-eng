# Fix four gaps that one installed project showed: stale Codex rules, hidden Supabase schemas, a Vite starter that fails the UI rule, and a Bun that the tool install cannot find

Status: Complete

## Outcome + scope

1. A project that was installed before it had a GitLab remote gets the GitLab form of `.codex/rules/hard-eng.rules` from the next setup rerun. The update branch that the rerun makes then passes Hard Eng's own update proof, so `update-pr` can push it with no plan.
2. The row-level security check reads `supabase/config.jsonc` in the form that the Supabase CLI writes, with comments and trailing commas, so every schema in `api.schemas` is checked. A Supabase config that cannot be read is a finding; the check no longer falls back to the `public` schema in silence.
3. A new Vite project begins with a screen that meets the whole-project part of HE-UI-SOURCE. The scaffold's two stylesheets and the images that only its screen used are removed (the page icon that `index.html` loads stays); the starter brings its own screen, one token stylesheet and one library part in `src/ui/`. After a project sets `ui_paths`, the check asks only for the project's own records: `UI-LIBRARY.md` and `DESIGN.md`.
4. The tool install finds Bun on a machine where only mise installed it, such as the job of the managed `.gitlab-ci.yml`. mise runs an npm install without the paths of its own tools, so the install links that Bun from a folder outside the mise data folder.

Non-goals: a message from plain `update` that a setup rerun is pending, a `DESIGN.md` or `UI-LIBRARY.md` in the starter (the design flow of a project writes them), and any change that makes a rule less strict.

## Sources + coverage

Sources: N/A — four reports from one installed project are the only sources, and the maintainer asked in session for the starter change; checked directly against `.hooks/update.py`, `.hooks/gitlab_merge.py`, `.hooks/change_size.py`, `.hooks/sql_invariants.py`, `.hooks/untrusted_input.py`, `.hooks/ui_whole.py`, `.hooks/tool_setup.py` and `new_project.py`.
Deliverables: None

## Repository context

Owners:
- `.hooks/update.py` (`REPAIR_FILES`, `repair_installation`) owns which installed files a setup rerun rewrites at the installed release.
- `.hooks/gitlab_merge.py` (`codex_rule_change`) owns the exact text of the Codex merge rules for each forge.
- `.hooks/sql_invariants.py` (`_supabase_exposed_schemas`, `sql_project_checks`) owns which schemas the row-level security check treats as exposed.
- `.hooks/untrusted_input.py` (`jsonc_config`) owns how Hard Eng reads JSON with comments and trailing commas.
- `new_project.py` (`REPLACED_SCREEN`, `build`) and `.agents/starters/vite/` own the files that a new Vite project begins with.
- `.hooks/tool_setup.py` (`_install_and_export`) owns the environment in which mise installs the check tools; the new `.hooks/bun_reach.py` owns how those tools reach Bun (new `link_bun_outside_mise`, and `bun_node`, moved there unchanged because `tool_setup.py` reached its 1000-line limit). `.hooks/capture_fresh.py` (`TAKING_FILES`) lists the new file, because it now runs in every capture.

Same cause: Each gap is one owner that did not hold a rule which a second owner applies.
- Codex rules: `repair_installation` rewrites a present file only when it is in `REPAIR_FILES`. `release_installed` then asks that the checkout holds exactly what the release installs. `.codex/rules/hard-eng.rules` depends on the forge and was not in `REPAIR_FILES`, so a rerun after a forge change left the old text and the proof failed. Searched the install plan for other files whose text depends on the forge: `.gitlab-ci.yml` and `.github/workflows/hard-eng.yml` are in `REPAIR_FILES` already; the `gitlab` skill and its link are new files, which a rerun always writes.
- Supabase config: `_supabase_exposed_schemas` removed comments and called `json.loads`, which refuses a trailing comma, and it returned the default schema on every read error. Searched `.hooks/` for other readers of `.jsonc` files: `deno_guards.py`, `deno_setup.py`, `fallow_settings.py` and `supabase_setup.py` all call `jsonc_config`; this function was the one reader with its own parsing.
- Vite starter: the starter replaced `src/App.tsx` and kept the scaffold's `src/App.css` and `src/index.css`, which hold typed colours and sizes, and its screen held a `<button>` outside any library. `tests/test_ui_rules.py` checked the starter files line by line and never ran the whole-project rule on the scaffold's files. Searched the other starters: `nextjs` and `opennext` bring their own page and use Tailwind classes; `flutter` brings its own widgets; none keeps a scaffold stylesheet with typed values.
- Bun: `_install_and_export` sets `MISE_NPM_PACKAGE_MANAGER=bun` and trusts the `PATH` it was given. The GitHub workflow installs Bun with `oven-sh/setup-bun`, outside mise; the GitLab job gets Bun only from `mise exec`, and mise removes that path for the npm install. Searched for other callers that hand mise an npm install: `use_installed_tools` only reads `mise env`, and `install_launcher` runs `bun add` itself with the full `PATH`.

Single source: The rule text lives only in `.hooks/gitlab_merge.py` (`codex_merge_rule`); `REPAIR_FILES` holds the file name from `agent_hooks.CODEX_RULES_FILE` and no copy of the text. JSON with comments is read only by `jsonc_config`; `_supabase_exposed_schemas` now calls it and holds no parser of its own. The files that the Vite starter replaces are named only in `REPLACED_SCREEN`. The link to Bun is made only in `link_bun_outside_mise` in `.hooks/bun_reach.py`.

## Decisions + authorization

Blockers: None
Handoff: None
Authority: Autonomous: the maintainer asked in session to fix Hard Eng where an installed project shows that it is wrong, and to keep every rule strict.
- Review declined: .hooks/update_runner.py:758 a setup rerun reuses a current `hard-eng/update` branch that was prepared before the forge changed :: this needs a prepared and unmerged update branch at an unchanged base on the day the remote moves to another forge; the reported order (remote added, then the rerun prepares the branch) is fixed here. `branch_current` reuses a branch by its base on purpose, and a rule that ends a prepared branch when the forge changes is a separate change to that contract.
- Review declined: features/fix-installed-project-gaps/PLAN.md:58 the plan needs a visual baseline and preview for the replaced Vite landing page :: this repository has no screen and no route of its own. The changed screen is the placeholder of a new project, which that project replaces through its own design flow, with its own `DESIGN.md`, baseline and After images. The starter's own test proves the heading and the counter; the reason on the `ux_reference` line now says this.

## Acceptance + steps

- [x] A setup rerun after a GitLab remote is added rewrites the Codex merge rules to the GitLab form, commits them, and leaves a checkout that the install plan has nothing more to change → `tests/test_shard_rerun.py::test_a_setup_rerun_after_a_gitlab_remote_is_added_rewrites_the_codex_merge_rules`.
- [x] A new Vite project, once `ui_paths` and `ui_library` are set, has no finding in its own source; the check asks only for `UI-LIBRARY.md` and `DESIGN.md` → `tests/test_new_project.py::test_a_new_vite_project_meets_the_whole_project_ui_rule_once_ui_paths_are_set`.
- [x] The tool install reaches a Bun that only mise installed, through a link outside the mise data folder, and adds no link for a Bun outside mise → `tests/test_storage_hygiene.py::test_a_bun_that_only_mise_installed_stays_reachable_for_the_npm_installs`.
- [x] A `config.jsonc` with comments and trailing commas keeps every listed schema under the row-level security check; with a `config.toml` beside it, the schemas of both are checked; a config that cannot be read is a finding, also in a project with no SQL file yet → `tests/test_sql_invariants.py::test_the_config_form_that_the_supabase_cli_writes_keeps_every_listed_schema_checked`.

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`1a71b1c90`), the `Hard Eng` and `Canary` workflows passed.
Execution: One session in one worktree: reproduced the first report on a scratch copy of the installed project and read the second in the code, wrote one failing test for each of the four, made the four changes, made one real Vite project with the changed starter, ran the real tool install in a clean Linux container before and after, then ran the focused suites, the quick and static checks, the Complete check and `challenge`.

## Risks + recovery

A setup rerun now rewrites `.codex/rules/hard-eng.rules` whenever its text differs from the release. Hard Eng owns the whole file: the install plan compares it with one exact text, so a project's own edit there was already replaced by every update. A project whose Supabase config cannot be read now fails the check, where it passed before with only `public` checked; the finding names the file and the read error, and the repair is to make the file valid. A later version of the scaffold can add a new styled file that the starter does not remove; the scaffold version is pinned in `new_project.py`, so that needs a deliberate change. Recovery: revert the merge commit on `develop`.

## ux_reference

N/A — this repository has no screen of its own. The one rendered change is the placeholder screen of a new Vite project, which each project replaces through its own design flow; `tests/app.test.tsx` of the starter proves its heading and its counter.

## Verification

Result: Passed
Evidence: Red proof before the fixes on `origin/develop` (`1a71b1c90`): each new test failed. The rerun repaired the CI file and the skill and left the Codex rules in the GitHub form. A new `graphql_public` table with no row-level security passed (`DID NOT RAISE`). The Vite project had 9 findings, the first `ui_library entry src/ui/** matches no file`. After the fixes: `pytest tests/test_new_project.py` passed 21 of 21, `pytest tests/test_storage_hygiene.py` passed 15 of 15, `pytest tests/test_shard_rerun.py` passed 2 of 2, and `pytest tests/test_sql_invariants.py tests/test_supabase_setup.py` passed 38 of 38. Real case, read-only, on a scratch copy of one installed project: the update proof named `.codex/rules/hard-eng.rules` as the one file that still differed from the release. Real Vite project, made in a scratch folder with `new_project.create` and the pinned scaffold: `bun run build`, `bun run test:coverage` (2 of 2), `bun run test:performance`, `biome ci` and `fallow` all passed. Real tool install, in a clean `python:3.12-bookworm` container with Bun installed only by mise: `provision_batch(['npm:fallow@latest'])` from `origin/develop` failed with ``bun` not found`; from this change it installed the tool.
E2E: N/A — CLI and hook logic with no interactive journey; the tests run `update.update` and the whole-project check on real git repositories.
Real service: N/A — the change calls no outside service.
Retro: The push refusal said only that a plan was needed; the cause was three steps away, in the proof that a branch holds only installed files, and a trace of each condition of `release_installed` on a copy of the project found it. The Supabase reader had its own parser beside the shared one, and a silent default hid the read error for a security check; a check that cannot read its input must say so. The starter test read only Hard Eng's own files, so it could not see what the scaffold left beside them. The Bun fault never showed on the developer machine or on GitHub, because both have a Bun outside mise; only a clean container showed it. Round 1 of `challenge` gave 5 findings: 3 fixed (two config files in one Supabase folder, an unreadable config in a project with no SQL file, and the plan's words on the kept page icon) and 2 declined above. Round 2 gave 1 finding, fixed: the moved Bun code runs in a browser capture, so `TAKING_FILES` and `tests/test_capture_freshness.py::test_the_taking_files_are_the_hook_files_that_run_in_a_capture` now name `.hooks/bun_reach.py`. The first CI run then failed `tests/test_hook_setup.py::test_a_clean_hook_event_loads_no_module_that_it_does_not_use`: the move had lifted `import hashlib` to the top of the new module, so a session hook loaded it; the import is inside `bun_node` again, as before the move.

Delivery target: Merge
Delivery: Pending — quick, static and Complete checks, local `challenge`, PR to `develop`, CI, then a release to `main`.
