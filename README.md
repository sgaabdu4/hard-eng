<img src="assets/readme/hard-eng-hero.png" alt="Hard Eng" width="100%">

# Hard Eng

**A strict workflow for one developer building with coding agents.**

Hard Eng installs skills, hooks, and automated checks into your repository. Your agent (**Claude Code**, **Codex**, or **Antigravity**) runs each task through four stages. A fifth stage, **Learn**, runs a task-end review. It also runs when failures repeat, bugs escape to the base branch, or decisions must last.

```mermaid
flowchart LR
  S["1. Setup"] --> P["2. Plan"] --> B["3. Build"] --> H["4. Ship"]
  P -.-> L["5. Learn"]
  B -.-> L
  H -.-> L
```

> **Alpha.** Some hooks and checks still have limits. See [verified behavior and open gaps](DECISION.md#current-status).

[Quick start](#1-setup) · [Workflow](#2-plan) · [Checks](#checks) · [Skills](#bundled-skills) · [Rules and enforcement](#rules-and-enforcement) · [Security](#security)

## Why Hard Eng is strict

Hard Eng blocks bad code instead of printing warnings you can ignore.

- **Whole-repo coverage:** Full `check` scans every tracked file and non-ignored new file. Stop-hook quick checks inspect only this session's edits.
- **No switch-offs:** Suppressions, skipped or focused tests, retries, and weakened configs fail across all supported tools, Rust, Deno, and CI ([HE-NO-SWITCH-OFF](.agents/skills/he/references/requirements.md#he-no-switch-off)). Generated output and installed Hard Eng folders (`.hooks/`, `.agents/`, `.claude/`) stay exempt.
- **Fix the root cause:** Hard Eng treats slow patterns ([HE-HOT-PATH](.agents/skills/he/references/requirements.md#he-hot-path)) and slow builds or tests ([HE-SLOWNESS-BUG](.agents/skills/he/references/requirements.md#he-slowness-bug)) as bugs. Fix them first.
- **Zero clutter, single-pass errors:** Multi-line comment blocks, `TODO`/`FIXME`/`HACK`/`XXX` comments ([HE-COMMENT-LINES](.agents/skills/he/references/requirements.md#he-comment-lines)), and unreferenced Markdown files ([HE-NAMED-MARKDOWN](.agents/skills/he/references/requirements.md#he-named-markdown)) fail. Static, plan, and PR checks list every fault in one pass.
- **Debt only shrinks:** Record pre-existing findings outside the strict rules once during adoption with `python3 .hooks/hard-eng.py adopt`. After that, `hard-eng.debt.json` may only shrink ([HE-DEBT-SHRINK-ONLY](.agents/skills/he/references/requirements.md#he-debt-shrink-only)).

## 1. Setup

Run this command at the root of your Git repository:

```sh
curl -fsSL https://raw.githubusercontent.com/sgaabdu4/hard-eng/main/setup.sh | sh
```

### Start a new project

In an empty repository, pass `--new` and pick a stack:

```sh
curl -fsSL https://raw.githubusercontent.com/sgaabdu4/hard-eng/main/setup.sh | sh -s -- --new vite
```

| Stack | What you get |
| --- | --- |
| `vite` | React + Vite single-page app with Bun. |
| `nextjs` | Next.js App Router app with Tailwind and Bun. |
| `opennext` | Next.js on Cloudflare Workers via OpenNext with Bun. |
| `flutter` | Flutter app with Riverpod, code generation, and localization. |
| `python` | Python app with uv. |

### What setup does

| Repository state | What setup does |
| --- | --- |
| Empty | Stops and asks you to rerun with `--new STACK`. |
| Python, JS/TS, Deno, or Dart/Flutter | Installs rules, skills, hooks, and checks. Preserves your files and reports real conflicts. |
| Other languages (Rust, Go, Java/Kotlin, Ruby, PHP, .NET, standalone Swift, C/C++, shell) | Installs basic mode: rules, skills, hooks, CI, Gitleaks, Semgrep, and OSV (when a supported lockfile exists). Rust also adds switch-off and hot-path checks. Prints `Gap:` lines for `gap-issue`. |
| Hard Eng already installed | Prepares a one-commit local `hard-eng/update` branch when a newer CI-verified release exists. |

In every repository, setup also:

- Adds shared rules to the top of `AGENTS.md` (read natively by Codex, Antigravity, and Claude Code v2.1.277+).
- Connects Appwrite, Supabase, Sentry, Dart, and Marionette when detected. Flutter apps pin Marionette to `pubspec.lock`.
- Mirrors compatible custom MCP servers from `.mcp.json` and `.codex/config.toml` into `.agents/mcp_config.json` for Antigravity, leaving existing non-retired entries intact.
- Installs [conditional stack skills](#bundled-skills) only when detected (`trello-coordinator` installs only when root `trello.json` exists).
- Generates or preserves CI workflows (`.github/workflows/hard-eng.yml` or `.gitlab-ci.yml`) and never pushes to a remote.

After setup, start a new agent session so skills and MCP servers load. `git push` stays blocked until `hard-eng.gates.json` defines `shipping` ([shipping setup](.agents/skills/he-ship/references/checks.md)).

### Agent host setup

| Agent | What to know after setup |
| --- | --- |
| **Claude Code** | Writes `.mcp.json` and approves detected servers in `.claude/settings.json`. Trust the main repo folder so worktrees inherit approvals. |
| **Codex** | Writes `.codex/rules/hard-eng.rules`. Trust the project and review hooks with `/hooks` after changes; `--yolo` skips hook setup ([Codex hook trust](https://learn.chatgpt.com/docs/hooks#review-and-trust-hooks)). |
| **Antigravity** | Writes `.agents/hooks.json` and `.agents/mcp_config.json` (without Claude's `"type"` field). New MCP servers load in a new session and may need one follow-up turn. |

### Requirements

| Tool | Notes |
| --- | --- |
| Git, `curl`, `uv`, Bun, Python 3.12 or later | Bun installs check tools across stacks. |
| Stack SDK | Flutter for Dart; Xcode on macOS for Swift in Flutter apps. |
| GitHub CLI (`gh`) or GitLab CLI (`glab`) | `gh` for GitHub (and `gap-issue`); `glab` for GitLab, including self-hosted instances and subgroups. |

<details>
<summary>More setup details: --new steps, web stack choice, CLAUDE.md cleanup, and automatic updates</summary>

#### What `--new` does

1. Runs the stack's official scaffold tool (`vite`, `nextjs`, `opennext` at pinned versions; Flutter and `uv` at installed versions).
2. Adds starter tests, a performance suite with a time budget, and architecture boundaries so checks pass immediately.
3. Replaces other JS linters with Biome.
4. Pins dependencies (web stacks pick the newest release at least two days old; Flutter uses pub; Python uses `uv lock`).
5. Commits the scaffold and installs Hard Eng. You or your agent then fill in `PRODUCT.md` and `DESIGN.md`.

#### Choosing a web stack

The agent asks instead of defaulting to Next.js:

- **Next.js:** Public pages needing SEO or fast first load, or one repository for pages and server code.
- **React + Vite:** Apps behind a login, internal tools, or frontends with a separate backend.

#### `CLAUDE.md` cleanup

Setup deletes Claude files that only import or link to `AGENTS.md`. It stops on any other `CLAUDE.md` or `CLAUDE.local.md`, including parent or nested files. Move shared rules to `AGENTS.md`, move private rules outside the repository (such as `~/.claude/CLAUDE.md`), and remove the file.

#### How updates work

- At session start, a hook prints the last update status and starts the next check in `.hard-eng/update.log`. It also deletes merged branches idle for 24 hours and idle Rust build folders. It skips stashes, open PRs, and active processes.
- Updates build in a separate worktree from the remote base branch. They leave one commit on local `hard-eng/update` without touching your branch.
- Run `python3 .hooks/hard-eng.py update-pr` to push `hard-eng/update`, open or reuse the update PR, and merge it once checks pass. Pass `--no-merge` to print the merge command instead. Before pushing, `update-pr` checks that the new hooks can load the branch's gate and debt files.
- Updates read only tracked files from the remote base and stop before overwriting untracked or ignored local files.
- If an update refuses a project fault, fix the cause in its own PR to base, then rerun setup.

```mermaid
flowchart TD
  A["Run setup"] --> B{"Installed?"}
  B -->|No| C{"Has files?"}
  C -->|No| N["Rerun with<br>--new STACK"]
  N --> I
  C -->|Yes| I["Install rules<br>and checks"]
  I --> X{"Conflicts?"}
  X -->|Yes| R["Report and<br>stop"]
  X -->|No| S["Start new<br>session"]
  B -->|Yes| U{"Newer<br>release?"}
  U -->|No| K["Keep current"]
  U -->|Yes| V["Prepare<br>update branch"]
```

</details>

Details: [entry command](setup.sh), [installer](setup.py), [new projects](new_project.py), [integrations](.agents/skills/he/references/integrations.md).

## 2. Plan

You do not need to invoke skills by name. The `he` skill routes each stage automatically.

Every big change uses one `PLAN.md` covering scope, decisions, planned proof, and verified results. `check` compares your branch to its merge base and prints `Size: small` or `Size: big, because ...`. Big changes without a plan stop before running gates. `check` always validates existing plans in one pass.

A change is **small** when it is documentation-only, or when all four rules hold:

- At most 20 changed lines across at most 3 non-doc files.
- No added, deleted, renamed, or binary files.
- No edits to dependencies, CI, Hard Eng folders, gate or instruction files, or database/backend configs (`Deno`, `Prisma`, `Appwrite`, `Supabase`, `*.sql`, `migrations/`).
- No removed test lines (blank lines and non-test imports excluded).

In CI, verified `dependabot[bot]` and `renovate[bot]` PRs skip PR text checks. They also skip `PLAN.md` when editing only dependency manifests and lockfiles.

[HE Plan](.agents/skills/he-plan/SKILL.md) runs five steps:

1. **Research:** Read the codebase and verify current facts at the source.
2. **Scope:** Define outcome and non-goals; ask only decisions that change the result.
3. **UX:** Capture real-app before/after screens for edits to existing views ([HE-REAL-APP-PREVIEW](.agents/skills/he/references/requirements.md#he-real-app-preview)). For new visual apps or full redesigns, follow the five-step [new design workflow](.agents/skills/he-plan/references/new-design.md). Collect peer references, build three mockups, apply the AI-look ban, run `python3 .hooks/hard-eng.py look <images> --critique --refs <refs>` to 9/10+, and polish across 375/390/768/1280 px.
4. **E2E:** Name each user journey and its planned proof, or why none applies.
5. **Readiness:** Pass the Draft baseline check, then the Ready check.

Pick a participation mode once: **Human-led** asks for one plan approval before building; **Autonomous** continues within your existing approval. For large coupled efforts, [Wayfinder](.agents/skills/he-plan/references/wayfinding.md) splits discovery into small decision tickets first.

<details>
<summary>Required plan fields validated by check</summary>

`check` validates these fields on new and edited plans in one pass. Untouched historical Complete plans keep their original format.

| Field | What it records |
| --- | --- |
| `Sources:` and rows | Every supplied source plus one row per role, screen, rule, and outcome ([HE-SOURCE-COVERAGE](.agents/skills/he/references/requirements.md#he-source-coverage)). Multiple or long sources get a second reader. |
| `Same cause:` | Earlier fixes of the same cause and every other place the bug can recur. |
| `Single source:` | The sole owner of each rule, constant, value, or type changed. |
| `Controls:` | For visible changes, each UI control mapped to a reused shared part under `ui_paths` or a `look`-verified new part. |
| `Handoff:` & `Delivery target:` | `Clarification` or `Approval`, plus authorized delivery target (`PR`, `Merge`, or `Deploy`). |
| `E2E:` | Real user-journey proof run before marking Complete (or why none applies). |
| `Real service:` | One real sandbox/staging run per changed outside-service call and handled refusal ([HE-REAL-SERVICE-RUN](.agents/skills/he/references/requirements.md#he-real-service-run)). |
| `Retro:` | Concrete prevention added for each failed check or review/user correction. |

</details>

Related skills: [Research](.agents/skills/research/SKILL.md), [Codebase Design](.agents/skills/codebase-design/SKILL.md), [UX guidance](.agents/skills/he-plan/references/ux.md).

## 3. Build

[HE Build](.agents/skills/he-build/SKILL.md) implements the approved plan on a task branch, one complete behavior at a time. Each behavior passes focused checks, [actual-diff review](.agents/skills/code-review/SKILL.md), and the planned [E2E](.agents/skills/e2e/SKILL.md) journey.

For visible web changes, run `python3 .hooks/hard-eng.py browser capture` at 390, 768, and 1280 px. It masks matching email and phone patterns inside individual DOM text nodes and form inputs (still inspect screenshots before sharing), draws boxes, and measures the DOM. Pure native Swift (AppKit, UIKit, SwiftUI, `.xib`/`.storyboard`) and Flutter UI changes pass with native captures verified by `python3 .hooks/hard-eng.py look` (plus `meetsGuideline` accessibility widget tests for Flutter). Mixed native-and-web changes, web/server markers, empty UI file lists, or reused web `look` records require measured `browser capture` proof instead.

Once all behaviors pass, run the integrated Complete check and record real proof in `PLAN.md`. Only live-deploy E2E proof may stay pending until Ship.

## 4. Ship

[HE Ship](.agents/skills/he-ship/SKILL.md) delivers up to your authorized target (**PR**, **Merge**, or **Deploy**). It supports GitHub and GitLab, including self-hosted instances and nested subgroups.

| Ship gate | What Hard Eng verifies |
| --- | --- |
| **Local `challenge` before push** | `python3 .hooks/hard-eng.py challenge` runs another agent CLI read-only (Claude: Codex, then Antigravity; Codex: Claude, then Antigravity; Antigravity: Codex, then Claude). `pre-push` blocks big `Complete`-plan pushes without a valid `challenge` and refuses shallow clones. |
| **PR/MR text check** | Check bodies locally via `python3 .hooks/hard-eng.py pr-text --body-file <file> --base <ref>` (or `--pr`). Requires `Undo:`, `Not checked:`, 2+ Mermaid diagrams (≤13 chars per label line), ≤6,000 visible chars, and ≤600 chars/line in one pass. |
| **UI evidence & privacy** | Visible changes attach before/after captures (including GitLab `/uploads/`) and a fresh hashed `Look review:` block with no local paths. Byte-identical web refactors record `N/A — unchanged` capture links in the plan's `ux_reference` and write `UI appearance: unchanged — <what you compared>` on one line in the PR body (no attachments or `Look review:` block). Agents follow [publication privacy](.agents/skills/he-ship/references/checks.md#publication-privacy) to omit secrets, personal data, and private project details. |
| **Guarded merge & cleanup** | `python3 .hooks/hard-eng.py ship` refuses branches behind base or running stale Hard Eng. It merges the verified SHA (rebase by default on GitHub, project merge settings on GitLab, merge commit for release/hotfix/join PRs, or allowed fallback), checks live delivery, and cleans up after merge. |
| **Commit cap** | PRs into the shipping base hold at most 100 commits. Non-quick checks warn from 80 ([HE-PR-COMMITS](.agents/skills/he/references/requirements.md#he-pr-commits)). |

## 5. Learn

[HE Learn](.agents/skills/he-learn/SKILL.md) runs a review at every task end. It also runs when a failure repeats, a bug escapes to the base branch, or a decision must last.

- **Checks beat prose:** Add a test, lint rule, or hook first. Edit a skill only when automation cannot catch the fault.
- **Repeat tracking:** The Stop hook logs failures in `.hard-eng/failures.json` and flags repeats across edits.
- **Scoped ADRs:** Every accepted ADR in `docs/adr/` lists `Applies to:` path prefixes so the Stop hook surfaces it on matching edits ([HE-ADR-SCOPE](.agents/skills/he/references/requirements.md#he-adr-scope)).

## Checks

`hard-eng.gates.json` defines every package's checks, reports, dependency graph, and budgets. Hard Eng finds monorepo packages and reads every tool's structured report. It blocks duplicate gates, plain `tsc --noEmit` already covered by strict typechecks, redundant child lockfile/scan gates, and invalid or non-JS circular `depends_on` edges.

### Language checks

| Stack | Tools | Key checks & extras |
| --- | --- | --- |
| **Python** | Ruff, Pyrefly, Pytest, Vulture, jscpd, Deptry, Import Linter | Format, lint, complexity, strict types, annotations, ≥70% coverage, Vulture/Deptry switch-off guards, duplicates, performance budget, boundaries. |
| **JS / TS** | Biome, TypeScript (`tsc`/`tsgo`), test runner, Fallow, React Doctor | Format/lint, focused-test check, strict types (`HE-UNTRUSTED-JSON`), ≥70% coverage, Fallow health & `.fallowrc.json` boundaries, duplicates, performance budget, Zod suggested. |
| **Deno** | Deno (`fmt`/`lint`/`check`/`test`/`audit`/`outdated`), Biome, jscpd, Semgrep | Locked install, strict types (`HE-UNTRUSTED-JSON`), Biome `typing-style`, coverage, duplicates, audit, freshness, Semgrep, performance budget. Auto-provisioned for `deno.json`/`deno.jsonc`. |
| **Dart / Flutter** | `dart format`/`analyze`/`test`, Dart Decimate, `flutter_skill_lints` | Format, analyzer, ≥70% coverage, dead code/duplicates, boundaries, `avoid_frame_deferral`, performance budget. |
| **Swift in Flutter** | `swift format`, `xcodebuild`, `xcresulttool`/`xccov`, jscpd, Semgrep | Applies to non-starter Swift in `ios/`/`macos/` with CocoaPods, Xcode test/perf reports, coverage, duplicates, and Semgrep. Plain SwiftPM/Xcode runs in basic mode. |
| **Rust (basic mode)** | Cargo/Clippy guards, Semgrep, OSV | Basic mode plus `HE-NO-SWITCH-OFF` guards (`allow`/`expect`/`ignore`, `RUSTFLAGS`, `clippy.toml`), 5 Rust `HE-HOT-PATH` rules, and idle build cleanup. |

### Shared checks

| Present in repo | Shared check |
| --- | --- |
| Any supported code | Gitleaks (working tree via hardlinks + Git history), Semgrep (60 `HE-HOT-PATH` + security rules), property-test & formal-prover switch-off guards, commit/PR attribution. |
| SQL / Supabase | Exact SQL lexer + chronological DDL/policy replay enforcing `(SELECT auth.uid()/jwt()/role())` RLS caching and table/policy invariants. |
| GitHub Actions | Actionlint, Zizmor, blocking-workflow rules, `mise` `GITHUB_TOKEN` auth guard, and Playwright cache/install warnings. |
| GitLab CI | `.gitlab-ci.yml` blocking-rule validation and pipeline checks. |
| Shell / Deploy / Lockfiles | ShellCheck, deployment config scan (such as Trivy), and OSV vulnerability scan. |

Checks run only for affected packages, their dependents, and shared gates. The scheduler runs independent gates and slow scanners in parallel and scales Semgrep `--jobs` automatically. It skips child packages covered by their own Semgrep gate and reuses passed PR/base checks when file trees match. Run static checks alone via `python3 .hooks/hard-eng.py check --static`, or inspect CI minutes via `python3 .hooks/hard-eng.py ci-usage --runs 150`.

<details>
<summary>CI, runners, sharding, and cache details</summary>

- **Merge enforcement:** Require the `hard-eng` check on GitHub rulesets or enable **Pipelines must succeed** on protected GitLab branches (`--no-verify` bypasses local hooks).
- **Pytest CI sharding:** Setting `"shards": 2..16` on a pytest gate splits CI on GitHub Actions and GitLab CI. Jobs run as `hard-eng-checks` (`--shard rest`), parallel `hard-eng-tests` (`--shard N`), and `hard-eng` (`--shard merge`). On GitHub Actions, shards install the Dart SDK only when their tests use Dart.
- **Self-hosted runners:** Generated GitHub workflows default to `ubuntu-latest` (and `macos-latest` for Swift). Private repos may set `CI_RUNS_ON` or `CI_MACOS_RUNS_ON`; keep both unset in public repos.
- **Swift job split:** Flutter repos with custom Swift split into `hard-eng-linux`, `hard-eng-apple` (only when Swift changes), and aggregator `hard-eng`.
- **Caches and bootstrap:** Workflows pin Bun, reuse pre-exported `MISE_*` and `BUN_INSTALL_CACHE_DIR` caches, install Python scanners in parallel, and keep `mise` authenticated via `GITHUB_TOKEN`.

</details>

<details>
<summary>Local speed, audits, mutation reports, and worktrees</summary>

- **Stop-hook quick checks:** Run format, lint, types, and current-files Gitleaks (plus install/`generated` when needed). For Dart, changed files analyze first and escalate to the package on findings or config/deletion edits.
- **Fast `pre-push`:** Enforces local `challenge` first and caches remote base lookups in one call. It reads `.gitmodules` instead of walking tracked trees, skips absent ADR scans, and runs local-cache `gitleaks` first outside CI.
- **Advisory audits:** Run `python3 .hooks/hard-eng.py bloat-audit` to rank test-only modules and thin wrappers for deletion. Run `python3 .hooks/hard-eng.py bug-audit` to rank bug-fix hotspots lacking property-based tests.
- **Mutation reports:** After pre-push checks pass, a report-only mutation pass flags untested changed lines (`pre_push_mutation_seconds`: 120 s). Run anytime with `python3 .hooks/hard-eng.py mutation --base <ref>`.
- **New worktrees:** The worktree hook symlinks ignored `.env*`, `.claude/settings.local.json`, and `CLAUDE.local.md`. It also copies ignored hook folders and initializes submodules.

</details>

More detail: [gates](.agents/skills/he/references/gates.md), [testing](.agents/skills/he/references/testing.md), [efficiency & profiling](.agents/skills/he/references/efficiency.md), [shipping](.agents/skills/he-ship/references/checks.md), [this repo's gate file](hard-eng.gates.json).

## Bundled skills

Hard Eng ships 20 skills under `.agents/skills/` (15 installed everywhere, 5 conditional on stack or host). Model and effort role defaults live in `.agents/models.json` and `.claude/rules/model-roles.md`.

| Group | Skills |
| --- | --- |
| **Core workflow (5)** | [he](.agents/skills/he/SKILL.md), [he-plan](.agents/skills/he-plan/SKILL.md), [he-build](.agents/skills/he-build/SKILL.md), [he-ship](.agents/skills/he-ship/SKILL.md), [he-learn](.agents/skills/he-learn/SKILL.md) |
| **Quality & design (6)** | [research](.agents/skills/research/SKILL.md), [codebase-design](.agents/skills/codebase-design/SKILL.md), [code-review](.agents/skills/code-review/SKILL.md), [security-review](.agents/skills/security-review/SKILL.md), [e2e](.agents/skills/e2e/SKILL.md), [writing-great-skills](.agents/skills/writing-great-skills/SKILL.md) |
| **Visual, docs & video (4)** | [visual-artifact](.agents/skills/visual-artifact/SKILL.md), [client-report](.agents/skills/client-report/SKILL.md), [product-walkthrough-video](.agents/skills/product-walkthrough-video/SKILL.md) *(manual)*, [marketing-video](.agents/skills/marketing-video/SKILL.md) *(manual)* |
| **Conditional stack/ops (5)** | [appwrite-backend](https://github.com/sgaabdu4/appwrite-backend/blob/master/skills/appwrite-backend/SKILL.md), [supabase-backend](.agents/skills/supabase-backend/SKILL.md), [building-flutter-apps](https://github.com/sgaabdu4/building-flutter-apps/blob/main/skills/building-flutter-apps/SKILL.md), [gitlab](.agents/skills/gitlab/SKILL.md), [trello-coordinator](.agents/skills/trello-coordinator/SKILL.md) |

## Rules and enforcement

Skills guide the agent; hooks and checks enforce what machines can verify. Plan checks validate required fields and declared proof, but cannot judge visual taste or prove every manual step happened. Hooks require host support and project trust.

| Trigger | What runs |
| --- | --- |
| **Session start** | Reports last update status and starts background updates plus idle branch and Rust build cleanup. |
| **Shell / tool hooks** | Blocks main-session foreground sleep polling ([HE-NO-FOREGROUND-POLL](.agents/skills/he/references/requirements.md#he-no-foreground-poll)) and unguarded `gh`/`glab` merges (PreToolUse + Codex rules). In Claude Code, adds preview notes to Artifact calls and warns after 3 repeated tool failures. |
| **Agent stops** | Validates plan handoff and runs quick checks on this session's changes. |
| **`git push`** | Blocks direct pushes to base, enforces local `challenge` on big `Complete`-plan branches, and runs isolated worktree checks. When the branch and remote base set `pre_push_checks` `"ci"`, full checks move to CI while local push runs commit-history secrets plus plan, changed-line text, and local `Complete` UI proof checks on newly pushed changes (and quick checks plus mutation when budgeted). |
| **`git worktree add`** | Syncs ignored local env/settings files, copies ignored hook folders, and initializes submodules. |
| **CI (GitHub / GitLab)** | Runs affected packages, dependents, and shared scans; blocks merges on any failure. |

```mermaid
flowchart LR
  subgraph Triggers
    A["Agent stops"]
    B["Manual check"]
    C["git push"]
    D["CI"]
  end
  A --> Q["Quick checks"]
  B --> F["Full checks"]
  C --> I["Push checks"]
  D --> F
  Q & F & I --> R{"All green?"}
  R -->|Yes| OK["Continue"]
  R -->|No| FIX["Show cause;<br>fix it"]
```

<details>
<summary>CLI command quick reference (21 commands)</summary>

| Command | Purpose |
| --- | --- |
| `python3 .hooks/hard-eng.py check` | Run full checks (`--quick`, `--static`, `--plan-stage`, `--base`, `--shard`, `--only-language`, `--skip-language`). |
| `python3 .hooks/hard-eng.py adopt` | Record pre-existing allowed findings once in `hard-eng.debt.json`. |
| `python3 .hooks/hard-eng.py challenge` | Run read-only cross-agent adversarial review on your branch. |
| `python3 .hooks/hard-eng.py ship` | Run guarded PR/MR ready, merge, and delivery verification on GitHub or GitLab. |
| `python3 .hooks/hard-eng.py pr-text --body-file <file> --base <ref>` | Validate a local PR/MR body file or live `--pr` in one pass. |
| `python3 .hooks/hard-eng.py browser capture` | Drive `agent-browser` (`--session`, `capture`, `measure`, `signin`) for real web proof. |
| `python3 .hooks/hard-eng.py look <images>` | Run fresh cross-agent visual review (`--plan`, `--dispute`, `--critique --refs`). |
| `python3 .hooks/hard-eng.py ui-library --write` | Write or update `UI-LIBRARY.md` from `ui_library` folders. |
| `python3 .hooks/hard-eng.py text-walls` | List UI text blocks over word/sentence limits (`--stdin` for server strings). |
| `python3 .hooks/hard-eng.py hot-paths` | List `HE-HOT-PATH` and SQL RLS findings across the repository or named files. |
| `python3 .hooks/hard-eng.py bloat-audit` | Rank test-only modules, thin wrappers, and pass-through review candidates. |
| `python3 .hooks/hard-eng.py bug-audit` | Rank surviving bug-fix hotspots lacking property-based tests. |
| `python3 .hooks/hard-eng.py mutation --base <ref>` | Flag changed lines missed by tests via small injected faults. |
| `python3 .hooks/hard-eng.py ci-usage --runs 150` | Report billed CI minutes by workflow and job. |
| `python3 .hooks/hard-eng.py update` / `update-pr` | Prepare `hard-eng/update`, or open and auto-merge the update PR (`--no-merge`). |
| `python3 .hooks/hard-eng.py gap-issue` | File a GitHub issue for a missing language check printed by setup. |
| `python3 .hooks/hard-eng.py impact` / `pre-push` / `session` / `stop` | Internal CI impact, push hook, session-start hook, and stop hook entry points. |

</details>

### Rule quick reference

Canonical definitions live in the [requirement registry](.agents/skills/he/references/requirements.md). Fill in [PRODUCT.md](PRODUCT.md) and [DESIGN.md](DESIGN.md) for your repository.

| Rule | Short meaning | Enforced by |
| --- | --- | --- |
| [HE-REQUIREMENT-REGISTRY](.agents/skills/he/references/requirements.md#he-requirement-registry) | Each rule has one canonical registry entry; other files cite its ID. | Check |
| [HE-COVERAGE-MIN](.agents/skills/he/references/requirements.md#he-coverage-min) | Package test suites cover at least 70% of lines. | Check |
| [HE-FILE-LENGTH](.agents/skills/he/references/requirements.md#he-file-length) | Handwritten source and test files stay within 1,000 lines without a reviewed exception. | Check |
| [HE-PERFORMANCE-SUITE](.agents/skills/he/references/requirements.md#he-performance-suite) | Each language package runs a timed performance suite or records a reviewed exception. | Check |
| [HE-DEBT-SHRINK-ONLY](.agents/skills/he/references/requirements.md#he-debt-shrink-only) | Record adoption debt once in `hard-eng.debt.json`; it may only shrink. | Check |
| [HE-COMMENT-LINES](.agents/skills/he/references/requirements.md#he-comment-lines) | No multi-line comment blocks or `TODO`/`FIXME`/`HACK`/`XXX` markers in source comments. | Check |
| [HE-NO-SWITCH-OFF](.agents/skills/he/references/requirements.md#he-no-switch-off) | No suppressions, skips, focused tests, retries, weakened tool settings, or net assertion loss. | Check |
| [HE-NAMED-MARKDOWN](.agents/skills/he/references/requirements.md#he-named-markdown) | Another file must name every non-standard Markdown file, or delete it. | Check |
| [HE-UI-SOURCE](.agents/skills/he/references/requirements.md#he-ui-source) | Blocks raw tokens, `transition: all`, bad imports, duplicate keys, raw base elements outside `ui_library`, stale `UI-LIBRARY.md`, and token drift. | Check |
| [HE-NO-TEXT-WALLS](.agents/skills/he/references/requirements.md#he-no-text-walls) | Screen copy stays within 25 words and 3 sentences per block (≤20 words/sentence); `text-walls` checks it. | Check |
| [HE-UNTRUSTED-JSON](.agents/skills/he/references/requirements.md#he-untrusted-json) | Parsed JS/TS/Deno JSON stays `unknown` until runtime validation. | Check |
| [HE-ADR-SCOPE](.agents/skills/he/references/requirements.md#he-adr-scope) | Active ADRs declare `Applies to:` path prefixes and update when covered files disappear. | Check |
| [HE-NO-FOREGROUND-POLL](.agents/skills/he/references/requirements.md#he-no-foreground-poll) | Long jobs run in the background; shell hooks block foreground sleep polling. | Check |
| [HE-REAL-APP-PREVIEW](.agents/skills/he/references/requirements.md#he-real-app-preview) | Edits to existing screens use real-app before/after captures, never hand-made mocks. | Check |
| [HE-HOT-PATH](.agents/skills/he/references/requirements.md#he-hot-path) | 60 Semgrep rules, Flutter frame-deferral checks, and SQL RLS checks block slow patterns. | Check |
| [HE-PR-COMMITS](.agents/skills/he/references/requirements.md#he-pr-commits) | Shipping-base PRs cap at 100 commits and warn from 80. | Check |
| [HE-SOURCE-COVERAGE](.agents/skills/he/references/requirements.md#he-source-coverage) | Plans trace every user-provided source item with status rows and second-reader checks. | Check |
| [HE-REAL-SERVICE-RUN](.agents/skills/he/references/requirements.md#he-real-service-run) | Changed outside-service calls run once against a real sandbox/staging service before Complete. | Check |
| [HE-OUTPUT-PLAIN](.agents/skills/he/references/requirements.md#he-output-plain) | User-facing text uses plain, active, simplified technical English. | Guidance |
| [HE-YAGNI](.agents/skills/he/references/requirements.md#he-yagni) | Add files, deps, abstractions, or state only for an agreed current requirement. | Guidance |
| [HE-SEND-LIMIT](.agents/skills/he/references/requirements.md#he-send-limit) | Unattended senders cap sends per period or deduplicate by stable event ID. | Guidance |
| [HE-SLOWNESS-BUG](.agents/skills/he/references/requirements.md#he-slowness-bug) | Stop dragging builds, tests, or checks, find the bottleneck, and fix it first. | Guidance |

## Security

- Semgrep scans source code; Gitleaks scans files and commit history; OSV scans lockfiles and images.
- Scanners cover only what they inspect; they never replace server-side authorization or secret rotation.
- [Security Review](.agents/skills/security-review/SKILL.md) audits trust-boundary changes (auth, permissions, keys, payments, uploads, personal data).
- Passing checks never grant permission to publish, spend money, or change access.

## Read next

- [Product intent and boundaries](PRODUCT.md)
- [Technical component overview](DESIGN.md)
- [Current verification, decisions, and acceptance gaps](DECISION.md#current-status)
- [Full requirement registry](.agents/skills/he/references/requirements.md)
