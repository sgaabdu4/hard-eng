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
simple class names, and a substitution that stands alone does not count
as a word. Two utilities count, or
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
`@playwright/test` anywhere in the tree. All four skip tool roots and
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

A name is followed only if its variable has one write.
See [the position lists](LIMITS.md#following-names) for the exact bounds.
