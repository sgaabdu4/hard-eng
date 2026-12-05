# Deep hot-path Semgrep rules, HE-SLOWNESS-BUG, and architectural entropy reduction

Status: Complete

## Outcome + scope

Harden `url-parse-in-loop-{javascript,python}` with expression-scoped local exclusions (removing whole-loop silencing, excluding loop headers, and matching `URL.parse`), add `url-parse-in-loop-{dart,swift,rust}`, expand whole-row database query rules (`whole-row-query-javascript`, `whole-entity-load-python`, `whole-row-query-{dart,swift}`, `whole-row-sql-rust`), extend `regex-built-in-function-{swift,rust}` (`Regex("...")`, `RegexSet::new`, `regex::bytes::Regex*`), and add `json-column-rust`. Add `HE-SLOWNESS-BUG` (`Proof: guidance`) and stop-diagnose-fix routing across `AGENTS.md`, `he-build`, `efficiency.md`, `troubleshooting.md`, and `he-learn`. Strengthen `codebase-design/references/structure.md` with `Delete > Simplify > Optimize > Automate` and core architectural entropy principles, linked from `AGENTS.md`, `he-plan`, `he-build`, and `code-review/references/review.md`. Non-goals: `.hooks/` Python changes, UI design-system files, and client-report templates.

## Sources + coverage

Sources: N/A — the request is the PR B specification from this session; no other source.
Deliverables: None.

## Repository context

Owners: `.agents/skills/he/semgrep/performance.yaml`, `tests/fixtures/performance/`, `tests/test_hot_paths.py`; `.agents/skills/he/references/requirements.md`, `.agents/skills/he/references/efficiency.md`, `.agents/skills/he-build/SKILL.md`, `.agents/skills/he-plan/SKILL.md`, `.agents/skills/he-learn/SKILL.md`, `.agents/skills/research/references/troubleshooting.md`, `.agents/skills/codebase-design/references/structure.md`, `.agents/skills/code-review/references/review.md`, `AGENTS.md`.
Same cause: `url-parse-in-loop-{javascript,python}` used whole-loop `pattern-not-inside` with unconstrained `$V = $X`, silencing sibling invariant URL parses and loop-invariant locals; fixed by mirroring `set-built-in-loop-{javascript,python}` expression-scoped `pattern-not: patterns:` and applying the same design to Dart, Swift, and Rust. In Rust Semgrep, `#[cfg(test)] mod $M { ... }` did not match `mod tests { ... }`; fixed across `url-parse-in-loop-rust`, `whole-row-sql-rust`, `json-column-rust`, and `regex-built-in-function-rust` by adding explicit `mod tests`, `mod test`, `#[cfg(test)] fn`, and `#[test] fn` exclusions.
Single source: `HE-SLOWNESS-BUG` has one definition in `.agents/skills/he/references/requirements.md`; `AGENTS.md`, `he-build/SKILL.md`, `efficiency.md`, `troubleshooting.md`, and `he-learn/SKILL.md` cite the ID without restating it. Architectural entropy principles and `Delete > Simplify > Optimize > Automate` have one definition in `.agents/skills/codebase-design/references/structure.md`; `AGENTS.md`, `he-plan/SKILL.md`, `he-build/SKILL.md`, and `code-review/references/review.md` link to it without repeating its table. Shared YAML anchors (`&select-star-cols`, `&rust-not-cfg-test-*`, `&rust-regex-new`, `&*-url-*`) avoid duplicated Semgrep sub-patterns in `.agents/skills/he/semgrep/performance.yaml`.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — implementing PR B (`feat/deep-hot-path-and-entropy`) locally on branch from `origin/develop` (`961a94a1`) without pushing or opening a PR.

## Acceptance + steps

- [x] `url-parse-in-loop-{javascript,python}` use expression-scoped `pattern-not: patterns:` (no whole-loop silencing, 1–2 hop loop-dependent locals, loop-header exclusion, `URL.parse` in JS/TS) and `url-parse-in-loop-{dart,swift,rust}` catch invariant loop parses with zero outside-loop false positives → `tests/test_hot_paths.py::test_each_rule_finds_exactly_the_annotated_lines` and `tests/test_hot_paths.py::test_the_annotated_chunks_cover_every_fixture_and_every_rule` (HE-HOT-PATH).
- [x] Whole-row query rules (`whole-row-query-javascript`, `whole-entity-load-python`, `whole-row-query-{dart,swift}`, `whole-row-sql-rust`), extended `regex-built-in-function-{swift,rust}`, and `json-column-rust` flag every annotated positive fixture and stay silent on negative controls and `#[cfg(test)]` → `tests/test_hot_paths.py::test_each_rule_finds_exactly_the_annotated_lines` and `tests/test_hot_paths_reviewer_inputs.py::test_exact_reported_inputs_keep_all_expected_findings` (HE-HOT-PATH).
- [x] All `HE-HOT-PATH` rules skip every test folder and produce 0 findings on Hard Eng itself → `tests/test_hot_paths.py::test_every_rule_skips_each_test_folder` and `python .hooks/hard-eng.py hot-paths` (`HE-HOT-PATH: 0 findings`).
- [x] `HE-SLOWNESS-BUG` (`Proof: guidance`) is registered once in `requirements.md` and linked without sentence copying or restatement across `AGENTS.md`, `he-build/SKILL.md`, `efficiency.md`, `troubleshooting.md`, and `he-learn/SKILL.md` → `tests/test_requirements.py::test_proven_registry_passes` and `tests/test_skill_links.py::test_distributed_skill_links_resolve`.
- [x] `codebase-design/references/structure.md` defines `Delete > Simplify > Optimize > Automate`, Single Source of Truth, Canonical Implementation, Deep Modules, High Cohesion / Low Coupling + Acyclic Dependencies, Locality of Change, and The Deletion Test, with terse cross-references in `AGENTS.md`, `he-plan/SKILL.md`, `he-build/SKILL.md`, and `code-review/references/review.md` → `tests/test_skill_links.py::test_distributed_skill_links_resolve`, `tests/test_skill_links.py::test_distributed_skills_fit_the_codex_skill_limit`, `tests/test_skill_routing.py::test_every_request_picks_its_own_skill`, and `tests/test_agent_hooks.py::test_shared_agent_rules_stay_within_the_released_size`.
- [x] Fresh Skill Prose Reader review ran on all 9 changed prose files per `writing-great-skills/SKILL.md`, and every quoted reread sentence, meaning drift, and rule duplication was repaired and re-checked → N/A — prose clarity and meaning fidelity require an independent Reader subagent review (recorded in Verification below).

## Baseline + execution

Result: Passed
Evidence: On `961a94a1` before edits, `uv run --no-sync --with pyyaml python .hooks/hard-eng.py hot-paths` reported `HE-HOT-PATH: 0 findings`, and `bunx @biomejs/biome ci --config-path .agents/biome.json` passed on `.agents/skills/he/references/requirements.md`.
Execution: Single builder in isolated worktree on `feat/deep-hot-path-and-entropy`; fresh `research` subagent ("Skill Prose Reader") reviewed all 9 changed prose files before Complete.

## Risks + recovery

New whole-repo Semgrep rules run on every installed project and Canary. Mitigated by probing real Semgrep `1.187.0` AST behavior across all 5 languages, using expression-scoped `pattern-not` (never whole-loop silencing), scoping Supabase `.select(...)` strictly to `.from($T)` / `.table($T)` / `.from_($T)`, excluding Swift compile-time `/.../` regex literals and dynamic variables, excluding Rust `#[cfg(test)]`, verifying 0 findings on Hard Eng itself, and preserving all 8 reviewer-input chunks in `tests/test_hot_paths.py`. Revert commits on this branch to undo.

## ux_reference

N/A — no visible UI; Semgrep rules, test fixtures, and skill/rule Markdown only.

## Verification

Result: Passed
Evidence: All local Semgrep, pytest, Biome, Ruff, Reader, and Complete gates passed on `feat/deep-hot-path-and-entropy`:
- Red-first URL-parse fixtures (`url_loops.{ts,py,dart,swift,rs}.txt`): failed before rule changes (`Expected: 39, Actual: 10`, 35 missing and 6 pre-existing false positives); after hardening and adding Dart/Swift/Rust rules, exact match (`99` findings across `url_loops.*` + `app.ts` + `app.py`, `0` Semgrep errors).
- Red-first whole-row, regex, and Rust SQL/JSON fixtures (`app.ts.txt`, `app.py.txt`, `dart_basics.dart.txt`, `app.swift.txt`, `o1_rust.rs.txt`): failed before rule changes (`Expected: 109, Actual: 82`, 28 missing and 1 `#[cfg(test)]` false positive in `o1_rust.rs`); after rule changes, exact match (`109` findings, `0` Semgrep errors).
- Hard Eng self-scan: `uv run python .hooks/hard-eng.py hot-paths` → `HE-HOT-PATH: 0 findings` (after catching and fixing a Python tuple-unpacking inside `if` false positive on `.hooks/dart_boundaries.py:558`).
- Full `tests/test_hot_paths.py` (all 4 performance fixture chunks + all 8 reviewer-inputs chunks + unit tests) + `tests/test_requirements.py` + `tests/test_skill_links.py` + `tests/test_skill_routing.py` + `tests/test_ui_text_rows.py`: `166 passed in 35.88s`.
- `tests/test_agent_hooks.py::test_shared_agent_rules_stay_within_the_released_size`: passed (`AGENTS.md` is `3919` bytes ≤ `3921` cap); `requirements.md` `35897` ≤ `36000`, `he-learn/SKILL.md` `7996` ≤ `8000`, `he-plan/SKILL.md` `8000` ≤ `8000`, `he-build/SKILL.md` `6959` ≤ `8000`.
- Biome `shipped-format`: `bunx @biomejs/biome ci --config-path .agents/biome.json .agents/biome.json .agents/models.json .agents/skills .github/hard-eng.yml .github/workflows/hard-eng.yml .github/workflows/pr-text.yml` → `Checked 193 files`, 0 errors.
- Ruff lint + format (`setup.py`, `new_project.py`, `release_canary.py`, `.hooks`, `tests`): `All checks passed!`, `408 files already formatted`.
- Skill Prose Reader (`research` subagent) compared `961a94a1..HEAD` on all 9 prose files (reading `structure.md` in full): first pass quoted unclear/dense sentences, meaning drift from byte-trimming in `requirements.md`/`he-plan`/`he-learn`, and inline rule restatements of `HE-SLOWNESS-BUG` and `structure.md`; every quoted sentence was repaired and re-checked clean by the Reader, and the two final minor notes (`AGENTS.md:10` phrasing and `review.md:9` `loop-invariant set/map rebuilds`) were fixed cleanly.
- Challenge precision pass (8 Semgrep findings): restricted JS `$XS.$M(...)` callbacks to iteration methods (`map|flatMap|forEach|filter|some|every|find|findIndex|findLast|findLastIndex|reduce|reduceRight`), added expression-scoped destructuring coverage (`url-parse-in-loop-javascript-destructuring` + destructured callback params), generalized Swift multi-arg `URL(string: ..., ...)` and Dart multi-arg `Uri.parse`/`Uri.tryParse` exclusions, exempted Supabase `head=True`/`head: true` count-only queries, caught non-leading wildcards (`.select("profiles(id), *")`) while skipping `count(*)`, aligned `json-column-rust` with `json-column` exemptions (`auth.jwt()`, `raw_*_meta_data`, `::jsonb`, `CREATE FUNCTION ... RETURNS jsonb`), and restricted Rust `RegexSet::new($ARR)` to all-literal arrays/slices.
- Complete gate: `uv run --no-sync --with pyyaml python .hooks/hard-eng.py check --plan-stage Complete --base origin/develop --quick --without-dependents` → exit 0.
E2E: N/A — no user-facing app or browser journey; Semgrep rules and skill contracts are verified directly by running real Semgrep and pytest checks.
Real service: N/A — no outside service called.
Review declined: .agents/skills/he/semgrep/performance.yaml:9985 single-value Result.map(...) flagged as loop :: Semgrep JS/TS rules operate without cross-file type inference and intentionally treat `.map(...)` as an array iteration method across both `set-built-in-loop-javascript` and `url-parse-in-loop-javascript` (hoisting an invariant `URL.parse(base)` out of `.map` is always safe and idiomatic even for single-value functors).
Review declined: .agents/skills/he/semgrep/performance.yaml:10257 nested template literal containing https:// inside ${...} on the closing line of a multiline template followed on the same line by URL.parse(base) :: Documented heuristic boundary of Semgrep `generic` mode (`url-parse-in-loop-javascript-destructuring` uses `generic` because Semgrep's JS AST parser does not match destructured `for...of` bindings); a PCRE2 string/comment exclusion cannot parse full recursive JS `${...}` template grammar without fragile regex rewrites, and standard single- and multi-line template literals are handled cleanly.
Review declined: .agents/skills/he/semgrep/performance.yaml:10257 negated regex literal containing quotes (!/['"]/...) before a quoted string on the same line :: Documented heuristic boundary of Semgrep `generic` mode: `!` is context-sensitive between TypeScript postfix non-null assertion followed by division (`count! / expr`) and JavaScript logical NOT before a regex literal (`!/['"]/`), just like keyword regex openers (`return /.../`, `case /.../`, `await /.../`). Full JS/TS division-vs-regex disambiguation requires a JS/TS parser; the regex-literal branch intentionally covers only unambiguous expression-start delimiters (`(`, `,`, `=`, `:`, `[`, `&`, `|`, `?`, `;`, `{`, `=>`) so TypeScript `count! / expr` division never hides live URL parsing.
Review declined: .agents/skills/he/semgrep/performance.yaml:11180 SELECT CAST(COALESCE(settings, '{}'::json) AS jsonb) FROM users passes json-column-rust :: Intentional scope parity with existing `json-column` rules: runtime casts to `jsonb` (`::jsonb` and `CAST(... AS jsonb)`) are exempt because a SQL string literal check has no schema information to distinguish `CAST(column AS jsonb)` from `CAST(current_setting(...) AS jsonb)`, while `jsonb` column declarations and `->>`/`#>>` reads (including `CAST(data->>'settings' AS jsonb)`) still fail.
Retro: (1) Initial `url-parse-in-loop-python` flagged `.hooks/dart_boundaries.py:558` (tuple unpacking inside `if` depending on the loop variable) → added tuple-unpacking `pattern-not` clauses and regression coverage in `tests/fixtures/performance/url_loops.py.txt` + `tests/fixtures/performance/url_loops.ts.txt`. (2) Semgrep `1.187.0` Dart matched `var` locals inside loops via `$LOC = <... $I ...>;` rather than `var $LOC = ...`, and Rust `#[cfg(test)] mod $M` did not match `mod tests` → probed real Semgrep `1.187.0`, added explicit `mod tests`/`mod test`/`#[cfg(test)] fn`/`#[test] fn` exclusions and Dart assignment patterns, verified with `tests/test_hot_paths.py`. (3) Byte limits in `tests/test_skill_links.py` (`requirements.md`, `he-learn/SKILL.md`, `he-plan/SKILL.md`) and `tests/test_agent_hooks.py` (`AGENTS.md` 3921-byte cap) failed before trimming → removed cross-file rule restatements per Reader review and verified all 4 caps pass.

Delivery target: Merge
Delivery: Pending — ready to merge into develop once checks pass.
