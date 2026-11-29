# Enforce loop-invariant set/map O(1) lookups, Rust hot-path rules, and scaling/parity checks

Status: Complete

## Outcome + scope

Enforce high-signal O(1) and hot-path performance checks in Hard Eng without false positives: add 6 Semgrep `HE-HOT-PATH` rules (`set-built-in-loop-{python,javascript,dart,swift,rust}` and `regex-built-in-function-rust`), cover them with positive and negative annotated fixtures, update `HE-HOT-PATH` in `.agents/skills/he/references/requirements.md`, and add explicit O(1) lookup, scaling (`N` vs `10×N` / op counts), and output-parity proof rules to `.agents/skills/he/references/efficiency.md` and `.agents/skills/code-review/references/review.md`. Non-goals: banning small fixed-size linear checks (which false-positive on short constant lists) or adding flaky wall-clock tests.

## Sources + coverage

Sources: N/A — user request in this session to enforce performance, O(1) lookups, and no-regression checks directly in Hard Eng, targeting `develop` before one combined `develop` → `main` release; no other source.

## Repository context

Owners: `.agents/skills/he/semgrep/performance.yaml`, `.agents/skills/he/references/requirements.md` (`HE-HOT-PATH`), `.agents/skills/he/references/efficiency.md` (`Hot paths + data layout`, `Optimisation`), `.agents/skills/code-review/references/review.md` (`Hot paths`), `tests/fixtures/performance/o1_loops.{py,ts,dart,swift}.txt`, `tests/fixtures/performance/o1_rust.rs.txt`, `tests/fixtures/reviewer-inputs/expected.json`, `.hooks/freshness.py`, `.hooks/look_records.py`, `.hooks/models.py`.
Same cause: `HE-HOT-PATH` previously lacked Rust rules (`Regex::new` in functions, set rebuilds in loops) and did not catch rebuilding a `Set`/`Map`/`frozenset`/`HashSet`/`BTreeSet` from a loop-invariant input inside a loop across Python, JavaScript/TypeScript, Dart, Swift, and Rust; `efficiency.md` and `review.md` also lacked explicit output-parity and `N` vs `10×N` scaling proof requirements for optimizations.
Single source: `.agents/skills/he/semgrep/performance.yaml` owns all `HE-HOT-PATH` Semgrep rules (tested by `tests/test_hot_paths.py`), `.agents/skills/he/references/requirements.md` owns `HE-HOT-PATH`, `.agents/skills/he/references/efficiency.md` owns hot-path and optimization guidance, and `.agents/skills/code-review/references/review.md` owns review checks.

## Decisions + authorization

Blockers: None.
Handoff: Approval
Authority: Autonomous — the user explicitly approved adding this Hard Eng O(1) enforcement PR to `develop` before the single combined `develop` → `main` release in this session (2026-11-29).

## Acceptance + steps

- [x] Every new `HE-HOT-PATH` Semgrep rule (`regex-built-in-function-rust`, `set-built-in-loop-{python,javascript,dart,swift,rust}`) is covered by annotated fixtures and fires on every positive case and zero negative cases → `tests/test_hot_paths.py::test_the_annotated_chunks_cover_every_fixture_and_every_rule`.
- [x] All annotated performance fixture chunks match exact expected coordinates with zero parse errors and zero false positives on existing fixtures → `tests/test_hot_paths.py::test_each_rule_finds_exactly_the_annotated_lines`.
- [x] `HE-HOT-PATH` in `requirements.md` names the new loop-invariant set/map and Rust regex rules, and `efficiency.md` plus `review.md` enforce O(1) lookup hoisting, `N` vs `10×N` scaling checks, and output-parity proof → N/A — verified by `check --plan-stage Complete --quick` requirement registry check and Writing Great Skills Reader check.

## Baseline + execution

Result: Passed
Evidence: 2026-11-29 on `origin/develop` `1cea1104`: `tests/test_hot_paths.py` covered 46 rules with 0 Rust rules and no loop-invariant set/map rules; `hot-paths` passed with 0 findings on Hard Eng.
Execution: One builder, this session; Semgrep fixture tests, live `hot-paths` scan against Hard Eng and real multi-language repositories, Writing Great Skills Reader check on edited skill prose, and independent `challenge` review before merging to `develop`.

## Risks + recovery

Whole-repository `HE-HOT-PATH` rules scan existing code in installed projects, so overly broad patterns (such as flagging loop-header iterables like `for x in Set(items)`, loop-dependent `set(item.tags)`, local-variable sets assigned inside loops, or `LazyLock::new(|| Regex::new(...))`) would cause false positives. Each rule explicitly excludes loop-header iterables, loop-variable arguments, scoped local-variable assignments inside loops, empty constructors, and Rust `LazyLock`/`OnceLock` initializers, proven by negative cases in all 5 fixtures, 124/124 `tests/test_hot_paths.py`, 0 findings on Hard Eng itself (after hoisting 3 real loop-invariant sets in `.hooks/`), and 0 findings on a real Rust codebase. New-project flows in `release_canary.py` contain no loop-invariant set rebuilds and are verified by the `Canary` workflow on this PR. Revert the commits to undo.

Review declined: Rust loop-header metavariable-pattern exemption skips a body HashSet or BTreeSet rebuild from the exact same expression collected in the for-loop header :: Documented Semgrep pattern boundary — Semgrep's `for $I in $C { ... }` matches both `$C` and the loop body, so excluding any `HashSet`/`BTreeSet` construction whose `$ARG` is already collected into a set in `$C` (including `HashSet` in header with `BTreeSet` in body from the same `$ARG`) prevents false positives on idiomatic `for x in ids.iter().copied().collect::<HashSet<_>>()` headers without suppressing rebuilds of any other collection in the loop body.
Review declined: TypeScript indexed for-loop 2-hop local exemption skips new Set(allowedIds) inside an inner while loop when allowedIds derives from the outer loop index :: Documented Semgrep rule scope — `set-built-in-loop-javascript` targets `for` loops (`for...of` and indexed `for`) rather than `while` loops (whose inputs commonly mutate inside the body), so a `while` loop nested inside an outer indexed `for` loop does not independently trigger the rule when the variable varies per outer iteration.

## ux_reference

N/A — static analysis rules and skill/review references only; no visible UI.

## Verification

Result: Passed
Evidence: 2026-11-29 on this branch. Full `tests/test_hot_paths.py` (124/124 passed, including all 5 new annotated fixtures and `reviewer-inputs` corpus where `r25_sweep_swift.swift:25` and `r26_sweep_swift.swift:25` surfaced real `Set(values)` loop rebuilds), `tests/test_freshness.py`, `tests/test_models.py`, `tests/test_requirements.py` (118/118 passed), `python .hooks/hard-eng.py hot-paths` (0 findings on Hard Eng after hoisting 3 real loop-invariant sets in `.hooks/freshness.py`, `.hooks/look_records.py`, and `.hooks/models.py`), live scan of a real Rust repository (0 findings), and `check --plan-stage Complete --quick` all passed. Writing Great Skills Reader check (independent read-only subagent): confirmed no unintended meaning changes and flagged two clarity improvements (`efficiency.md` O(1) lookups phrasing and `review.md` separating `#hot-paths--data-layout` from `#optimisation`), both reworded and applied.
E2E: N/A — static Semgrep rules and guidance prose; verified via real Semgrep execution against annotated fixtures and repository scans.
Real service: N/A — no external service called.
Retro: (1) Excluded `LazyLock::new` and `OnceLock::get_or_init` from `regex-built-in-function-rust` and avoided `pattern-not-inside: def $FN` / `function $FN` in loop rules so outer function scopes are not excluded. (2) Running `hot-paths` on Hard Eng immediately caught 3 real loop-invariant `set(...)` rebuilds in `.hooks/` and exposed 4 Python Semgrep edge cases (loop-header iterables, 3-tuple unpacking, metavar collision between 2-tuple `$V` and local `$V = $X`, and whole-loop silencing from `pattern-not-inside`), fixed with `metavariable-pattern` on loop iterables and expression-scoped `pattern-not: patterns:` across all 5 languages.

Delivery target: Merge
Delivery: Pending — `hard-eng` and `canary` pass on the PR to `develop`, then one combined release PR from `develop` to `main`.
