<img src="assets/readme/hard-eng-hero.png" alt="Hard Eng" width="100%">

# Hard Eng

**Strict workflow, hooks, and checks for one developer building with coding agents.**

- **Supported agents:** **Claude Code**, **Codex**, and **Antigravity**.
- **Four build stages:** **Setup** → **Plan** → **Build** → **Ship**.
- **Fifth stage (Learn):** Runs a task-end review, and fires when failures repeat, bugs escape to base, or decisions must last.

```mermaid
flowchart LR
  S["1. Setup"] --> P["2. Plan"] --> B["3. Build"] --> H["4. Ship"]
  P -.-> L["5. Learn"]
  B -.-> L
  H -.-> L
```

> **Alpha.** Some hooks and checks still have limits. See [verified behavior and open gaps](DECISION.md#current-status).

[Setup](#1-setup) · [Plan](#2-plan) · [Build](#3-build) · [Ship](#4-ship) · [Learn](#5-learn) · [Checks](#checks) · [Skills](#bundled-skills) · [Rules](#rules-and-enforcement) · [Security](#security)

## Why Hard Eng is strict

Hard Eng blocks bad code instead of printing ignorable warnings:

- **Whole-repo scope:** Full `check` scans every tracked file and non-ignored new file. Stop-hook quick checks inspect only this session's edits. When a `Regression:` row of a plan names a file that the branch changed, they also judge the commit order of the branch and prove that row.
- **No switch-offs:** Inline suppressions, skipped or focused tests, retries, and weakened configs fail across all supported tools, Rust, Deno, and CI ([HE-NO-SWITCH-OFF](.agents/skills/he/references/requirements.md#he-no-switch-off)). Generated output and installed Hard Eng folders (`.hooks/`, `.agents/`, `.claude/`) stay exempt.
- **Fix the root cause:** Known slow patterns ([HE-HOT-PATH](.agents/skills/he/references/requirements.md#he-hot-path)) and dragging builds or tests ([HE-SLOWNESS-BUG](.agents/skills/he/references/requirements.md#he-slowness-bug)) fail as bugs to fix first.
- **Zero clutter, single-pass errors:** Multi-line comment blocks, `TODO`/`FIXME`/`HACK`/`XXX` comments ([HE-COMMENT-LINES](.agents/skills/he/references/requirements.md#he-comment-lines)), and unreferenced Markdown files ([HE-NAMED-MARKDOWN](.agents/skills/he/references/requirements.md#he-named-markdown)) fail. Static, plan, and PR checks list every fault in one pass.
- **Shrink-only debt:** The install change records old findings in `hard-eng.debt.json`; at a Hard Eng update, `update-pr` records rule findings and the new lines of gates whose entry, tool pin or config the release changed. Each record is a schedule: each later PR runs `python3 .hooks/hard-eng.py adopt` and keeps each schedule at most its first count less a tenth per counted PR, so it ends in 10 PRs ([HE-DEBT-SHRINK-ONLY](.agents/skills/he/references/requirements.md#he-debt-shrink-only)).

## 1. Setup

Run in your repository root:

```sh
curl -fsSL https://raw.githubusercontent.com/sgaabdu4/hard-eng/main/setup.sh | sh
```

### Start a new project

In an empty repo, pass `--new STACK`:

```sh
curl -fsSL https://raw.githubusercontent.com/sgaabdu4/hard-eng/main/setup.sh | sh -s -- --new vite
```

| Stack | What you get |
| --- | --- |
| `vite` | React + Vite single-page app with Bun. |
| `nextjs` | Next.js App Router + Tailwind with Bun. |
| `opennext` | Next.js on Cloudflare Workers via OpenNext with Bun. |
| `flutter` | Flutter + Riverpod, codegen, and localization. |
| `python` | Python app with `uv`. |

### What setup does

| Repository state | What setup does |
| --- | --- |
| **Empty** | Stops and asks for `--new STACK`. |
| **Python, JS/TS, Deno, Dart/Flutter** | Installs rules, skills, hooks, and checks. Keeps your files; reports real conflicts. |
| **Other languages** *(Rust, Go, Java/Kotlin, Ruby, PHP, .NET, standalone Swift, C/C++, shell)* | Installs basic mode: rules, skills, hooks, CI, Gitleaks, Semgrep, and OSV (when a supported lockfile exists). Rust also gets switch-off and 5 `HE-HOT-PATH` checks. Prints `Gap:` lines for `gap-issue`. |
| **Already installed** | Prepares a one-commit local `hard-eng/update` branch when a newer CI-verified release exists. |

In every installed repository, setup also:

- **Shared rules:** Prepends rules to `AGENTS.md` (read natively by Codex, Antigravity, and Claude Code v2.1.277+).
- **MCP detection:** Connects Appwrite, Supabase, Sentry, Dart, and Marionette (pinned to `pubspec.lock` in Flutter apps).
- **Antigravity MCP sync:** Mirrors compatible custom servers from `.mcp.json` and `.codex/config.toml` into `.agents/mcp_config.json`, keeping non-retired entries intact.
- **Conditional skills:** Installs stack skills only when detected ([see Bundled skills](#bundled-skills)); `trello-coordinator` installs only with root `trello.json`.
- **CI workflows:** Generates or preserves `.github/workflows/hard-eng.yml` or `.gitlab-ci.yml`; never pushes.
- **Next steps:** Start a new agent session so skills and MCP load. `git push` stays blocked until `hard-eng.gates.json` sets `shipping` ([shipping setup](.agents/skills/he-ship/references/checks.md)).

### Agent host setup

| Agent | Post-setup notes |
| --- | --- |
| **Claude Code** | Writes `.mcp.json` and approves servers in `.claude/settings.json`. Trust the main repo folder so worktrees inherit approvals. |
| **Codex** | Writes `.codex/rules/hard-eng.rules`. Trust the project and run `/hooks` after hook updates (`--yolo` skips hooks; [Codex hook trust](https://learn.chatgpt.com/docs/hooks#review-and-trust-hooks)). |
| **Antigravity** | Writes `.agents/hooks.json` and `.agents/mcp_config.json` (no `"type"` field). New MCP servers need a new session and may take one follow-up turn. |

### Requirements

| Tool | Notes |
| --- | --- |
| **Git, `curl`, `uv`, Bun, Python 3.12 or later** | Bun installs check tools across every stack. |
| **Stack SDKs** | Flutter for Dart; Xcode on macOS for Swift in Flutter apps. |
| **Forge CLI (`gh` or `glab`)** | `gh` for GitHub (and `gap-issue`); `glab` for GitLab (self-hosted and nested subgroups supported). |

<details>
<summary>More setup details: --new steps, web stack choice, CLAUDE.md cleanup, and automatic updates</summary>

#### What `--new` does

1. **Scaffold:** Runs official tool (`vite`/`nextjs`/`opennext` pinned; Flutter and `uv` at installed versions).
2. **Green baseline:** Adds starter tests, a budgeted performance suite, and boundary rules.
3. **Linter:** Replaces other JS linters with Biome.
4. **Exact pins:** Web stacks pin releases ≥2 days old; Flutter uses pub; Python uses `uv lock`.
5. **Commit + install:** Commits scaffold, then installs Hard Eng. You still fill in `PRODUCT.md` and `DESIGN.md`.

#### Choosing a web stack

- **Next.js:** Public pages needing SEO or fast first load, or one repo for pages and server code.
- **React + Vite:** Apps behind login, internal tools, or frontends with a separate backend.

#### `CLAUDE.md` cleanup

- **Auto-removed:** Claude files that only import or link to `AGENTS.md`.
- **Blocked:** Any other `CLAUDE.md` or `CLAUDE.local.md` (including parent/nested folders).
- **Fix:** Move shared rules to `AGENTS.md`, move private rules outside the repo (e.g. `~/.claude/CLAUDE.md`), and delete the file.

#### How updates work

- **Background check:** SessionStart reports the last status and starts the next check in `.hard-eng/update.log`. It also prunes merged branches idle ≥24h and idle Rust build folders, skipping stashes, open PRs, and active processes.
- **Isolated branch:** Builds in a separate worktree from the remote base; leaves one commit on local `hard-eng/update` without touching your branch.
- **Open & merge:** Run `python3 .hooks/hard-eng.py update-pr` (`--no-merge` prints the merge command). Checks that new hooks load the branch's gate and debt files before pushing.
- **Safety:** Reads only tracked remote-base files; stops before overwriting untracked/ignored local files; never weakens checks on refusal.

```mermaid
flowchart TD
  A["Run setup in<br>repo root"] --> B{"Hard Eng<br>installed?"}
  B -->|No| C{"Project<br>files?"}
  C -->|No| N["Ask for<br>stack; rerun<br>--new STACK"]
  N --> I
  C -->|Yes| I["Install Hard<br>Eng; keep<br>your files"]
  I --> X{"Conflicts?"}
  X -->|Yes| R["Report<br>conflict<br>and stop"]
  X -->|No| S["Start a new<br>agent session"]
  B -->|Yes| U{"Newer<br>verified<br>release?"}
  U -->|No| K["Keep current<br>version"]
  U -->|Yes| V["Prepare<br>hard-eng/<br>update commit"]
  V --> P["Run update-pr<br>for PR/MR"]
```

</details>

Details: [setup.sh](setup.sh) · [setup.py](setup.py) · [new_project.py](new_project.py) · [integrations](.agents/skills/he/references/integrations.md).

## 2. Plan

- **Auto-routing:** `he` routes every stage automatically; no need to call skills by name.
- **Size check:** `check` compares your branch to merge base and prints `Size: small` or `Size: big, because ...`. Big changes without a `PLAN.md` stop before running gates.
- **Existing plans:** Always validated in one pass, even on small changes.
- **Dependency bots (CI):** Verified `dependabot[bot]` and `renovate[bot]` PRs skip PR text checks, and skip `PLAN.md` when editing only dependency manifests and lockfiles.

**Small change criteria** (docs-only, or **all four** hold):

- **Size:** ≤20 changed lines across ≤3 non-doc files. Lines added to a normal test file do not count.
- **Files:** No added, deleted, renamed, or binary files. Exception: up to 3 files renamed with no edit, when import lines of app code follow them. Those lines do not count. A move, a test file, a file that a tool may find by its name or folder (such as `index`, or a file below `api`, `app` or `pages`) and a file beside another of the old or new name stay big. A new normal test file is also allowed; it counts as a file.
- **Normal test file:** A runner collects it by its name (`test_*.py`, `*_test.py`, `*.test.ts`, `*.spec.tsx`, `*_test.dart`, `*_test.go`), and no other file imports or names it: apart from documents, no file uses its name without the ending as a word, except in a `def` or `class` of that name (a Go test needs no such search). A tool that loads files by a pattern, such as `import.meta.glob`, is not seen. A helper, fixture or `conftest.py` is not one, nor is a file below a folder such as `fixtures`, `pages`, `api`, `plugins` or `migrations`. A file with an added line that can switch a test off or loosen a run (skip, `only`, ignore, timeout, retry) is not one.
- **Protected paths:** No edits to dependencies (except a `bun.lock` that only moves packages of this repository), CI, Hard Eng folders, gate/instruction files, or database/backend configs (`Deno`, `Prisma`, `Appwrite`, `Supabase`, `*.sql`, `migrations/`).
- **Tests:** No removed test lines (blank lines and non-test imports excluded). Exception: a line replaced in place, when only a quoted text differs. App code must change that text in the same way at a place that a person sees: in a common HTML element, in its `title`, `alt`, `label`, `aria-label` or `placeholder`, or in a Dart `Text`. Each other changed line of app code must be such a change too. A text in a constant, a locale file or Python does not count.

**[HE Plan](.agents/skills/he-plan/SKILL.md) steps:**

1. **Research:** Read the codebase and verify current facts at the source.
2. **Scope:** Set outcome and non-goals; ask only decisions that change the result.
3. **UX:** Capture real-app before/after screens for edits to existing views ([HE-REAL-APP-PREVIEW](.agents/skills/he/references/requirements.md#he-real-app-preview)). For new visual apps or full redesigns, run the 5-step [new design workflow](.agents/skills/he-plan/references/new-design.md) (peer refs, 3 mockups, AI-look ban, `python3 .hooks/hard-eng.py look <images> --critique --refs <refs>` to 9/10+, polish at 375/390/768/1280 px).
4. **E2E:** Name each user journey and its planned proof (or why none applies).
5. **Readiness:** Pass the Draft baseline check, then the Ready check.

```mermaid
flowchart TD
  A["Request"] --> S{"Big change or<br>plan exists?"}
  S -->|Small| H["Ready for<br>Build"]
  S -->|Yes| B["Research,<br>scope, or<br>Wayfinder"]
  B --> C["UX ref or<br>5-step design<br>+ proof plan"]
  C --> D{"Draft<br>baseline<br>passes?"}
  D -->|No| R["Fix baseline<br>in own PR/MR;<br>merge & pass<br>base checks"]
  R --> A
  D -->|Yes| E{"Ready check<br>passes?"}
  E -->|No| B
  E -->|Yes| F{"Participation<br>mode"}
  F -->|Human-led| G["Approve plan<br>once"]
  F -->|Autonomous| H
  G --> H
```

- **Participation mode (pick once):** **Human-led** asks for one plan approval before Build; **Autonomous** proceeds within prior approval.
- **Complex work:** [Wayfinder](.agents/skills/he-plan/references/wayfinding.md) splits coupled unknowns into small research and decision tickets first.

<details>
<summary>Required plan fields validated by check</summary>

`check` validates these fields on new and edited plans in one pass; untouched historical Complete plans keep their original format.

| Field | What it records |
| --- | --- |
| `Sources:` and rows | Every supplied source + one row per role, screen, rule, and outcome ([HE-SOURCE-COVERAGE](.agents/skills/he/references/requirements.md#he-source-coverage)). Multiple or long sources need a second reader. |
| `Same cause:` | Earlier fixes of the same cause and every other place the bug can recur. |
| `Single source:` | Sole owner of each rule, constant, value, or type changed. |
| `Controls:` | Each visible-change control mapped to a reused shared part under `ui_paths` or a `look`-verified new part that a person said yes to. |
| `Handoff:` & `Delivery target:` | `Clarification` or `Approval`, plus authorized target (`PR`, `Merge`, or `Deploy`). |
| `E2E:` | Real user-journey proof run before Complete (or why none applies). |
| `Real service:` | One real sandbox/staging run per changed outside-service call and handled refusal ([HE-REAL-SERVICE-RUN](.agents/skills/he/references/requirements.md#he-real-service-run)). |
| `Retro:` | Concrete prevention added for each failed check or review/user correction. |

</details>

Related: [Research](.agents/skills/research/SKILL.md) · [Codebase Design](.agents/skills/codebase-design/SKILL.md) · [UX guidance](.agents/skills/he-plan/references/ux.md).

## 3. Build

- **Incremental delivery:** [HE Build](.agents/skills/he-build/SKILL.md) builds on a task branch, one complete behavior at a time.
- **Per-behavior proof:** Focused checks + [actual-diff review](.agents/skills/code-review/SKILL.md) + planned [E2E](.agents/skills/e2e/SKILL.md) journey.
- **Web UI captures:** Run `python3 .hooks/hard-eng.py browser capture` at 390, 768, and 1280 px. Masks matching email/phone patterns in individual DOM text nodes and form inputs (still inspect screenshots), draws boxes, and measures the DOM.
- **Native UI proof:** Pure native Swift (AppKit, UIKit, SwiftUI, `.xib`/`.storyboard`) and Flutter UI changes pass with native captures verified by `python3 .hooks/hard-eng.py look` (plus `meetsGuideline` widget tests on Flutter). Mixed native+web changes, web/server markers, empty UI file lists, or reused web `look` records require measured `browser capture` proof.
- **Completion:** Run the integrated Complete check and record real proof in `PLAN.md`. Only live-deploy E2E proof may stay pending until Ship.

```mermaid
flowchart LR
  A["Approved plan<br>or small task"] --> B["Build one<br>behavior"]
  B --> C{"Checks, diff<br>review, E2E,<br>UI proof?"}
  C -->|No| D["Fix the cause"]
  D --> B
  C -->|Yes,<br>more work| B
  C -->|Yes,<br>done| E{"Complete<br>check passes?"}
  E -->|No| D
  E -->|Yes| F["Ready for<br>Ship"]
```

## 4. Ship

[HE Ship](.agents/skills/he-ship/SKILL.md) delivers up to your authorized target (**PR**, **Merge**, or **Deploy**) on **GitHub** or **GitLab** (including self-hosted instances and nested subgroups).

```mermaid
flowchart TD
  A["Ready for<br>Ship"] --> L{"Big change?"}
  L -->|Yes| CH["Run local<br>challenge"]
  CH -->|Open findings| X["Fix in Build"]
  CH -->|Partial base| CH
  CH -->|Full pass or<br>full not done| B["Push, check<br>pr-text,<br>open PR/MR"]
  L -->|Small| B
  B --> C{"CI & ship<br>ready pass?"}
  C -->|Pending| C
  C -->|Code or CI<br>failure| X
  C -->|PR text or<br>stale proof| P["Refresh proof<br>if stale;<br>edit PR body"]
  P --> C
  C -->|Stale base or<br>Hard Eng| U["Merge update<br>PR if stale;<br>then rebase<br>& reverify"]
  C -->|Yes| D{"Target"}
  D -->|PR/MR| E["Report PR/MR"]
  D -->|Merge| F["ship merge;<br>verify base"]
  D -->|Deploy| G["ship merge;<br>verify base<br>& live app"]
  F --> K["Clean up task"]
  G --> K
```

Before shipping, Hard Eng verifies:

- **`challenge` before push:** inside an agent session, `python3 .hooks/hard-eng.py challenge` first asks the agent whether its harness can start a separate session on another agent or model. That session takes its task from Hard Eng and hands its answer to Hard Eng, and no record is written when the checkout changed during the review. `challenge --local` runs another agent CLI read-only (Claude: Codex, then Antigravity; Codex: Claude, then Antigravity; Antigravity: Codex, then Claude; falls back to a fresh host session). `pre-push` blocks big `Complete`-plan pushes when `challenge` is missing, does not cover the branch, or has unanswered findings (and refuses shallow clones); a valid full-branch `not done` record passes when disclosed in the PR.
- **PR/MR text check:** Validate locally via `python3 .hooks/hard-eng.py pr-text --body-file <file> --base <ref>` (or `--pr`). Requires `Undo:`, `Not checked:`, 2+ Mermaid diagrams (≤13 chars per label line), ≤6,000 visible chars, and ≤600 chars/line in one pass.
- **UI evidence & privacy:** Visible changes attach before/after captures (including GitLab `/uploads/`) and a fresh hashed `Look review:` block with no local paths. Byte-identical web refactors record `N/A — unchanged` capture links in `ux_reference` and write `UI appearance: unchanged — <what you compared>` on one line in the PR body (no attachments or `Look review:` block). Agents apply [publication privacy](.agents/skills/he-ship/references/checks.md#publication-privacy).
- **Guarded merge & cleanup:** `python3 .hooks/hard-eng.py ship` refuses branches behind base or running stale Hard Eng. It merges the verified SHA (rebase on GitHub by default, project merge settings on GitLab, merge commit for release/hotfix/join PRs, or allowed fallback). Then it verifies live delivery and cleans up.
- **Commit cap:** PRs into the shipping base hold ≤100 commits; non-quick checks warn from 80 ([HE-PR-COMMITS](.agents/skills/he/references/requirements.md#he-pr-commits)).

## 5. Learn

[HE Learn](.agents/skills/he-learn/SKILL.md) runs a task-end review, and activates on repeated failures, base-branch bugs, or lasting decisions.

```mermaid
flowchart LR
  A["Task end,<br>failure, or<br>decision"] --> B{"Trigger"}
  B -->|Task end| R["Review & sort<br>failures and<br>corrections"]
  B -->|Repeat fail<br>or base bug| D["Add failing<br>check first;<br>fix cause"]
  B -->|Lasting<br>decision| E["Write scoped<br>ADR in<br>docs/adr/"]
  D --> F["Resume task"]
  E --> F
```

- **Checks beat prose:** Add a test, lint rule, or hook first; edit a skill only when automation cannot catch the fault.
- **Repeat tracking:** The Stop hook logs failures in `.hard-eng/failures.json` and flags repeats across edits.
- **Scoped ADRs:** Accepted records in `docs/adr/` declare `Applies to:` path prefixes so the Stop hook surfaces them on matching edits ([HE-ADR-SCOPE](.agents/skills/he/references/requirements.md#he-adr-scope)).

## Checks

- **Single config:** `hard-eng.gates.json` defines checks, structured reports, package `depends_on` graph, and budgets.
- **Monorepo-aware:** Detects supported packages automatically and inspects every tool's structured report, not just exit codes.
- **Gate hygiene:** Blocks duplicate gates, plain `tsc --noEmit` already covered by strict typechecks, redundant workspace-child lockfile/vulnerability/freshness gates, and invalid or non-JS circular `depends_on` edges.

### Language checks

| Stack | Required checks | Tools | Extra checks when applicable |
| --- | --- | --- | --- |
| **Python** | Format, lint, complexity, strict types, annotations, tests + ≥70% coverage, dead code, duplicates, dependencies, performance budget. | Ruff, Pyrefly, Pytest, Vulture, jscpd, Deptry. | Import Linter (when import roots exist); strict Vulture and Deptry switch-off guards. |
| **JS / TS** | Format & lint, focused-test check, strict types (`HE-UNTRUSTED-JSON`), typing style, tests + ≥70% coverage, dead code + `.fallowrc.json` boundaries, duplicates, performance budget. | Biome, TypeScript (`tsc`/`tsgo`), test runner, Fallow. *(Zod suggested.)* | React Doctor for React; existing `build`, UI, integration, generated, boundary, and `check:fallow` scripts. |
| **Deno** *(e.g. Supabase Edge Functions)* | Locked install, format, lint, strict types (`HE-UNTRUSTED-JSON`), typing style, tests + coverage, duplicates, audit, freshness, Semgrep, performance budget. | Deno (`install`/`fmt`/`lint`/`check`/`test`/`audit`/`outdated`), Biome, jscpd, Semgrep. | Provisioned only when `deno.json`/`deno.jsonc` exists; parent JS Biome and Fallow skip child Deno groups. |
| **Dart / Flutter** | Format, analyzer, tests + ≥70% coverage, dead code, duplicates, architecture boundaries, frame-deferral check, performance budget. | `dart format`/`analyze`/`test`, Dart Decimate, `flutter_skill_lints`. | Boundary rules need real project prefixes; app builds and device proof stay project tasks. |
| **Swift in Flutter (`ios/`, `macos/`)** | Format & lint, Xcode build + tests + coverage, duplicates, Semgrep, performance or reviewed `performance_exception`. | `swift format`, `xcodebuild`, `xcresulttool`/`xccov`, jscpd, Semgrep. | CocoaPods (`pod install --deployment`). Non-starter Swift only; plain SwiftPM/Xcode stays in basic mode. |
| **Rust (basic mode)** | Switch-off guards (`allow`/`expect`/`ignore`, `RUSTFLAGS`, `clippy.toml`), 5 Rust `HE-HOT-PATH` rules, Semgrep, OSV (with lockfile). | Cargo/Clippy guards, Semgrep, OSV. | Idle Rust build folders cleaned at session start. |

### Shared checks

| Present in repo | Shared check |
| --- | --- |
| **Any supported code** | Gitleaks (working tree via hardlinks + Git history; never switchable off), Semgrep (60 `HE-HOT-PATH` + security rules), property-test & formal-prover switch-off guards, commit/PR attribution. |
| **Gate config (`hard-eng.gates.json`)** | Gate hygiene: no duplicate gates, subsumed plain `tsc --noEmit`, redundant workspace-child lockfile/scan gates, or invalid/non-JS circular `depends_on` edges. |
| **SQL / Supabase** | Exact SQL lexer + chronological DDL/policy replay enforcing `(SELECT auth.uid()/jwt()/role())` RLS caching and table/policy invariants. |
| **GitHub workflows** | Actionlint, Zizmor, blocking-workflow rules, `mise` `GITHUB_TOKEN` auth guard, Playwright cache warnings. |
| **GitLab CI** | `.gitlab-ci.yml` blocking-rule validation. |
| **Shell scripts** | ShellCheck. |
| **Deploy configs** | Deployment config scan (such as Trivy). |
| **Lockfiles** | OSV vulnerability scan. |

- **Parallel execution:** Runs affected packages, dependents, and shared gates concurrently within CPU and memory budgets; scales Semgrep `--jobs` automatically; skips child packages covered by their own Semgrep gate.
- **Check reuse:** Reuses passed PR or base-commit checks when file trees match.
- **Quick CLI:** `python3 .hooks/hard-eng.py check --static` runs analyzers without tests; `python3 .hooks/hard-eng.py ci-usage --runs 150` reports billed GitHub Actions minutes.

<details>
<summary>Advanced check details: CI runners, sharding, Swift jobs, caches, audits, mutation, and worktrees</summary>

- **Merge enforcement:** Require the `hard-eng` check in GitHub rulesets or enable **Pipelines must succeed** on protected GitLab branches (`--no-verify` bypasses local hooks).
- **Pytest CI sharding:** `"shards": 2..16` splits CI into `hard-eng-checks` (`--shard rest`), parallel `hard-eng-tests` (`--shard N`), and `hard-eng` (`--shard merge`) on GitHub Actions and GitLab CI. On GitHub Actions, shards install Dart only when their tests use Dart.
- **Self-hosted runners:** Default to `ubuntu-latest` (and `macos-latest` for Swift). Private repos may set `CI_RUNS_ON` or `CI_MACOS_RUNS_ON`; keep both unset in public repos. A self-hosted runner may set the environment variable `HARD_ENG_GATE_STORE` to a folder that stays between jobs: the check then keeps the record of passed gates in its own subfolder for each repository, so a new PR reuses earlier passes, and the workflow skips the steps that restore and save that record. Every job that can write to that folder can also write a pass that later checks accept, so set it only on a runner whose jobs are all trusted to give gate verdicts.
- **Swift job split:** Flutter repos with custom Swift split into `hard-eng-linux`, `hard-eng-apple` (only when Swift changes), and aggregator `hard-eng`.
- **Caches & bootstrap:** Workflows pin Bun, reuse pre-exported `MISE_*` and `BUN_INSTALL_CACHE_DIR` caches, install Python scanners in parallel, and require `GITHUB_TOKEN` on `mise` steps.
- **Stop-hook quick checks:** Run format, lint, types, and current-files Gitleaks (plus install/`generated` when needed). Dart analyzes changed files first and escalates on findings or config/deletion edits. In changed files they also apply the full check's one-file text rules: comment markers and constraint phrases, test clocks, fixed waits and positional selectors, journey backend writes, stacked AI retries and workflow token, secret-upload and reuse faults. A `Regression:` row that names a changed file of the branch also gets its commit order judged and, once its test is committed and its fix is written, its proof.
- **Fast `pre-push`:** Enforces local `challenge` first, caches remote base lookups in one call, reads `.gitmodules` instead of walking trees, skips absent ADR scans, and runs local-cache `gitleaks` outside CI.
- **Advisory audits:** `python3 .hooks/hard-eng.py bloat-audit` ranks test-only modules and thin wrappers; `python3 .hooks/hard-eng.py bug-audit` ranks bug-fix hotspots lacking property-based tests.
- **Mutation reports:** Report-only mutation pass flags untested changed lines after pre-push checks pass (`pre_push_mutation_seconds`: 120 s); under `pre_push_checks: "ci"`, neither pre-push nor CI runs it. Run anytime via `python3 .hooks/hard-eng.py mutation --base <ref>`.
- **New worktrees:** Symlinks ignored `.env*`, `.claude/settings.local.json`, and `CLAUDE.local.md`; copies ignored hook folders; initializes submodules.

</details>

More detail: [gates](.agents/skills/he/references/gates.md) · [testing](.agents/skills/he/references/testing.md) · [efficiency & profiling](.agents/skills/he/references/efficiency.md) · [shipping](.agents/skills/he-ship/references/checks.md) · [hard-eng.gates.json](hard-eng.gates.json).

## Bundled skills

18 skills under `.agents/skills/` (13 universal, 5 conditional). Model/effort defaults live in `.agents/models.json` and `.claude/rules/model-roles.md`.

| Group | Skills |
| --- | --- |
| **Core workflow (5)** | [he](.agents/skills/he/SKILL.md) · [he-plan](.agents/skills/he-plan/SKILL.md) · [he-build](.agents/skills/he-build/SKILL.md) · [he-ship](.agents/skills/he-ship/SKILL.md) · [he-learn](.agents/skills/he-learn/SKILL.md) |
| **Quality & design (6)** | [research](.agents/skills/research/SKILL.md) · [codebase-design](.agents/skills/codebase-design/SKILL.md) · [code-review](.agents/skills/code-review/SKILL.md) · [security-review](.agents/skills/security-review/SKILL.md) · [e2e](.agents/skills/e2e/SKILL.md) · [writing-great-skills](.agents/skills/writing-great-skills/SKILL.md) |
| **Visual & docs (2)** | [visual-artifact](.agents/skills/visual-artifact/SKILL.md) · [client-report](.agents/skills/client-report/SKILL.md) |
| **Conditional stack/ops (5)** | [appwrite-backend](https://github.com/sgaabdu4/appwrite-backend/blob/master/skills/appwrite-backend/SKILL.md) · [supabase-backend](.agents/skills/supabase-backend/SKILL.md) · [building-flutter-apps](https://github.com/sgaabdu4/building-flutter-apps/blob/main/skills/building-flutter-apps/SKILL.md) · [gitlab](.agents/skills/gitlab/SKILL.md) · [trello-coordinator](.agents/skills/trello-coordinator/SKILL.md) |

## Rules and enforcement

- **Machine vs review:** Hooks and checks enforce deterministic rules; they cannot judge visual taste or prove manual steps. Hooks require host support and project trust.

| Trigger | What runs |
| --- | --- |
| **Session start** | Last update status + background update + idle branch and Rust build cleanup. |
| **Shell / tool hooks** | Blocks foreground sleep polling ([HE-NO-FOREGROUND-POLL](.agents/skills/he/references/requirements.md#he-no-foreground-poll)) and unguarded `gh`/`glab` merges (PreToolUse + Codex rules). Claude Code also adds preview notes to Artifact calls and warns after 3 repeated tool failures. |
| **Agent stops** | Plan handoff validation + quick checks on this session's edits + commit order and proof of each `Regression:` row that names a changed file of the branch. |
| **`git push`** | Blocks direct base pushes and enforces local `challenge` on big `Complete`-plan branches. Runs isolated worktree checks (or, when `pre_push_checks` is `"ci"` on branch and remote base, commit-history secrets, newly pushed plan/text/local `Complete` UI checks, with no mutation report). |
| **`git worktree add`** | Symlinks ignored local env/settings, copies ignored hook folders, initializes submodules. |
| **CI (GitHub / GitLab)** | Affected packages, dependents, and shared scans; blocks merges on any failure. |

```mermaid
flowchart LR
  subgraph Triggers
    A["Agent stops"]
    B["Manual check"]
    C["git push"]
    D["CI: GitHub<br>or GitLab"]
  end
  A --> Q["Quick session<br>checks"]
  B --> F["Full or<br>--static"]
  C --> I["Challenge<br>+ push checks"]
  D --> P["Parallel or<br>sharded runs"]
  Q & F & I & P --> R{"Reports valid<br>and green?"}
  R -->|Yes| OK["Continue"]
  R -->|No| FIX["Show cause;<br>fix it"]
```

<details>
<summary>CLI command quick reference (22 commands)</summary>

| Command | Purpose |
| --- | --- |
| `python3 .hooks/hard-eng.py check` | Full checks (`--quick`, `--static`, `--plan-stage`, `--base`, `--shard`, `--only-language`, `--skip-language`). |
| `python3 .hooks/hard-eng.py adopt` | Record old findings in `hard-eng.debt.json` at install, or what an update newly finds with `--update`; count each later PR's fixes. |
| `python3 .hooks/hard-eng.py challenge` | Cross-agent adversarial review on your branch: a separate session of your harness, or the local agent CLIs with `--local`. |
| `python3 .hooks/hard-eng.py ship` | Guarded PR/MR ready, merge, and delivery checks (GitHub & GitLab). |
| `python3 .hooks/hard-eng.py pr-text --body-file <file> --base <ref>` | Validate a local PR/MR body file or live `--pr` in one pass. |
| `python3 .hooks/hard-eng.py browser capture` | Drive `agent-browser` (`--session`, `capture`, `measure`, `signin`). |
| `python3 .hooks/hard-eng.py look <images>` | Fresh cross-agent visual review (`--plan`, `--dispute`, `--critique --refs`). |
| `python3 .hooks/hard-eng.py ui-library --write` | Write or update `UI-LIBRARY.md` from `ui_library` folders. |
| `python3 .hooks/hard-eng.py text-walls` | List UI text over caps (`--stdin` for server-built strings). |
| `python3 .hooks/hard-eng.py decisions <words>...` | Print the `Decision:` lines that hold every given word, from the `ux_reference` sections of the plans, with file and line number. |
| `python3 .hooks/hard-eng.py hot-paths` | List `HE-HOT-PATH` and SQL RLS findings. |
| `python3 .hooks/hard-eng.py tool-pins` | In this repository: list each pinned tool or action that trails its newest stable release, unless a dated hold names it. |
| `python3 .hooks/hard-eng.py shard-times <run folder or junit file>...` | Rewrite `hard-eng.shard-times.json`, the shard weights, from the mean time of each test file in CI runs; a file in no run keeps its weight or scales by size. |
| `python3 .hooks/hard-eng.py bloat-audit` | Rank test-only modules, thin wrappers, and pass-through candidates. |
| `python3 .hooks/hard-eng.py bug-audit` | Rank surviving bug-fix hotspots lacking property-based tests. |
| `python3 .hooks/hard-eng.py candidate --base <ref> <member>...` | Join ready branches onto the base tip on origin in landing order, with no checkout; name each branch that does not join the base, or that does not join after the branches before it, with the files. Text conflicts only: no check runs on the joined tree. |
| `python3 .hooks/hard-eng.py mutation --base <ref>` | Flag untested changed lines via small injected faults. |
| `python3 .hooks/hard-eng.py ci-usage --runs 150` | Report billed GitHub Actions minutes by workflow and job. |
| `python3 .hooks/hard-eng.py update` / `update-pr` | Prepare `hard-eng/update`, or open and auto-merge the update PR/MR (`--no-merge`). |
| `python3 .hooks/hard-eng.py gap-issue` | File a GitHub issue for a missing language check printed by setup. |
| `python3 .hooks/hard-eng.py impact` / `pre-push` / `session` / `stop` | Internal CI impact, push hook, session-start hook, and stop hook entry points. |

</details>

### Rule quick reference

Canonical definitions live in the [requirement registry](.agents/skills/he/references/requirements.md). Fill in [PRODUCT.md](PRODUCT.md) and [DESIGN.md](DESIGN.md) for your project.

| Rule | Short meaning | Enforced by |
| --- | --- | --- |
| [HE-REQUIREMENT-REGISTRY](.agents/skills/he/references/requirements.md#he-requirement-registry) | One canonical definition per rule; other files cite its ID. | Check |
| [HE-COVERAGE-MIN](.agents/skills/he/references/requirements.md#he-coverage-min) | Package tests cover ≥70% of lines. | Check |
| [HE-FILE-LENGTH](.agents/skills/he/references/requirements.md#he-file-length) | Handwritten source/test files ≤1,000 lines without a reviewed exception. | Check |
| [HE-PERFORMANCE-SUITE](.agents/skills/he/references/requirements.md#he-performance-suite) | Budgeted performance suite per package, or a reviewed exception. | Check |
| [HE-DEBT-SHRINK-ONLY](.agents/skills/he/references/requirements.md#he-debt-shrink-only) | The install records old findings, an update only what it newly finds; each schedule stays at most its first count less a tenth per counted PR since its start, so it ends in 10 PRs. | Check |
| [HE-COMMENT-LINES](.agents/skills/he/references/requirements.md#he-comment-lines) | No multi-line comment blocks or `TODO`/`FIXME`/`HACK`/`XXX` markers. | Check |
| [HE-NO-SWITCH-OFF](.agents/skills/he/references/requirements.md#he-no-switch-off) | No suppressions, skips, focused tests, retries, weakened settings, or net assertion loss. | Check |
| [HE-NAMED-MARKDOWN](.agents/skills/he/references/requirements.md#he-named-markdown) | Non-standard Markdown files must be named by another file or deleted. | Check |
| [HE-LIVING-DOCS](.agents/skills/he/references/requirements.md#he-living-docs) | A core doc links only files that exist, names no file that the branch removed, and keeps no starter README text. | Check |
| [HE-UI-SOURCE](.agents/skills/he/references/requirements.md#he-ui-source) | Blocks raw tokens, `transition: all`, bad imports, duplicate keys, raw base elements outside `ui_library`, stale `UI-LIBRARY.md`, token drift, and a new library part or folder with no yes from a person. | Check |
| [HE-ENV-CONFIG](.agents/skills/he/references/requirements.md#he-env-config) | A project with `environments/*.json` keeps non-secret settings there, keeps production apart from the other environments, and reads env vars only in declared config owners; `env-config` lists hits. | Check |
| [HE-NO-TEXT-WALLS](.agents/skills/he/references/requirements.md#he-no-text-walls) | Screen copy ≤25 words & ≤3 sentences per block (≤20 words/sentence); `text-walls` checks it. | Check |
| [HE-TEST-RUNS](.agents/skills/he/references/requirements.md#he-test-runs) | A CI file or a gate runs each JS/TS, Python and Dart test file. | Check |
| [HE-UNTRUSTED-JSON](.agents/skills/he/references/requirements.md#he-untrusted-json) | Parsed JS/TS/Deno JSON stays `unknown` until validated (no casts except `as const`). | Check |
| [HE-ADR-SCOPE](.agents/skills/he/references/requirements.md#he-adr-scope) | Active ADRs list `Applies to:` path prefixes and update when covered files disappear. | Check |
| [HE-NO-FOREGROUND-POLL](.agents/skills/he/references/requirements.md#he-no-foreground-poll) | Long jobs run in the background; hooks block foreground sleep polling. | Check |
| [HE-REAL-APP-PREVIEW](.agents/skills/he/references/requirements.md#he-real-app-preview) | Edits to existing screens use real-app before/after captures, not mocks. A redesign that the person asks for may start as a free mockup. | Check |
| [HE-HOT-PATH](.agents/skills/he/references/requirements.md#he-hot-path) | 60 Semgrep rules, Flutter frame-deferral checks, and SQL RLS checks block slow patterns. | Check |
| [HE-PR-COMMITS](.agents/skills/he/references/requirements.md#he-pr-commits) | Shipping-base PRs cap at 100 commits and warn from 80. | Check |
| [HE-SOURCE-COVERAGE](.agents/skills/he/references/requirements.md#he-source-coverage) | Plans trace every supplied source item with status rows and second-reader checks. | Check |
| [HE-REAL-SERVICE-RUN](.agents/skills/he/references/requirements.md#he-real-service-run) | Changed outside-service calls run once against a real sandbox/staging service before Complete. | Check |
| [HE-OUTPUT-PLAIN](.agents/skills/he/references/requirements.md#he-output-plain) | User-facing text uses plain, active, simplified technical English. | Guidance |
| [HE-YAGNI](.agents/skills/he/references/requirements.md#he-yagni) | Add files, deps, abstractions, or state only for an agreed current requirement. | Guidance |
| [HE-SEND-LIMIT](.agents/skills/he/references/requirements.md#he-send-limit) | Unattended senders cap sends per period or deduplicate by stable event ID. | Guidance |
| [HE-SLOWNESS-BUG](.agents/skills/he/references/requirements.md#he-slowness-bug) | Stop dragging builds, tests, or checks; find and fix the bottleneck first. | Guidance |

## Security

- **Scanners:** Semgrep scans code; Gitleaks scans files and Git history; OSV scans lockfiles and images.
- **Limits:** Scanners cover only what they inspect; never a substitute for server-side authorization or secret rotation.
- **Trust boundaries:** [Security Review](.agents/skills/security-review/SKILL.md) audits auth, permissions, keys, payments, uploads, and personal data.
- **Permissions:** Passing checks never grant permission to publish, spend money, or change access.

## Read next

- [Product intent and boundaries](PRODUCT.md)
- [Technical component overview](DESIGN.md)
- [Current verification, decisions, and acceptance gaps](DECISION.md#current-status)
- [Full requirement registry](.agents/skills/he/references/requirements.md)
