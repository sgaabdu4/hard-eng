# Rule reach for the cost, offline and byte rules

Type: research
Status: answered
Assignee: research builder
Blocked by: none

## Question

For slices 10, 11 and 12: (1) which fact that Hard Eng already reads marks a package as one that reads a database or calls an HTTP API, a project as one with a declared offline feature, and a package as web or Flutter with a release build; (2) how an installed project that has no such metric or journey yet passes `update-pr`. HE-DEBT-SHRINK-ONLY records line findings and gate lines, not a missing metric, so the answer may need a named record form or a first-run measurement that sets the ceiling. The answer decides each slice's check and its rollout.

## Answer (14 Dec 2026)

All citations are `develop` af2ea92d6.

### 1. Facts that mark each kind

No per-package fact marks any of the three kinds today. A package entry holds only `path`, `checks`, `name`, `language`, `sources`, `depends_on`, `impact_inputs` and `performance_exception` (`.hooks/gate_config.py:87-99`). The facts that do exist:

(a) Database or HTTP API.
- `agent_hooks.integrated_services` (`.hooks/agent_hooks.py:589-624`) finds Appwrite (SDK imports or `appwrite.json`/`appwrite.config.json`) and Supabase (config or client use), once per project, not per package. Its only callers set up MCP servers (`.hooks/mcp_setup.py:367-374`, `:629-632`).
- `backend_queries` finds the same two backends by their config files and the Supabase `export type Database = {` mark (`.hooks/backend_queries.py:20`, `:92-95`), for its query check only.
- Nothing marks plain SQL, an ORM, `fetch`, `requests` or another HTTP client.
- Smallest shipped declaration: one optional package field in `hard-eng.gates.json`, `"io": ["queries"]`, `["requests"]` or both. Type it beside `performance_exception` (`.hooks/gate_config.py:97`) and validate it in the same place (`:609-618`). Setup can fill it for packages that `integrated_services` finds, but only after that function returns which package each hit is in. A field the owner declares has no false positives; an import scan of every HTTP client would have some.

(b) Declared offline feature.
- Nothing. The only mention is a prose prompt in the DESIGN template (`.agents/skills/he/templates/DESIGN.md:42`). No hook reads the word.
- Smallest shipped declaration: a project requirement in `docs/requirements.md`, which Hard Eng already parses as `REQ-` IDs (`.hooks/requirement_registry.py:26-29`), with a fixed name prefix such as `REQ-OFFLINE-<feature>`. The slice 11 check then needs, for each such ID, an E2E test that cites it. Plan rows already link a test to a `REQ-` ID (`.hooks/plan_progress.py:21-34`). There is no new file and no new config key, and a project with no `REQ-OFFLINE-` ID gets no check.

(c) Web or Flutter with a release build.
- Flutter: `swift_setup.flutter_apps` (`.hooks/swift_setup.py:110-120`) marks each Dart package whose dependency command is `flutter`. Nothing marks a release build, its target, ABI, flavor or toolchain.
- Web: no package-level framework fact. `plan_features.ROUTER_CONFIGS` sees `next`, `astro` and `nuxt` config files (`.hooks/plan_features.py:14-18`). `native_ui._is_web_marker` sees web manifests and styles (`.hooks/native_ui.py:656-676`). `coverage_sources.TOOL_CONFIGS` lists `vite`, `next` and `open-next` only to leave their config files out of coverage (`.hooks/coverage_sources.py:200-236`). None of them marks Vite, Next.js or OpenNext per package, and none names a production build.
- Smallest shipped declaration: none for detection. A byte metric needs a pinned build command and a route or target, which only the owner can name. So slice 12 should not detect frameworks. It should read the package's own performance budget report. That report type already accepts `bytes` (`.hooks/performance_reports.py:17-20`). A package with no release build owes no byte metric, so it needs no exception. Slice 12 refuses a `size_exception` on an app with an `android` or `ios` folder, so no exception clears an owed byte metric.

Reuse for slices 10 and 12: the performance budget report already accepts the units `queries`, `requests` and `bytes` (`.hooks/performance_reports.py:17-20`). It fails `actual > budget` (`:944-949`). It already has a two-size scale check: `small_n`, `large_n` and `max_ratio`, in `_collect_scale_issues` (`:889`, called at `:950`). So the "counts at two sizes" proof needs no new report type. It needs only the rule that an `io` package's report holds such a metric.

### 2. How a project without the metric or journey passes `update-pr` today

- Today such a project never meets the new rules, because nothing requires them yet. The only near case is a package with no performance suite at all. That fails at config load unless it has a reviewed `performance_exception` (`.hooks/gate_config.py:609-618`). A missing or skipped suite is never recorded as debt: `unrecordable_performance` and `unjudged` make it a plain failure (`.hooks/debt.py:124-145`). So the performance path offers no debt form for a missing metric.
- HE-DEBT-SHRINK-ONLY (`.agents/skills/he/references/requirements.md:33`) can already record a missing per-package metric without a new record form. A missing offline journey needs one change to the debt key, below. Debt has two tables: `gates`, which holds lines of gate output, and `rules`, which holds whole-project rule lines. Both are counts per line form (`.hooks/debt.py:348-363`).
- Rule lines come from `whole_project.whole_kinds` (`.hooks/whole_project.py:577`): `debt_rules.scan_rules` turns each hit of a named rule into a recordable line (`.hooks/debt_rules.py:150-174`), and `adopt` writes them (`.hooks/debt.py:696-722`). `update-pr` runs `adopt --update`, which starts a new schedule for the new rule lines (requirements.md:33; `.hooks/debt.py:733-768`).
- Smallest record form: emit the missing proof as a whole-project rule hit. One line per package and metric, with no file or line place, for example `<new I/O rule ID>: <package path>: no queries metric`. One line per offline requirement and journey, placed at the requirement's own line: under the new offline rule's header, the hit starts with its place, for example `docs/requirements.md:<line>: REQ-OFFLINE-<feature>: no offline journey test`. Each new rule ID is registered in `requirements.md` in the slice that adds it. Keep counts out of the text.
- Today every digit run in a hit becomes `N` (`.hooks/debt_rules.py:38-39`), so two offline requirement IDs that differ only in their final number would share one key. Slice 11 must change the debt normaliser for its rule, so the offline key keeps the exact requirement ID, digits kept, and its source place. Only the line number becomes `N`, so a requirement that moves down the file keeps its record. The matcher still reads the real line: a hit on a line that the change adds is new even when its form is recorded (`on_added`, `.hooks/debt_rules.py:42-53`).
- That form and key keep each guarantee:
  - Old debt shrinks: each counted PR must drop a tenth of the schedule, and fixed lines must leave the record (`.hooks/debt.py:830-856`; `.hooks/debt_rules.py:232-241`).
  - A new finding fails: a hit beyond the recorded count fails, for example a second `io` package without its metric (`.hooks/debt_rules.py:196-231`). Growth against the base record fails too (`.hooks/debt.py:419-430`).
  - A missing new proof fails for an offline requirement. A `REQ-OFFLINE-` ID added or renamed after adoption sits on an added line of `docs/requirements.md`, and its exact ID is not in the record. So an offline requirement whose ID changes only its final number, with no journey for the new ID, is a new finding.
  - A package added after adoption fails when its path is not in the record. Today a path that differs from a recorded one only in digits shares its key, so a package swapped for such a path would pass. The slice that adds the I/O rule must make that swap a new finding and test it.
- Limit: a schedule ends in 10 counted PRs (`.hooks/debt.py:42`, `PRS = 10`). So every adopted project must add the metrics or journeys within 10 PRs. A deadline is no reason for a `performance_exception`: HE-PERFORMANCE-SUITE keeps it for a package without a meaningful workload, so a package with a real release workload keeps its budget.

### 3. How a ceiling stays fixed after adoption

- Today nothing holds a ceiling. The budget is a number in the report that the project's own test writes (`.hooks/performance_reports.py:944-949`), and no check compares it with the base. A test edit can raise it.
- Smallest fix: move the ceiling into tracked config and judge it against the base, as the debt record is judged.
  - Keep each ceiling in the package entry, for example `"ceilings": {"queries:checkout": 12}`.
  - The report's `budget` for that metric must equal the config value.
  - A ceiling value higher than the base's, read with `project_files.git_file(root, base, "hard-eng.gates.json")` (`.hooks/project_files.py:659`), fails. The debt record already reads its base copy this way (`.hooks/debt.py:388-390`).
  - A new ceiling, with no base value, must equal the measured `actual` in the same run. Counts and pinned-build bytes repeat exactly, so "ceilings start at the measured value" holds.
  - A lower value passes, so ceilings can only go down.
- This is the same shape as the changed-line rules, which read the base and judge only what a change adds (`.hooks/comments.py:864`). The debt record does not fit here, because its schedules end in 10 PRs (`.hooks/debt.py:42`) and ceilings are permanent.
- Tests for the "Every new rule reaches installed projects" row: a raised ceiling fails; a lower one passes; a new ceiling above its measured value fails; a recorded line of the new I/O rule shrinks; and a new `io` package without its metric fails beyond the record.
