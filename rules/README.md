# Syntax rules

Add one file for each rule and language in this folder. Name it
`<id>.<language>.yml`. The build embeds every rule. Only README.md,
CANDIDATES.md and LIMITS.md are documentation.

| Language | File extensions |
| --- | --- |
| typescript | ts, tsx, mts, cts |
| javascript | js, jsx, mjs, cjs |
| python | py, pyi |
| dart | dart |
| swift | swift |
| rust | rs |
| yaml | yml, yaml |
| css | css, scss, less |
| html | html |
| json | json, arb |
| bash | sh, bash |

SCSS and Less use the CSS grammar. Both examples of each dialect in
the pinned tests parsed successfully. Dialect-specific syntax may
produce a partial parse. JSONC needs another grammar. The JSON grammar
reported two errors on the example with comments and trailing commas.

Use `id`, `language` and `rule` at the top level. Optional fields include
`constraints`, `constants`, `imports`, `scope`, `when`, `syntax`, `tokens`,
`through`, `unreadContext`, `requiresImport`, `requiresText`, `fileRule` and `oncePerLine`.
A `fileRule` gives a capture name and a rule on the syntax tree root.
Only matches with that capture need the root rule. The reader evaluates
it once per file for that rule.
The `requiresImport` pattern checks import statements once per file
before running a rule that needs an imported module.
`requiresText` skips the rule when its regex is absent from the source.
Use it only for text required by every alternative, including aliases.
The build rejects unsupported keys, including keys inside relations.
Findings use the rule's `id`.
Use a line containing only `---` before the examples. Each list must have
at least one example. A bad example gives the exact lines to report, counting
from one. Repeat a line number for two matches on that line. Include a case
with two matches. Good examples show ordinary code that passes. Near misses
exercise each exception and each boundary of the pattern.

```yaml
id: sample
language: TypeScript
rule:
  pattern: bad()
---
bad:
  - source: |
      bad()
      bad()
    lines: [1, 2]
good: ['ok()']
near: ['bad(1)']
```

Run `cargo test --lib rules` to check all the examples.

Use `oncePerLine: true` for checks that report only once per source
line. A capture name such as `oncePerLine: READ` keeps one match per
distinct captured text on each line. Matches without that capture
remain separate. By default the result contains every matching node.

Use `through: SECOND` to skip overlapping matches up to the end of the
captured second statement. For a multi-line match, `tokens` selects a
reader that locates the reported token within the matched node. For
example, `tokens: config` locates each configuration flag on its own
line. Without a reader the finding starts at the matched node.

The reference run checks the names, patterns and flags in
`src/rules/hook_tables.json` against the hooks at `17f491410`.
In a rule regex, `@{ui_library.BASE_ELEMENTS}` inserts the escaped
names as alternatives. Token readers also use the stored patterns
directly. In `proptest!` the reader parses each `proptest_config`
argument as a Rust expression and applies the same matcher as in a
function body. Calls and struct literals can report. A constant name
alone does not. Only the argument gets an extra parse. Conditional
attributes are checked at `#` tokens, including in macro definitions.
The reader does not expand macros.

On web screens the style rule reads quoted strings and templates.
It splits a class list on whitespace. A word with a dash or colon must
match the pinned utility pattern. Other utility words must be in the
bare utility list. A dot before a letter outside bracketed values
excludes host names in stored class lists.
In a class attribute or a call to `cn`, `clsx`, `classNames` or
`twMerge`, one utility counts even beside a template substitution
or an unrecognised token. Elsewhere the remaining words must be
simple class names. Two utilities count, or
one with a variant prefix or a size on a sized property. A list with
custom names needs at least two utilities and a scale or prefix.
Type positions and property keys are excluded. A literal `className`
in a recognised element factory call follows the JSX attribute test.
The comparison checks the same value as a JSX attribute with the
pinned screen hook.

The style and base element rules read HTML strings assigned directly
to `innerHTML` or `outerHTML`, passed to `document.write` or as the
second argument of `insertAdjacentHTML`, or used as the `__html`
value in `dangerouslySetInnerHTML`. They also recognise tagged
`html` templates. A stored fragment can contain a style attribute,
a base tag with attributes, a self-closing tag or a pair of tags.
A bare tag name mentioned in a message does not count by itself.

The web drag rule checks the case-sensitive marks from the hook
before reporting a line. It recognises move events in registrations,
comparisons, switch labels and event records. Stored script templates
can contain event constructors. A removal alone is exempt. A
registration on the same line as a removal still counts once.
The screen rule checks nonempty style objects and strings on declarations
as well as assignments. An empty object or empty string is exempt.

In JavaScript and TypeScript the URL rule follows names in arguments
back through assignments inside the loop. A counter used as an index,
a key passed to a lookup, a destructured item and a callback parameter
can all make the URL change on each pass. Only a function declaration
with no reference outside its body can be ignored as an unused writer.
A reference anywhere else in the file counts, even after the URL call.
The walk tracks visited names and scopes so cycles terminate.

In Dart loops the set and URL rules look for the item in the call,
or in a local initializer or assignment in the loop block, following
one more local initializer. A property name or a use in another
argument of the surrounding statement does not establish dependence.
Without a matching use the rule reports the call. This is a syntax
check and cannot resolve arbitrary data flow or shadowing.

## Matching expressions

The optional `syntax` field selects a view of the same parse tree.
`exact` keeps all nodes. `groups` looks through grouped expressions.
`values` also looks through `as` assertions and skips type arguments
and optional-call punctuation. `operands` looks through groups, `as`
and `satisfies` while retaining the call syntax. A match reports the
location of the inner expression. Scope checks use the original tree.

## Imported names

Use `imports` to map a capture to its canonical targets. Import facts
are read once per file on first use. The `module` form of a target list
checks earlier static imports throughout the module, as the guard hook
does even for an import written inside a block. The ordinary form
limits those bindings to the enclosing block.
Python recognises dotted imports,
aliases, imported members and submodules, renamed members and stars.
An unconditional local binding can mask an import within its enclosing
class, function or module. A conditional reassignment can leave the
earlier import active. An explicit binding takes precedence over a
star import even when the star comes later. For repeated Python bindings
the resolver joins alternatives. One path from the import to the use
suffices. A module name read in a function uses the module's final
bindings and writes declared global. An earlier class binding hides an
import at a decorator in that class. Assigning `None` creates no cache.
An import or another write of its name in a `finally` block, a switch
or either part of a loop with an `else` excludes that import throughout
the file.
The resolver does not follow re-exports or evaluate dynamic imports.

The Python consumers are `ai-sdk-retries` and the `hot-path-` checks for
`in-process-cache`, `json-column`, `regex-in-function`, `serial-helper`,
`url-parse-in-loop` and `whole-rows`. A target beginning with `*.`
matches the final name in any module. The other Python hooks test
literal spellings, module contents or test context. JavaScript and
TypeScript check renamed assertions in `pbt-guards`, renamed JSON
columns and promise timer aliases. A destructured lexical binding
from `require` ends at its enclosing block. A template without any
substitution can name a promise timer module. Rust recognises renamed
and grouped imports for regex and URL
constructors. Dart checks prefixed palettes for `ui-typed-values` and
`ui-colour-literal`. A package can re-export a palette, so a prefix
whose package cannot be resolved locally still counts.
No resolver reads another file.

## Project settings

`Engine::scan_project` accepts a map of project-relative paths to text.
It uses only the supplied files. Use slash-separated paths without
empty, current or parent components. A rule with `facts: shell-settings`
matches JSON records from that map. File scans never apply this rule
to ordinary JSON. Give each example a path and a JSON map as its source.

`shellcheckrc-guard` checks files named `.shellcheckrc` or `shellcheckrc`
at any depth. Each word supplies an `option` key up to the first equals
sign. The rule reports each `disable` on its original path and line.
Blank lines and lines starting with a comment after indentation supply
no words. An inline comment leaves later words visible. Missing files
supply no records. This follows the pinned `shellcheck_rc.rc_hits`
and the filename selection in `whole_project.config_switch_offs`.

## Syntax variants

`cargo test --test rule_variants` generates single-site edits of the
bad, good and near examples. Each rule and grammar has a row in
`tests/data/rule_matrix.tsv`. The columns select path suffixes, bindings,
enclosing sites, syntax, parse errors, literals and multi-line sites.
Each selector must generate a case. An empty dimension needs a reason.
A rule that the pinned hooks do not have, or have in a wider form, has no
reference answer and no row. `OWN_RULES` in `tests/rule_variants/matrix.rs`
lists it, and its examples and the tests in `tests/rules.rs` hold it.
`tests/data/rule_sites.jsonl` supplies import and review cases. The
other cases come from the embedded examples, including located
examples for each folder and suffix. The generator checks parsing.
It does not check types. JSX examples in plain TypeScript test recovery.
Project rows run each example as a file map. The sweep also moves the
first bad input into a subfolder, adds a sibling, moves its text into
an unrelated file, pads the input with blank lines and checks both an
empty and a missing file.

| Grammar | Edits |
| --- | --- |
| Swift | Leading line, indentation, comment, function rename, mutable binding, type, if, do, switch, nested function, parentheses, self and optional receiver |
| Rust | Leading line, indentation, comment, function rename, mutable binding, type, if, match, nested function, parentheses, qualified regex and raw string |
| YAML | Leading line, indentation, comment, CRLF, blank lines, scalar quotes and sequence forms |
| CSS | Leading line, indentation, comment, CRLF, selector and declaration spacing |
| HTML | Leading line, indentation, comment, CRLF, wrapper and attribute quotes |
| JSON | Leading line, indentation, compact or pretty form with sorted keys, sibling and outer object |
| Bash | Leading line, indentation, comment, CRLF, if, function, subshell and assignment quotes |

To repeat the comparison, use Semgrep 1.187.0, Python with PyYAML and
a clone containing the pinned commit `17f491410`. The script extracts
its rules and hooks in a temporary directory. Set SEMGREP_CORE_BIN to
the absolute path of the pinned semgrep-core binary. The gate uses
Python 3 with its standard library. Regeneration and the separate
reference job run the hooks and Semgrep.

```sh
out=$(mktemp -d)
RULE_VARIANTS="$out/engine" cargo test --test rule_variants
python3 -B tests/rule_reference.py "$out/engine" "$out/reference" "$out/differences" \
  --semgrep-core "$SEMGREP_CORE_BIN" --snapshot "$out/rule_variants.json"
```

The reference and differences are JSON lines. Each record identifies
the rule, path, dimension, edited site, source and reported lines.
The engine also records unread byte ranges and whether the path is
selected for that rule. The closed list in
`tests/data/rule_differences.tsv` records rule, grammar group, edit,
site, direction, parse state, count, a digest of the exact inputs and
both sets of locations, a reason, status and ruling. Only ruled rows
with a recorded review count as classified. Proposed and unknown rows
fail the sweep. A stale row or a changed set of rulings also fails.

The manifest and its adjacent gzip file store the input and tool
digests and the two ordered outputs. Of `Cargo.lock` only the packages
count that the engine sources or `build.rs` name, with all packages below them.
Another package needs no new snapshot. The gate compares the current
engine with each stored answer, including duplicates and partial
state, then compares the two sides again. Keep both files together.
Review the full texts and results before updating the ruling receipt.
Regenerating the snapshots does not grant approval.

Set `BASE_SHA` before running the gate or pushing. A missing base or
a comparison against HEAD itself fails. Local checks and pull requests
use the merge base with that commit. CI supplies the pull request base
for pull requests and requires a base for manual runs. A push compares directly
with the branch tip before the push. A first push with an all-zero base
replays every case. An unchanged rule ID, path, source, reference pin
and adapter must keep the same answer, even if both columns were
regenerated. Changing the reference adapter or its tables requires a
full replay. The gate lists new and
removed cases in `target/rule-changes` or `RULE_CHANGES`. A source edit
removes one case and adds another. The reference job replays those
cases only. A new pin or a missing base snapshot requires a full replay.
An older snapshot without case keys can be compared in order only if
the complete input digest matches. Retire the reference job, the
merge-base comparison and the reference answers together.

## File scope

Omit `scope` for the default production filter. For UI rules, the caller
passes repository-relative paths and a `Context` per file to
`Engine::scan_with_context`. Set `ui` and `library` from the respective
path lists, `generated` for generated sources and `pdf_part` or `image_part`
for parts identified through imports from other files. The convenience
`scan` method assumes all five flags are false. Neither method reads files.

UI scopes exclude tool directories, tests and generated files. TypeScript
UI examples run as TSX so they can include tags. All scopes below start
with JS, JSX, TS and TSX.

| Scope | Further selection |
| --- | --- |
| web | All four extensions |
| colour | Outside theme and token paths |
| jsx | JSX and TSX outside theme and token paths |
| library | Exported library parts outside stories |
| base | UI outside the library, PDF and email |
| screen | UI outside the library, tokens, PDF, email, images, routes and standalone HTML |
| typed | UI outside tokens and PDF |
| loading | UI except plain TS |

Swift uses the same web, colour, screen and typed scopes as Dart.
The screen and typed scopes treat theme files as tokens in plain JS,
TS, Swift and Dart. The web and colour scopes also read CSS, SCSS,
Less and HTML.

Use `workflow` for direct YAML children of `.github/workflows` and
`pipeline` to include the root `.gitlab-ci.yml` as well. The cache
check reports the job key because the hook identifies the job by name.
Use `json` for ordinary JSON files and `localization` for non-test ARB
files. The configuration checks use `owned` for Bash and YAML.

Dart rules select `.dart` files. The web, colour, screen and typed scopes
also apply to Dart. The owned-source scope skips test files. The UI test
condition recognizes integration test paths and the two UI test packages
`flutter_test` and `integration_test`.

Use `when: {TARGET: {folders: [lower, leaf]}}` to restrict a branch
that binds `$TARGET` to files under either folder. The names are whole
path segments, matched without case. Branches without that capture still
apply. Use `exceptStemSuffix: button` to skip one branch in files whose
stem ends in Button, regardless of case. Every example of a rule with `when` needs a repository-relative `path`.
Use `source` and `path` for passing cases and include `lines` for bad cases.
The reader applies file selection and capture conditions to that path.
Exercise each folder term with both a hit and a near miss. For an
excluded stem suffix, use the term within a hit stem and at the end
of a near-miss stem.
Library examples supply library membership and UI examples supply UI membership.

Test checks accept all eight JS and TS extensions. Use `test` for test
names and folders, `test-or-e2e` to include the E2E suite, `owned` for
helpers as well as tests, and `journey` for files importing
`@playwright/test` anywhere in the tree, or importing `test` by a
relative path where a `test(...)` callback takes `page`. All four skip tool roots and
generated sources. A branch restricted by `when: {WAIT: uiTest}` needs
an E2E folder, JSX or TSX extension or UI library import. `uiSelector`
also accepts Cypress files and calls. Test-or-E2E snippets run as a plain
test path so UI-only examples must include their import.

Python uses the same test, test-or-E2E and owned scopes. Its UI test
imports are playwright, selenium and appium. Two scopes distinguish owned `.py` files from stubs. `owned-source` excludes tests. `module` includes tests
and excludes package initializers and test fixtures.

Use `constants: {DELAY: {below: 17}}` to require a numeric capture below
17. Use `constants: {VALUE: {unlessText: {characters: 20, words: 2}}}`
to exclude text meeting both minimums. Each key names a capture without
the dollar sign. A branch without that capture has no value test.

Direct calls can fold arithmetic on numbers and join string literals.
A JavaScript numeric initializer must be a literal token or another
known name. Python patterns can join known strings and interpolate
known values. Dart patterns include known interpolations and conditional
expressions with two known alternatives.

For a delay, move event or regex pattern, follow a name only if its
variable has one write. Count local writes in the owning function and
all writes to other variables across the file, including nested writers.
That write must be a plain declaration or assignment of a value the
rule accepts, directly or through another such name. Order and branches
do not matter. Unknown scope or syntax prevents following the name.
In the written comparison this excluded 175 reference timer findings,
96 regex findings and 8 drag findings. On 48,004 real files the change
lost no reference finding and removed two engine-only regex findings.
See [the position lists](LIMITS.md#following-names) for the exact bounds.

## Coverage after the grammar additions

The inventory records the original readiness classification. Of its
258 language and check pairs, 95 have rule files, including the
42 prior pairs, 19 Dart pairs and 34 more pairs in 30 rule files.
Each CSS rule serves three extensions. Of the rest, 17 are ready by
input requirements but lack a suitable grammar, 124 await inputs or
scheduling and 22 are skipped. The remaining ready kinds are Astro,
Dockerfile, dotenv, INI, JSONC, Just, Make, Prisma, Procfile, SQL,
Svelte, TOML and Vue. This inventory counts files and scopes.
Evidence for a rule also requires comparison on real source files.
A grammar with no real findings provides no evidence for the positive
cases of its checks.

## Scanner size

The release comparison driver was 12,156,472 bytes with the first
four languages. These are successive builds on the same machine.
The HTML step also includes the intervening review changes.

| Added grammar | Bytes | Change |
| --- | ---: | ---: |
| Swift | 16,327,904 | +4,171,432 |
| Rust | 17,506,424 | +1,178,520 |
| YAML | 17,742,488 | +236,064 |
| CSS | 17,899,864 | +157,376 |
| HTML | 17,987,224 | +87,360 |
| JSON | 17,997,968 | +10,744 |
| Bash | 19,369,568 | +1,371,600 |

Swift alone added over 2 MB. A smaller build would need a Cargo
feature per language forwarding to the matching grammar feature of
`ast-grep-language`. Apply the same feature to dispatch, rule
embedding and grammar-specific tests. Keep all languages enabled by
default. No feature selection is implemented in this build.

## Inputs for the 97 checks waiting on facts

Each check belongs to one group, counted once per file kind as in
the inventory below. The last column names all checks that the listed
input would unblock, including the first two as examples. A repeated
ID covers its fact-dependent file kinds only. Source means a shared
check. These are prerequisites for porting, with no reader implemented here.

One unit is one independently supplied index or report. Inputs with
two units need both parts. Groups are ranked by rows per unit, with
ties ordered by total rows. This estimates reuse, not implementation time.
Changed ranges and run triggers are separate from these 97 checks.

| Fact | Rows | Units | File kinds | Minimum input | Unblocked IDs |
| --- | ---: | ---: | --- | --- | --- |
| Documentation links | 9 | 1 | Markdown | Tracked path index with anchors, requirements, source symbols, plan links and evidence targets | `documents-required`, `named-markdown`, `living-docs`, `project-skill-links`, `requirement-registry`, `plan-form`, `plan-ux-reference`, `plan-source-coverage`, `plan-parent-step` |
| UI imports and parts | 17 | 2 | Astro, CSS, Dart, HTML, JSON, Kotlin, Source, Svelte, Swift, TypeScript, Vue | UI roots, dependencies, exports and resolved imports by file, plus component bodies, entry points and library index | `ui-loading-states`, `ui-atomic-layers`, `ui-css-import-outside-app`, `ui-early-shell`, `ui-base-elements-in-library`, `ui-drag-source`, `ui-paths-library-config`, `ui-library-duplicate-parts`, `ui-library-near-copies`, `ui-library-doc-fresh` |
| Package roles and commands | 14 | 2 | JSON, Rust, Source, Swift | Package roots with manifest dependencies and scripts, plus gate roles, groups and command arguments | `rust-settings`, `suite-filters`, `js-project-script-roles`, `js-check-fallow-wired`, `deno-switch-off-guards`, `required-roles`, `required-shared-roles`, `package-groups-declared`, `role-tool-words`, `gate-hygiene`, `impact-review`, `command-words`, `performance-suite-required`, `swift-groups-required` |
| CI jobs and services | 10 | 2 | Source, YAML | Expanded workflows with job edges, variables and called steps, plus required suites, service settings and fixture paths | `env-config-sentry`, `e2e-ports`, `e2e-cleanup-accounts`, `nightly-e2e-workflow`, `workflow-blocking`, `workflow-mise-token`, `release-deploys`, `ci-pre-push-policy`, `ci-base-required`, `gitlab-ci-blocking` |
| Style definitions | 9 | 2 | CSS, Source | Ordered style declarations and exported classes, plus approved design tokens, fonts, contrast and theme values | `ui-undefined-theme-colour`, `ui-font-weight-parity`, `ui-font-family`, `ui-faint-text`, `ui-lost-utility`, `ui-typed-values`, `ui-screen-styling`, `ui-repeated-boxes`, `ui-design-tokens` |
| Effective tool settings | 9 | 2 | JSON, Shell, TOML, YAML | Settings resolved through ancestor files and imports, plus enabled tools, bundles, source roots and command overrides | `dart-flutter-skill-lints`, `agy-plugins`, `mcp-drift`, `fallow-settings`, `py-import-contract-required`, `secrets-config-guard`, `ruff-settings`, `python-dead-code-guards`, `shellcheckrc-guard` |
| Environment ownership | 7 | 2 | Dart, Go, JSON, Python, Rust, Swift, Web | Source to package and owner mapping, plus declared keys and schema per environment | `env-config-owner`, `env-config-json` |
| Run records | 7 | 2 | JSON, Markdown, Source | Expected source, proof, service and journey inventory, plus coverage and execution evidence and session state | `coverage-sources-listed`, `local-stack`, `formal-prover-gates`, `plan-journeys`, `plan-real-service`, `plan-staging-skip`, `plan-handoff-stop` |
| History and tracking | 6 | 2 | Dotenv, Git, Markdown, Source | Tracked and ignored paths with submodule entries, generated origins and digests, plus base and head history with manifest and lockfile changes | `generated-marks`, `env-config-dotenv`, `dependency-bump-only`, `plan-order`, `plan-hotfix`, `worktree-setup` |
| Test discovery | 3 | 1 | Dart, Python | Discovered suites, screen tests and ancestor fixture definitions with scope and coverage | `flutter-guideline-widget-test`, `pytest-shards`, `real-clock-tests` |
| Source references | 4 | 2 | Dart, Source | Package ownership and import edges, plus declarations and uses including message keys | `bloat-audit`, `project-stacks`, `dart-boundaries`, `text-walls` |
| Backend catalog | 2 | 2 | SQL, Source | Catalog definitions from ordered migrations and backend declarations, plus query sites and referenced names | `sql-rls-auth-cache`, `backend-query-names` |

## Syntax inventory at `17f491410`

The unit is a check ID in a file kind. Several reference IDs can feed
one check. Web groups the JavaScript and TypeScript rules. Source covers
shared checks once across all applicable suffixes. The earlier web and
Python rows appear as prior. The table shows the inventory before
the Dart port. All 19 Dart rows marked now have since been ported.
This inventory also includes checks that
the plan retires, so its totals are separate from the delivery plan.

Now means the input is one source file plus existing scope facts.
Change needs changed lines or selected paths. Schedule needs a run
trigger. Facts needs another file, an index or repository state.
Layout depends on physical lines. Tool names the additional processor.
Waiting counts change, schedule and facts. Skipped counts layout and
tool checks. Grammar availability is assessed separately.

For local performance rules, examples count positive annotations in
`tests/fixtures/performance`. For hooks they count test functions
that directly call the named function, by final call name. A test can
exercise several examples. Indirect integration coverage is excluded.
Local security counts use annotations under `tests/semgrep`. The external
manifest supplies IDs only. The two web language packs share IDs.
The inventory excludes host actions, chat messages, report-only
consumers and general tools without a local source rule.

| Kind | Now | Waiting | Skipped | Prior |
| --- | ---: | ---: | ---: | ---: |
| ARB | 1 | 0 | 0 | 0 |
| Astro | 2 | 1 | 0 | 0 |
| C++ | 0 | 1 | 0 | 0 |
| CSS | 2 | 10 | 0 | 0 |
| Dart | 19 | 7 | 4 | 0 |
| Dockerfile | 1 | 0 | 0 | 0 |
| Dotenv | 1 | 1 | 0 | 0 |
| Git | 0 | 1 | 0 | 0 |
| Go | 0 | 2 | 0 | 0 |
| HTML | 2 | 4 | 0 | 0 |
| INI | 1 | 0 | 0 | 0 |
| JSON | 1 | 18 | 0 | 0 |
| JSONC | 1 | 0 | 0 | 0 |
| Just | 1 | 0 | 0 | 0 |
| Kotlin | 0 | 2 | 0 | 0 |
| Less | 2 | 0 | 0 | 0 |
| Make | 1 | 0 | 0 | 0 |
| Markdown | 0 | 21 | 3 | 0 |
| Plist | 0 | 1 | 1 | 0 |
| Prisma | 1 | 0 | 0 | 0 |
| Procfile | 1 | 0 | 0 | 0 |
| Python | 0 | 3 | 2 | 15 |
| Rust | 7 | 3 | 0 | 0 |
| SCSS | 2 | 0 | 0 | 0 |
| SQL | 2 | 2 | 1 | 0 |
| Shell | 1 | 2 | 0 | 0 |
| Source | 0 | 21 | 3 | 0 |
| Svelte | 2 | 1 | 0 | 0 |
| Swift | 13 | 4 | 2 | 0 |
| TOML | 1 | 4 | 1 | 0 |
| TypeScript | 0 | 1 | 2 | 0 |
| Vue | 2 | 1 | 0 | 0 |
| Web | 0 | 2 | 2 | 27 |
| XML | 0 | 1 | 0 | 0 |
| YAML | 3 | 10 | 1 | 0 |
| Total | 70 | 124 | 22 | 42 |

| Kind | Check ID | Reference | Scope | Examples | Class |
| --- | --- | --- | --- | ---: | --- |
| ARB | ui-loading-states | `ui_loading.arb_findings` | Localized UI text | 0 | now |
| Astro | ui-colour-literal | `ui_rules.line_findings` | Owned non-theme UI | 2 | now |
| Astro | ui-loading-states | `ui_loading.loading_findings` | UI branches and imported parts | 0 | facts |
| Astro | ui-transition-all | `ui_rules.line_findings` | Owned UI | 2 | now |
| C++ | flutter-impeller-off | `flutter_renderer.impeller_findings` | Changed platform files | 0 | change |
| CSS | switch-offs-added | `comments.added_switch_offs` | Added text and file-specific markers | 0 | change |
| CSS | ui-colour-literal | `ui_rules.line_findings` | Owned non-theme UI | 2 | now |
| CSS | ui-css-import-outside-app | `ui_css_imports.outside_imports` | Package root and resolved stylesheets | 0 | facts |
| CSS | ui-faint-text | `ui_audit_rules.faint_findings` | Design palette and text context | 0 | facts |
| CSS | ui-font-family | `ui_audit_rules.font_findings` | Declared and allowed font families | 0 | facts |
| CSS | ui-font-weight-parity | `ui_audit_rules.weight_findings` | Design document and font sources | 0 | facts |
| CSS | ui-lost-utility | `ui_lost_utility.lost_utility_whole` | Layer order and stylesheets | 0 | facts |
| CSS | ui-repeated-boxes | `ui_atomic.box_findings` | Shared box declarations | 1 | facts |
| CSS | ui-screen-styling | `ui_atomic.screen_style_findings` | Class definitions and outside exports | 0 | facts |
| CSS | ui-transition-all | `ui_rules.line_findings` | Owned UI | 2 | now |
| CSS | ui-typed-values | `ui_whole.file_findings` | Design tokens and screen styles | 15 | facts |
| CSS | ui-undefined-theme-colour | `ui_rules.line_findings` | Utility names and theme definitions | 2 | facts |
| Dart | dart-boundaries | `dart_boundaries.validate_dart_boundaries` | Package imports and dependency roots | 8 | facts |
| Dart | dart-omitted-coverage | `dart_coverage.erased_dart` | Source declarations and coverage | 2 | tool:analyzer |
| Dart | dart-security | `dart-accept-invalid-certificate` | Local security pack | 0 | tool:Semgrep |
| Dart | dart-security | `dart-shell-process` | Local security pack | 0 | tool:Semgrep |
| Dart | env-config-owner | `env_config_scan.scan_source_findings` | Owned paths and config owner | 0 | facts |
| Dart | fixed-waits-tests | `real_clock.wait_hits` | UI tests and journeys | 4 | now |
| Dart | flutter-guideline-widget-test | `flutter_screens.guideline_problem` | Screen inventory and tests | 1 | facts |
| Dart | hot-path-await-in-loop | `await-in-loop-dart` | Production except generated and pack exclusions | 121 | layout |
| Dart | hot-path-await-in-loop | `in-order-needs-reason-dart` | Production except generated and pack exclusions | 11 | layout |
| Dart | hot-path-bool-array | `bool-array-dart` | Production except generated and pack exclusions | 1 | now |
| Dart | hot-path-hidden-deferral | `semgrep_report.refuse_hidden_deferrals` | Reachable spans from an analyzer report | 0 | tool:analyzer |
| Dart | hot-path-in-process-cache | `in-process-cache-dart` | Production except generated and pack exclusions | 1 | now |
| Dart | hot-path-json-column | `json-column-dart` | Production except generated and pack exclusions | 1 | now |
| Dart | hot-path-next-frame | `next-frame-call-dart` | Production except generated and pack exclusions | 13 | now |
| Dart | hot-path-regex-in-function | `regex-built-in-function-dart` | Production except generated and pack exclusions | 1 | now |
| Dart | hot-path-sequential-awaits | `sequential-awaits-dart` | Production except generated and pack exclusions | 2 | now |
| Dart | hot-path-serial-helper | `serial-bounded-helper-dart` | Production except generated and pack exclusions | 8 | now |
| Dart | hot-path-set-in-loop | `set-built-in-loop-dart` | Production except generated and pack exclusions | 9 | now |
| Dart | hot-path-url-parse-in-loop | `url-parse-in-loop-dart` | Production except generated and pack exclusions | 16 | now |
| Dart | hot-path-whole-rows | `whole-row-query-dart` | Production except generated and pack exclusions | 6 | now |
| Dart | hot-path-whole-rows | `whole-row-sql-dart` | Production except generated and pack exclusions | 1 | now |
| Dart | pbt-guards | `pbt_guards.pbt_file_hits` | Owned properties | 7 | now |
| Dart | positional-selectors | `real_clock.positional_selector_hits` | UI tests and journeys | 0 | now |
| Dart | real-clock-tests | `real_clock.clock_hits` | Test source | 0 | now |
| Dart | silent-drops | `silent_drops.silent_drop_hits` | Owned reply handling | 0 | now |
| Dart | switch-offs-added | `comments.added_switch_offs` | Added text and file-specific markers | 0 | change |
| Dart | ui-atomic-layers | `ui_atomic.layer_import_findings` | Library and relative target parts | 3 | facts |
| Dart | ui-colour-literal | `ui_rules.line_findings` | Owned non-theme UI | 2 | now |
| Dart | ui-library-duplicate-parts | `ui_library.part_findings` | Exported library parts | 2 | facts |
| Dart | ui-loading-states | `ui_loading.loading_findings` | UI branches and imported parts | 0 | facts |
| Dart | ui-screen-styling | `ui_atomic.native_screen_style_findings` | Non-theme screens outside library | 0 | now |
| Dart | ui-transition-all | `ui_rules.line_findings` | Owned UI | 2 | now |
| Dart | ui-typed-values | `ui_whole.native_findings` | Non-theme UI | 2 | now |
| Dockerfile | pbt-guards | `pbt_guards._config_pbt_hits` | Assignment files and CI | 0 | now |
| Dotenv | env-config-dotenv | `env_config_dotenv.variant_findings` | Tracked variants and ignore rules | 0 | facts |
| Dotenv | pbt-guards | `pbt_guards._config_pbt_hits` | Assignment files and CI | 0 | now |
| Git | worktree-setup | `submodules.submodule_names` | Tree and submodule declarations | 0 | facts |
| Go | env-config-owner | `env_config_scan.scan_source_findings` | Owned paths and config owner | 0 | facts |
| Go | switch-offs-added | `comments.added_switch_offs` | Added text and file-specific markers | 0 | change |
| HTML | switch-offs-added | `comments.added_switch_offs` | Added text and file-specific markers | 0 | change |
| HTML | ui-base-elements-in-library | `ui_library.base_element_hits` | Component library boundaries | 0 | facts |
| HTML | ui-colour-literal | `ui_rules.line_findings` | Owned non-theme UI | 2 | now |
| HTML | ui-early-shell | `ui_shell.shell_findings` | App entry and prerender state | 4 | facts |
| HTML | ui-loading-states | `ui_loading.loading_findings` | UI branches and imported parts | 0 | facts |
| HTML | ui-transition-all | `ui_rules.line_findings` | Owned UI | 2 | now |
| INI | pbt-guards | `pbt_guards._config_pbt_hits` | Assignment files and CI | 0 | now |
| JSON | agy-plugins | `agy_plugins.agy_plugin_hits` | Declared and installed bundles | 0 | facts |
| JSON | command-words | `command_words.direct` | Runner settings and expanded commands | 3 | facts |
| JSON | deno-switch-off-guards | `deno_guards.validate_deno_config` | Commands and imports | 11 | facts |
| JSON | env-config-json | `env_config.env_config_findings` | Schema and declared environment | 22 | facts |
| JSON | fallow-settings | `fallow_settings.named_config_hits` | Inherited tool settings | 0 | facts |
| JSON | formal-prover-gates | `formal_gates.formal_prover_gate_hits` | Proof files and commands | 1 | facts |
| JSON | gate-hygiene | `gate_hygiene.validate_gate_hygiene` | Commands and manifests | 16 | facts |
| JSON | impact-review | `gate_config.parse_config` | Package relationships and impact settings | 25 | facts |
| JSON | js-check-fallow-wired | `gate_config.validate_package_services` | Required scripts | 5 | facts |
| JSON | js-project-script-roles | `gate_config.validate_package_services` | Package commands and gate definitions | 5 | facts |
| JSON | mcp-drift | `mcp_sync.mcp_drift_hits` | Config sources and generated settings | 1 | facts |
| JSON | package-groups-declared | `gate_config.validate_manifest_groups` | Manifests and package group definitions | 3 | facts |
| JSON | pbt-guards | `pbt_guards._config_pbt_hits` | Assignment files and CI | 0 | now |
| JSON | performance-suite-required | `gate_config.validate_performance` | Declared performance suite | 2 | facts |
| JSON | required-roles | `gate_config.require_roles` | Package roles | 0 | facts |
| JSON | required-shared-roles | `dependency_graph.require_shared_roles` | Shared roles across packages | 0 | facts |
| JSON | role-tool-words | `tool_setup.require_role_tool` | Roles and selected tools | 4 | facts |
| JSON | switch-offs-added | `comments.added_switch_offs` | Added text and file-specific markers | 0 | change |
| JSON | ui-paths-library-config | `whole_project.ui_hits` | UI root and library membership | 1 | facts |
| JSONC | pbt-guards | `pbt_guards._config_pbt_hits` | Assignment files and CI | 0 | now |
| Just | pbt-guards | `pbt_guards._config_pbt_hits` | Assignment files and CI | 0 | now |
| Kotlin | switch-offs-added | `comments.added_switch_offs` | Added text and file-specific markers | 0 | change |
| Kotlin | ui-library-duplicate-parts | `ui_library.part_findings` | Exported library parts | 2 | facts |
| Less | ui-colour-literal | `ui_rules.line_findings` | Owned non-theme UI | 2 | now |
| Less | ui-transition-all | `ui_rules.line_findings` | Owned UI | 2 | now |
| Make | pbt-guards | `pbt_guards._config_pbt_hits` | Assignment files and CI | 0 | now |
| Markdown | adr-scope | `plans.validate_decisions` | Changed decisions | 5 | change |
| Markdown | documents-required | `plans.validate_documents` | Required docs across the tree | 2 | facts |
| Markdown | instruction-wording | `project_files.instruction_lint` | Instruction lines and fenced examples | 0 | layout |
| Markdown | lean-rule-files | `rule_files.rule_file_hits` | Instruction lengths | 1 | layout |
| Markdown | living-docs | `doc_checks.doc_hits` | Referenced files and symbols | 0 | facts |
| Markdown | long-skill-reference-prose | `rule_files.long_reference_hits` | Consecutive prose lines | 2 | layout |
| Markdown | named-markdown | `whole_project.unnamed_markdown` | Links from other tracked documents | 2 | facts |
| Markdown | plan-form | `plans.validate_plan` | Plan and requirements | 62 | facts |
| Markdown | plan-handoff-stop | `plans.planning_feedback` | Plan feedback and session | 9 | facts |
| Markdown | plan-hotfix | `plan_hotfix.hotfix_problem` | Plan and commit history | 19 | facts |
| Markdown | plan-journeys | `plan_runs.run_line` | Journey steps and test records | 0 | facts |
| Markdown | plan-local-stack-e2e | `plan_e2e.journey_line_problem` | Changed UI and plan | 3 | change |
| Markdown | plan-new-features | `plan_features.unplanned` | Screen changes and plan | 0 | change |
| Markdown | plan-order | `plan_order.plan_first` | Plan and history | 0 | facts |
| Markdown | plan-parent-step | `plan_parent.close_problem` | Parent and child plans | 3 | facts |
| Markdown | plan-real-service | `plan_runs.run_errors` | Plan and service evidence | 0 | facts |
| Markdown | plan-removed-test-lines | `removed_tests.lost_assertions` | Test diff and plan | 0 | change |
| Markdown | plan-size-needed | `change_size.deferred_stage` | Changed scope | 1 | change |
| Markdown | plan-source-coverage | `plan_coverage.form_errors` | Source references and plan | 0 | facts |
| Markdown | plan-staging-skip | `plan_runs.staging_skip_check` | Plan and staging state | 5 | facts |
| Markdown | plan-ux-reference | `plans.ux_proof` | Plan and UI artifacts | 2 | facts |
| Markdown | project-skill-links | `doc_checks.skill_hits` | Relative targets | 0 | facts |
| Markdown | requirement-registry | `requirement_registry.validate_requirements` | Requirement IDs and references | 21 | facts |
| Markdown | ui-design-edit-approval | `plans.design_edit_refusals` | Design file diff and approvals | 0 | change |
| Plist | flutter-impeller-off | `flutter_renderer.impeller_findings` | Changed platform files | 0 | change |
| Plist | swift-security | `swift-ats-allows-insecure-loads` | Local security pack | 1 | tool:Semgrep |
| Prisma | hot-path-json-column | `json-column` | Production except generated and pack exclusions | 1 | now |
| Procfile | pbt-guards | `pbt_guards._config_pbt_hits` | Assignment files and CI | 0 | now |
| Python | ai-sdk-retries | `ai_retries.ai_retry_hits` | Production | 0 | prior |
| Python | env-config-owner | `env_config_scan.scan_source_findings` | Source paths and config ownership | 0 | facts |
| Python | fixed-waits-tests | `real_clock.wait_hits` | UI tests and journeys | 4 | prior |
| Python | hot-path-await-in-loop | `await-in-loop-python` | Production except generated and pack exclusions | 267 | layout |
| Python | hot-path-await-in-loop | `in-order-needs-reason-python` | Production except generated and pack exclusions | 12 | layout |
| Python | hot-path-bool-array | `bool-array-python` | Production except generated and pack exclusions | 1 | prior |
| Python | hot-path-in-process-cache | `in-process-cache-python` | Production except generated and pack exclusions | 2 | prior |
| Python | hot-path-json-column | `json-column-python` | Production except generated and pack exclusions | 2 | prior |
| Python | hot-path-regex-in-function | `regex-built-in-function-python` | Production except generated and pack exclusions | 3 | prior |
| Python | hot-path-sequential-awaits | `sequential-awaits-python` | Production except generated and pack exclusions | 2 | prior |
| Python | hot-path-serial-helper | `serial-bounded-helper-python` | Production except generated and pack exclusions | 15 | prior |
| Python | hot-path-set-in-loop | `set-built-in-loop-python` | Production except generated and pack exclusions | 4 | prior |
| Python | hot-path-url-parse-in-loop | `url-parse-in-loop-python` | Production except generated and pack exclusions | 10 | prior |
| Python | hot-path-whole-rows | `whole-entity-load-python` | Production except generated and pack exclusions | 9 | prior |
| Python | hot-path-whole-rows | `whole-row-sql-python` | Production except generated and pack exclusions | 3 | prior |
| Python | pbt-guards | `pbt_guards.pbt_file_hits` | Owned properties | 7 | prior |
| Python | positional-selectors | `real_clock.positional_selector_hits` | UI tests and journeys | 0 | prior |
| Python | py-security | `insecure-hash-algorithm-sha1` | Python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.dangerous-asyncio-create-exec.dangerous-asyncio-create-exec` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.dangerous-asyncio-exec.dangerous-asyncio-exec` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.dangerous-asyncio-shell.dangerous-asyncio-shell` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.dangerous-spawn-process.dangerous-spawn-process` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.dangerous-subprocess-use.dangerous-subprocess-use` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.dangerous-system-call.dangerous-system-call` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.dynamodb-filter-injection.dynamodb-filter-injection` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.mysql-sqli.mysql-sqli` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.psycopg-sqli.psycopg-sqli` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.pymssql-sqli.pymssql-sqli` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.pymysql-sqli.pymysql-sqli` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.sqlalchemy-sqli.sqlalchemy-sqli` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.tainted-code-exec.tainted-code-exec` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.tainted-html-response.tainted-html-response` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.tainted-html-string.tainted-html-string` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.tainted-pickle-deserialization.tainted-pickle-deserialization` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.aws-lambda.security.tainted-sql-string.tainted-sql-string` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.boto3.security.hardcoded-token.hardcoded-token` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.cryptography.security.empty-aes-key.empty-aes-key` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.cryptography.security.insecure-cipher-algorithms-arc4.insecure-cipher-algorithm-arc4` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.cryptography.security.insecure-cipher-algorithms-blowfish.insecure-cipher-algorithm-blowfish` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.cryptography.security.insecure-cipher-algorithms.insecure-cipher-algorithm-idea` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.cryptography.security.insecure-cipher-mode-ecb.insecure-cipher-mode-ecb` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.cryptography.security.insecure-hash-algorithms-md5.insecure-hash-algorithm-md5` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.cryptography.security.insecure-hash-algorithms.insecure-hash-algorithm-sha1` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.cryptography.security.insufficient-dsa-key-size.insufficient-dsa-key-size` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.cryptography.security.insufficient-ec-key-size.insufficient-ec-key-size` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.cryptography.security.insufficient-rsa-key-size.insufficient-rsa-key-size` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.cryptography.security.mode-without-authentication.crypto-mode-without-authentication` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.distributed.security.require-encryption` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.audit.avoid-insecure-deserialization.avoid-insecure-deserialization` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.django-using-request-post-after-is-valid.django-using-request-post-after-is-valid` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.hashids-with-django-secret.hashids-with-django-secret` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.code.user-eval-format-string.user-eval-format-string` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.code.user-eval.user-eval` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.code.user-exec-format-string.user-exec-format-string` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.code.user-exec.user-exec` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.command.command-injection-os-system.command-injection-os-system` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.command.subprocess-injection.subprocess-injection` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.csv-writer-injection.csv-writer-injection` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.email.xss-html-email-body.xss-html-email-body` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.email.xss-send-mail-html-message.xss-send-mail-html-message` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.open-redirect.open-redirect` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.path-traversal.path-traversal-open.path-traversal-open` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.raw-html-format.raw-html-format` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.reflected-data-httpresponse.reflected-data-httpresponse` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.reflected-data-httpresponsebadrequest.reflected-data-httpresponsebadrequest` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.request-data-fileresponse.request-data-fileresponse` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.request-data-write.request-data-write` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.sql.sql-injection-extra.sql-injection-using-extra-where` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.sql.sql-injection-rawsql.sql-injection-using-rawsql` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.sql.sql-injection-using-db-cursor-execute.sql-injection-db-cursor-execute` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.sql.sql-injection-using-raw.sql-injection-using-raw` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.ssrf.ssrf-injection-requests.ssrf-injection-requests` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.injection.ssrf.ssrf-injection-urllib.ssrf-injection-urllib` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.nan-injection.nan-injection` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.passwords.password-empty-string.password-empty-string` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.django.security.passwords.use-none-for-password-default.use-none-for-password-default` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.fastapi.security.wildcard-cors.wildcard-cors` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.audit.app-run-param-config.avoid_app_run_with_bad_host` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.audit.app-run-security-config.avoid_using_app_run_directly` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.audit.debug-enabled.debug-enabled` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.audit.directly-returned-format-string.directly-returned-format-string` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.audit.flask-url-for-external-true.flask-url-for-external-true` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.hashids-with-flask-secret.hashids-with-flask-secret` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.injection.csv-writer-injection.csv-writer-injection` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.injection.nan-injection.nan-injection` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.injection.os-system-injection.os-system-injection` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.injection.path-traversal-open.path-traversal-open` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.injection.raw-html-concat.raw-html-format` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.injection.ssrf-requests.ssrf-requests` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.injection.subprocess-injection.subprocess-injection` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.injection.tainted-sql-string.tainted-sql-string` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.injection.tainted-url-host.tainted-url-host` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.injection.user-eval.eval-injection` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.flask.security.injection.user-exec.exec-injection` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.jinja2.security.audit.autoescape-disabled-false.incorrect-autoescape-disabled` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.jinja2.security.audit.missing-autoescape-disabled.missing-autoescape-disabled` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.jwt.security.jwt-hardcode.jwt-python-hardcoded-secret` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.jwt.security.jwt-none-alg.jwt-python-none-alg` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.jwt.security.unverified-jwt-decode.unverified-jwt-decode` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.dangerous-asyncio-exec-tainted-env-args.dangerous-asyncio-exec-tainted-env-args` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.dangerous-asyncio-shell-tainted-env-args.dangerous-asyncio-shell-tainted-env-args` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.dangerous-code-run-tainted-env-args.dangerous-interactive-code-run-tainted-env-args` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.dangerous-os-exec-tainted-env-args.dangerous-os-exec-tainted-env-args` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.dangerous-spawn-process-tainted-env-args.dangerous-spawn-process-tainted-env-args` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.dangerous-subinterpreters-run-string-tainted-env-args.dangerous-subinterpreters-run-string-tainted-env-args` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.dangerous-subprocess-use-tainted-env-args.dangerous-subprocess-use-tainted-env-args` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.dangerous-system-call-tainted-env-args.dangerous-system-call-tainted-env-args` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.dangerous-testcapi-run-in-subinterp-tainted-env-args.dangerous-testcapi-run-in-subinterp-tainted-env-args` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.insecure-file-permissions.insecure-file-permissions` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.insecure-transport.requests.request-session-http-in-with-context.request-session-http-in-with-context` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.insecure-transport.requests.request-session-with-http.request-session-with-http` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.insecure-transport.requests.request-with-http.request-with-http` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.logging.logger-credential-leak.python-logger-credential-disclosure` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.md5-used-as-password.md5-used-as-password` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.network.bind.avoid-bind-to-all-interfaces` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.network.disabled-cert-validation.disabled-cert-validation` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.network.http-not-https-connection.http-not-https-connection` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.sha224-hash.sha224-hash` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.ssl-wrap-socket-is-deprecated.ssl-wrap-socket-is-deprecated` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.subprocess-shell-true.subprocess-shell-true` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.audit.weak-ssl-version.weak-ssl-version` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.dangerous-code-run.dangerous-interactive-code-run` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.dangerous-os-exec.dangerous-os-exec` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.dangerous-spawn-process.dangerous-spawn-process` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.dangerous-subinterpreters-run-string.dangerous-subinterpreters-run-string` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.dangerous-subprocess-use.dangerous-subprocess-use` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.dangerous-system-call.dangerous-system-call` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.dangerous-testcapi-run-in-subinterp.dangerous-testcapi-run-in-subinterp` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.deserialization.avoid-pyyaml-load.avoid-pyyaml-load` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.deserialization.avoid-unsafe-ruamel.avoid-unsafe-ruamel` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.deserialization.pickle.avoid-shelve` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.insecure-hash-algorithms-md5.insecure-hash-algorithm-md5` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.insecure-hash-algorithms.insecure-hash-algorithm-sha1` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.insecure-hash-function.insecure-hash-function` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.insecure-uuid-version.insecure-uuid-version` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.unverified-ssl-context.unverified-ssl-context` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.lang.security.use-defused-xml-parse.use-defused-xml-parse` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pycryptodome.security.insecure-cipher-algorithm-blowfish.insecure-cipher-algorithm-blowfish` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pycryptodome.security.insecure-cipher-algorithm-des.insecure-cipher-algorithm-des` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pycryptodome.security.insecure-cipher-algorithm-rc2.insecure-cipher-algorithm-rc2` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pycryptodome.security.insecure-cipher-algorithm-rc4.insecure-cipher-algorithm-rc4` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pycryptodome.security.insecure-cipher-algorithm.insecure-cipher-algorithm-xor` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pycryptodome.security.insecure-hash-algorithm-md2.insecure-hash-algorithm-md2` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pycryptodome.security.insecure-hash-algorithm-md4.insecure-hash-algorithm-md4` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pycryptodome.security.insecure-hash-algorithm-md5.insecure-hash-algorithm-md5` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pycryptodome.security.insecure-hash-algorithm.insecure-hash-algorithm-sha1` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pycryptodome.security.insufficient-dsa-key-size.insufficient-dsa-key-size` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pycryptodome.security.insufficient-rsa-key-size.insufficient-rsa-key-size` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pycryptodome.security.mode-without-authentication.crypto-mode-without-authentication` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pymongo.security.mongodb.mongo-client-bad-auth` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pyramid.audit.authtkt-cookie-httponly-unsafe-default.pyramid-authtkt-cookie-httponly-unsafe-default` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pyramid.audit.authtkt-cookie-httponly-unsafe-value.pyramid-authtkt-cookie-httponly-unsafe-value` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pyramid.audit.authtkt-cookie-samesite.pyramid-authtkt-cookie-samesite` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pyramid.audit.authtkt-cookie-secure-unsafe-default.pyramid-authtkt-cookie-secure-unsafe-default` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pyramid.audit.authtkt-cookie-secure-unsafe-value.pyramid-authtkt-cookie-secure-unsafe-value` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pyramid.audit.csrf-origin-check-disabled-globally.pyramid-csrf-origin-check-disabled-globally` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pyramid.audit.csrf-origin-check-disabled.pyramid-csrf-origin-check-disabled` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pyramid.audit.set-cookie-httponly-unsafe-default.pyramid-set-cookie-httponly-unsafe-default` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pyramid.audit.set-cookie-httponly-unsafe-value.pyramid-set-cookie-httponly-unsafe-value` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pyramid.audit.set-cookie-samesite-unsafe-default.pyramid-set-cookie-samesite-unsafe-default` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pyramid.audit.set-cookie-samesite-unsafe-value.pyramid-set-cookie-samesite-unsafe-value` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pyramid.audit.set-cookie-secure-unsafe-default.pyramid-set-cookie-secure-unsafe-default` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pyramid.audit.set-cookie-secure-unsafe-value.pyramid-set-cookie-secure-unsafe-value` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pyramid.security.csrf-check-disabled-globally.pyramid-csrf-check-disabled-globally` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pyramid.security.direct-use-of-response.pyramid-direct-use-of-response` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.pyramid.security.sqlalchemy-sql-injection.pyramid-sqlalchemy-sql-injection` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.sqlalchemy.security.audit.avoid-sqlalchemy-text.avoid-sqlalchemy-text` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.sqlalchemy.security.sqlalchemy-sql-injection.sqlalchemy-sql-injection` | python pack targets | 0 | tool:Semgrep |
| Python | py-security | `python.twilio.security.twiml-injection.twiml-injection` | python pack targets | 0 | tool:Semgrep |
| Python | pytest-shards | `shard_discovery.discovered_files` | Test tree and shared fixtures | 2 | facts |
| Python | python-dead-code-ast | `python_dead_code_ast._collect_candidates` | Empty modules | 0 | prior |
| Python | real-clock-tests | `real_clock.clock_hits` | Ancestor fixtures | 0 | facts |
| Python | silent-drops | `silent_drops.silent_drop_hits` | Owned replies | 0 | prior |
| Rust | env-config-owner | `env_config_scan.scan_source_findings` | Owned paths and config owner | 0 | facts |
| Rust | hot-path-json-column | `json-column-rust` | Production except generated and pack exclusions | 6 | now |
| Rust | hot-path-regex-in-function | `regex-built-in-function-rust` | Production except generated and pack exclusions | 11 | now |
| Rust | hot-path-set-in-loop | `set-built-in-loop-rust` | Production except generated and pack exclusions | 3 | now |
| Rust | hot-path-url-parse-in-loop | `url-parse-in-loop-rust` | Production except generated and pack exclusions | 6 | now |
| Rust | hot-path-whole-rows | `whole-row-sql-rust` | Production except generated and pack exclusions | 2 | now |
| Rust | pbt-guards | `pbt_guards.pbt_file_hits` | Owned properties | 7 | now |
| Rust | rust-settings | `rust_settings.validate_rust_command` | Cargo workspace and commands | 0 | facts |
| Rust | rust-switch-off-guards | `rust_switch_offs.rust_cfg_attr_hits` | Conditional attributes in source | 1 | now |
| Rust | switch-offs-added | `comments.added_switch_offs` | Added text and file-specific markers | 0 | change |
| SCSS | ui-colour-literal | `ui_rules.line_findings` | Owned non-theme UI | 2 | now |
| SCSS | ui-transition-all | `ui_rules.line_findings` | Owned UI | 2 | now |
| SQL | hot-path-json-column | `json-column` | Production except generated and pack exclusions | 18 | now |
| SQL | hot-path-whole-rows | `whole-row-sql-file` | Production except generated and pack exclusions | 7 | now |
| SQL | sql-invariants | `sql_invariants.sql_project_checks` | Schema and executable checks | 2 | tool:database |
| SQL | sql-rls-auth-cache | `supabase_rls.rls_hits_for_files` | Migration replay | 3 | facts |
| SQL | switch-offs-added | `comments.added_switch_offs` | Added text and file-specific markers | 0 | change |
| Shell | pbt-guards | `pbt_guards._config_pbt_hits` | Assignment files and CI | 0 | now |
| Shell | shellcheckrc-guard | `shellcheck_rc.rc_hits` | Ancestor settings and command options | 0 | facts |
| Shell | switch-offs-added | `comments.added_switch_offs` | Added text and file-specific markers | 0 | change |
| Source | assertion-balance | `comments.assertion_balance` | Removed assertions and tests | 0 | change |
| Source | backend-query-names | `backend_queries.backend_query_hits` | Backend declarations plus queries | 1 | facts |
| Source | bloat-audit | `bloat_audit.audit_repository` | Repository symbol use | 8 | facts |
| Source | bug-audit | `bug_audit.audit_bugs` | Changed source in multiple languages including Kotlin, Java, Ruby, Elixir, C and Go | 6 | change |
| Source | comment-blocks | `comments.validate_comments` | Physical grouping and hunks | 9 | layout |
| Source | comment-constraints | `whole_project.constraint_comments` | Added comments | 0 | change |
| Source | comment-markers | `whole_project.excuse_markers` | Comment line endings | 0 | layout |
| Source | coverage-sources-listed | `coverage_sources.require_listed_sources` | Package sources and coverage reports | 2 | facts |
| Source | dependency-bump-only | `dependency_versions.versions_only` | Manifest and lock changes | 0 | facts |
| Source | e2e-cleanup-accounts | `e2e_cleanup.e2e_cleanup_hits` | Tests, account fixtures and jobs | 2 | facts |
| Source | e2e-ports | `e2e_ports.e2e_port_hits` | Test servers and workflow | 0 | facts |
| Source | file-length | `gate_config.validate_file_sizes` | Physical lines and file exceptions | 3 | layout |
| Source | gate-wrote-files | `process_group.report_gate_edits` | Tracked outputs after a command | 0 | change |
| Source | generated-marks | `generated_marks.copy_findings` | Generated path metadata and contents | 0 | facts |
| Source | local-stack | `local_stack.local_stack_findings` | Backend setup and tests | 0 | facts |
| Source | project-stacks | `basic_mode.screen_stacks` | Package roots and screen imports | 0 | facts |
| Source | secrets-one-piece-keys | `secret_text.one_piece_keys` | Added source lines | 1 | change |
| Source | suite-filters | `suite_filters.reject_test_filters` | Test commands and suite settings | 8 | facts |
| Source | switch-offs-whole | `whole_project.switch_offs` | Whole tracked source and settings | 1 | schedule |
| Source | text-walls | `text_walls.judged` | Translation files and rendered text | 51 | facts |
| Source | ui-design-tokens | `ui_tokens.token_findings` | Design, tokens and code | 7 | facts |
| Source | ui-drag-source | `ui_drag.drag_findings` | Manifest dependencies and gestures | 1 | facts |
| Source | ui-library-doc-fresh | `ui_library.index_findings` | Library index and exports | 3 | facts |
| Source | ui-library-near-copies | `ui_atomic.near_copy_findings` | Existing component implementations | 0 | facts |
| Svelte | ui-colour-literal | `ui_rules.line_findings` | Owned non-theme UI | 2 | now |
| Svelte | ui-loading-states | `ui_loading.loading_findings` | UI branches and imported parts | 0 | facts |
| Svelte | ui-transition-all | `ui_rules.line_findings` | Owned UI | 2 | now |
| Swift | env-config-owner | `env_config_scan.scan_source_findings` | Owned paths and config owner | 0 | facts |
| Swift | hot-path-await-in-loop | `await-in-loop-swift` | Production except generated and pack exclusions | 139 | layout |
| Swift | hot-path-await-in-loop | `in-order-needs-reason-swift` | Production except generated and pack exclusions | 9 | layout |
| Swift | hot-path-bool-array | `bool-array-swift` | Production except generated and pack exclusions | 1 | now |
| Swift | hot-path-in-process-cache | `in-process-cache-swift` | Production except generated and pack exclusions | 1 | now |
| Swift | hot-path-json-column | `json-column-swift` | Production except generated and pack exclusions | 1 | now |
| Swift | hot-path-regex-in-function | `regex-built-in-function-swift` | Production except generated and pack exclusions | 2 | now |
| Swift | hot-path-sequential-awaits | `sequential-awaits-swift` | Production except generated and pack exclusions | 4 | now |
| Swift | hot-path-serial-helper | `serial-bounded-helper-swift` | Production except generated and pack exclusions | 10 | now |
| Swift | hot-path-set-in-loop | `set-built-in-loop-swift` | Production except generated and pack exclusions | 1 | now |
| Swift | hot-path-url-parse-in-loop | `url-parse-in-loop-swift` | Production except generated and pack exclusions | 6 | now |
| Swift | hot-path-whole-rows | `whole-row-query-swift` | Production except generated and pack exclusions | 6 | now |
| Swift | hot-path-whole-rows | `whole-row-sql-swift` | Production except generated and pack exclusions | 1 | now |
| Swift | swift-groups-required | `swift_setup.require_swift_groups` | Package roots and project settings | 0 | facts |
| Swift | swift-security | `swift-hardcoded-secret` | Local security pack | 1 | tool:Semgrep |
| Swift | swift-security | `swift-keychain-always-accessible` | Local security pack | 1 | tool:Semgrep |
| Swift | swift-security | `swift-secret-in-user-defaults` | Local security pack | 1 | tool:Semgrep |
| Swift | swift-security | `swift-trust-every-server-certificate` | Local security pack | 1 | tool:Semgrep |
| Swift | swift-security | `swift-weak-cipher` | Local security pack | 1 | tool:Semgrep |
| Swift | swift-security | `swift-weak-hash` | Local security pack | 2 | tool:Semgrep |
| Swift | switch-offs-added | `comments.added_switch_offs` | Added text and file-specific markers | 0 | change |
| Swift | ui-colour-literal | `ui_rules.line_findings` | Owned non-theme UI | 2 | now |
| Swift | ui-library-duplicate-parts | `ui_library.part_findings` | Exported library parts | 2 | facts |
| Swift | ui-screen-styling | `ui_atomic.native_screen_style_findings` | Non-theme screens outside library | 0 | now |
| Swift | ui-transition-all | `ui_rules.line_findings` | Owned UI | 2 | now |
| Swift | ui-typed-values | `ui_whole.native_findings` | Non-theme UI | 2 | now |
| TOML | pbt-guards | `pbt_guards._config_pbt_hits` | Assignment files and CI | 0 | now |
| TOML | py-import-contract-required | `python_setup.require_import_contract` | Import rules and source layout | 0 | facts |
| TOML | py-pyrefly-config | `gate_runner.validate_typing` | Effective checker configuration | 16 | tool:pyrefly |
| TOML | python-dead-code-guards | `python_dead_code.settings_switch_offs` | Module roots and effective configuration | 0 | facts |
| TOML | ruff-settings | `ruff_settings.validate_ruff_command` | Commands and inherited settings | 0 | facts |
| TOML | secrets-config-guard | `gitleaks_entries.validate_entries` | Scanner configuration and allow entries | 3 | facts |
| TypeScript | hot-path-hidden-deferral | `semgrep_report.refuse_hidden_deferrals` | Reachable spans from an analyzer report | 0 | tool:analyzer |
| TypeScript | js-untrusted-json | `untrusted_input.validate_typescript` | TypeScript program | 16 | tool:compiler |
| TypeScript | ui-library-duplicate-parts | `ui_library.part_findings` | Exported library parts | 2 | facts |
| Vue | ui-colour-literal | `ui_rules.line_findings` | Owned non-theme UI | 2 | now |
| Vue | ui-loading-states | `ui_loading.loading_findings` | UI branches and imported parts | 0 | facts |
| Vue | ui-transition-all | `ui_rules.line_findings` | Owned UI | 2 | now |
| Web | ai-sdk-retries | `ai_retries.ai_retry_hits` | Production | 0 | prior |
| Web | e2e-writes-through-ui | `e2e_writes.e2e_write_hits` | Journey tests | 0 | prior |
| Web | env-config-owner | `env_config_scan.scan_source_findings` | Source paths and config ownership | 0 | facts |
| Web | fixed-waits-tests | `real_clock.wait_hits` | UI tests and journeys | 4 | prior |
| Web | hot-path-await-in-loop | `await-in-loop-javascript` | Production except generated and pack exclusions | 296 | layout |
| Web | hot-path-await-in-loop | `hidden-sequential-loop-javascript` | Production except generated and pack exclusions | 36 | layout |
| Web | hot-path-await-in-loop | `in-order-needs-reason-javascript` | Production except generated and pack exclusions | 48 | layout |
| Web | hot-path-bool-array | `bool-array-javascript` | Production except generated and pack exclusions | 1 | prior |
| Web | hot-path-in-process-cache | `in-process-cache-javascript` | Production except generated and pack exclusions | 1 | prior |
| Web | hot-path-json-column | `json-column-javascript` | Production except generated and pack exclusions | 2 | prior |
| Web | hot-path-next-frame | `next-frame-call-javascript` | Production except generated and pack exclusions | 32 | prior |
| Web | hot-path-regex-in-function | `regex-built-in-function-javascript` | Production except generated and pack exclusions | 5 | prior |
| Web | hot-path-sequential-awaits | `sequential-awaits-javascript` | Production except generated and pack exclusions | 7 | prior |
| Web | hot-path-serial-helper | `serial-bounded-helper-javascript` | Production except generated and pack exclusions | 10 | prior |
| Web | hot-path-serial-helper | `serial-bounded-helper-javascript-options` | Production except generated and pack exclusions | 18 | prior |
| Web | hot-path-set-in-loop | `set-built-in-loop-javascript` | Production except generated and pack exclusions | 3 | prior |
| Web | hot-path-url-parse-in-loop | `url-parse-in-loop-javascript` | Production except generated and pack exclusions | 16 | prior |
| Web | hot-path-url-parse-in-loop | `url-parse-in-loop-javascript-destructuring` | Production except generated and pack exclusions | 9 | prior |
| Web | hot-path-whole-rows | `whole-row-query-javascript` | Production except generated and pack exclusions | 8 | prior |
| Web | hot-path-whole-rows | `whole-row-sql` | Production except generated and pack exclusions | 1 | prior |
| Web | js-security | `javascript.angular.security.detect-angular-element-taint.detect-angular-element-taint` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.angular.security.detect-angular-sce-disabled.detect-angular-sce-disabled` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.angular.security.detect-angular-trust-as-method.detect-angular-trust-as-method` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.argon2.security.unsafe-argon2-config.unsafe-argon2-config` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.aws-lambda.security.detect-child-process.detect-child-process` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.aws-lambda.security.dynamodb-request-object.dynamodb-request-object` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.aws-lambda.security.knex-sqli.knex-sqli` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.aws-lambda.security.mysql-sqli.mysql-sqli` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.aws-lambda.security.pg-sqli.pg-sqli` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.aws-lambda.security.sequelize-sqli.sequelize-sqli` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.aws-lambda.security.tainted-html-response.tainted-html-response` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.aws-lambda.security.tainted-html-string.tainted-html-string` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.aws-lambda.security.vm-runincontext-injection.vm-runincontext-injection` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.browser.security.open-redirect.js-open-redirect` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.browser.security.raw-html-concat.raw-html-concat` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.browser.security.wildcard-postmessage-configuration.wildcard-postmessage-configuration` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.chrome-remote-interface.security.audit.chrome-remote-interface-compilescript-injection.chrome-remote-interface-compilescript-injection` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.deno.security.audit.deno-dangerous-run.deno-dangerous-run` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.express-check-directory-listing.express-check-directory-listing` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.express-cookie-settings.express-cookie-session-default-name` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.express-cookie-settings.express-cookie-session-no-domain` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.express-cookie-settings.express-cookie-session-no-expires` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.express-cookie-settings.express-cookie-session-no-httponly` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.express-cookie-settings.express-cookie-session-no-path` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.express-cookie-settings.express-cookie-session-no-secure` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.express-jwt-not-revoked.express-jwt-not-revoked` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.express-libxml-noent.express-libxml-noent` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.express-open-redirect.express-open-redirect` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.express-path-join-resolve-traversal.express-path-join-resolve-traversal` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.express-res-sendfile.express-res-sendfile` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.express-session-hardcoded-secret.express-session-hardcoded-secret` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.express-ssrf.express-ssrf` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.express-third-party-object-deserialization.express-third-party-object-deserialization` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.express-xml2json-xxe-event.express-xml2json-xxe-event` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.res-render-injection.res-render-injection` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.audit.xss.direct-response-write.direct-response-write` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.cors-misconfiguration.cors-misconfiguration` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.express-expat-xxe.express-expat-xxe` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.express-insecure-template-usage.express-insecure-template-usage` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.express-jwt-hardcoded-secret.express-jwt-hardcoded-secret` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.express-phantom-injection.express-phantom-injection` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.express-puppeteer-injection.express-puppeteer-injection` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.express-sandbox-injection.express-sandbox-code-injection` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.express-vm-injection.express-vm-injection` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.express-vm2-injection.express-vm2-injection` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.express-xml2json-xxe.express-xml2json-xxe` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.injection.raw-html-format.raw-html-format` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.require-request.require-request` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.express.security.x-frame-options-misconfiguration.x-frame-options-misconfiguration` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.intercom.security.audit.intercom-settings-user-identifier-without-user-hash.intercom-settings-user-identifier-without-user-hash` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.jose.security.jwt-hardcode.hardcoded-jwt-secret` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.jose.security.jwt-none-alg.jwt-none-alg` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.jsonwebtoken.security.jwt-hardcode.hardcoded-jwt-secret` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.jsonwebtoken.security.jwt-none-alg.jwt-none-alg` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.jwt-simple.security.jwt-simple-noverify.jwt-simple-noverify` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.lang.security.audit.code-string-concat.code-string-concat` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.lang.security.audit.sqli.node-knex-sqli.node-knex-sqli` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.lang.security.detect-eval-with-expression.detect-eval-with-expression` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.node-crypto.security.aead-no-final.aead-no-final` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.node-crypto.security.create-de-cipher-no-iv.create-de-cipher-no-iv` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.node-crypto.security.gcm-no-tag-length.gcm-no-tag-length` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.passport-jwt.security.passport-hardcode.hardcoded-passport-secret` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `javascript.sequelize.security.audit.sequelize-injection-express.express-sequelize-injection` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `problem-based-packs.insecure-transport.js-node.bypass-tls-verification.bypass-tls-verification` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `typescript.angular.security.audit.angular-domsanitizer.angular-bypasssecuritytrust` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `typescript.aws-cdk.security.audit.awscdk-bucket-encryption.awscdk-bucket-encryption` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `typescript.aws-cdk.security.audit.awscdk-bucket-enforcessl.aws-cdk-bucket-enforcessl` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `typescript.aws-cdk.security.audit.awscdk-sqs-unencryptedqueue.awscdk-sqs-unencryptedqueue` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `typescript.aws-cdk.security.awscdk-bucket-grantpublicaccessmethod.awscdk-bucket-grantpublicaccessmethod` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `typescript.aws-cdk.security.awscdk-codebuild-project-public.awscdk-codebuild-project-public` | javascript, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `typescript.react.security.audit.react-dangerouslysetinnerhtml.react-dangerouslysetinnerhtml` | javascript, react, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `typescript.react.security.audit.react-unsanitized-method.react-unsanitized-method` | javascript, react, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `typescript.react.security.audit.react-unsanitized-property.react-unsanitized-property` | javascript, react, typescript pack targets | 0 | tool:Semgrep |
| Web | js-security | `typescript.react.security.react-insecure-request.react-insecure-request` | javascript, react, typescript pack targets | 0 | tool:Semgrep |
| Web | pbt-guards | `pbt_guards.pbt_file_hits` | Owned properties | 7 | prior |
| Web | positional-selectors | `real_clock.positional_selector_hits` | UI tests and journeys | 0 | prior |
| Web | real-clock-tests | `real_clock.clock_hits` | Test files | 0 | prior |
| Web | send-limit-scan | `send-limit-code-scheduled-js` | Production except generated and pack exclusions | 0 | schedule |
| Web | silent-drops | `silent_drops.silent_drop_hits` | Owned replies | 0 | prior |
| Web | ui-atomic-layers | `ui_atomic.layer_import_findings` | Library parts | 3 | prior |
| Web | ui-base-elements-in-library | `ui_library.base_element_hits` | UI outside library | 0 | prior |
| Web | ui-colour-literal | `ui_rules.line_findings` | Non-theme UI | 2 | prior |
| Web | ui-disclosure-part | `ui_atomic.disclosure_hits` | UI outside library | 0 | prior |
| Web | ui-drag-source | `ui_drag.drag_findings` | Marked UI | 1 | prior |
| Web | ui-duplicate-react-key | `ui_audit_rules.duplicate_sibling_keys` | JSX siblings | 0 | prior |
| Web | ui-loading-states | `ui_loading.loading_findings` | UI | 0 | prior |
| Web | ui-screen-styling | `ui_atomic.screen_style_findings` | Screens | 0 | prior |
| Web | ui-transition-all | `ui_rules.line_findings` | Owned UI | 2 | prior |
| Web | ui-typed-values | `ui_whole.file_findings` | UI | 15 | prior |
| XML | flutter-impeller-off | `flutter_renderer.impeller_findings` | Changed platform files | 0 | change |
| YAML | ci-base-required | `ci_setup.require_ci_base` | CI bases and repository layout | 11 | facts |
| YAML | ci-pre-push-policy | `ci_jobs.workflow_gap` | Required workflow jobs | 0 | facts |
| YAML | dart-decimate-config | `decimate_resolved.decimate_hits` | Effective analysis configuration | 0 | tool:decimate |
| YAML | dart-flutter-skill-lints | `dart_boundaries.validate_dart_plugins` | Analyzer imports and enabled plugins | 0 | facts |
| YAML | env-config-sentry | `env_config._deploy_findings` | Deployment jobs and configuration | 0 | facts |
| YAML | gitlab-ci-blocking | `gitlab_ci.gitlab_workflow_hits` | Included jobs and rules | 2 | facts |
| YAML | nightly-e2e-workflow | `nightly_e2e_workflow.nightly_workflow_hits` | Required suites and schedules | 4 | facts |
| YAML | pbt-guards | `pbt_guards._config_pbt_hits` | Assignment files and CI | 0 | now |
| YAML | release-deploys | `release_deploys.release_hits` | Release and deployment jobs | 23 | facts |
| YAML | switch-offs-added | `comments.added_switch_offs` | Added text and file-specific markers | 0 | change |
| YAML | workflow-blocking | `workflow_blocking.workflow_hits` | Job references and invoked scripts | 10 | facts |
| YAML | workflow-cache-warnings | `ci_cache.browser_cache_messages` | Browser cache steps | 1 | now |
| YAML | workflow-mise-token | `whole_project.workflow_mise_token_hits` | Steps and shell variable state | 0 | facts |
| YAML | workflow-secret-upload | `ci_secret_upload.secret_upload_hits` | Workflow upload steps | 27 | now |
