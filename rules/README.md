# Syntax rules

Add one file for each rule and language in this folder. Name it
`<id>.typescript.yml`, `<id>.javascript.yml` or `<id>.python.yml`.
The build embeds every rule. Python rules read `.py` and `.pyi` files.
Only README.md, CANDIDATES.md and LIMITS.md are documentation.
TypeScript rules also run on TSX, and JavaScript rules also run on JSX.

Use `id`, `language`, `rule` and optional `constraints`, `constants`, `scope` and `when` at the top level.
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
line. By default the result contains every matching node.

## Matching expressions

The optional `syntax` field selects a view of the same parse tree.
`exact` keeps all nodes. `groups` looks through grouped expressions.
`values` also looks through `as` assertions and skips type arguments
and optional-call punctuation. `operands` looks through groups, `as`
and `satisfies` while retaining the call syntax. A match reports the
location of the inner expression. Scope checks use the original tree.

## Syntax variants

`cargo test --test rule_variants` generates single-site edits of the
bad and good examples. It checks the originating rule's line numbers,
including repeated findings, against the reviewed reference results.
A path selects the grammar. The generator discards edits that the
grammar rejects. It does not run a type checker or resolve names.
Import statements with no applicable edit, empty
modules and comments can contribute no variants.

To repeat the comparison, use Semgrep 1.187.0, Python with PyYAML and
a clone containing the pinned commit `17f491410`. The script extracts
its rules and hooks in a temporary directory. The external tools only
run during regeneration.

```sh
out=$(mktemp -d)
RULE_VARIANTS="$out/engine" cargo test --test rule_variants
python3 -B tests/rule_reference.py "$out/engine" "$out/reference" "$out/differences" \
  --snapshot "$out/expected.json"
```

The reference and differences are JSON lines. Each record identifies
the rule, path, edit, source and reported lines. A difference also
includes the reference lines and the proposed exception, if any.
The comparison fails for unclassified differences. Check every proposed
exception against `CANDIDATES.md` before accepting the snapshot.
The snapshot groups consecutive equal line lists with a repeat count,
in reverse order so the test can pop them. Refresh
`tests/data/rule_variants.json` only after checking the comparison.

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

The screen and typed scopes treat theme files as tokens only in plain JS and TS.

Use `when: {TARGET: {folders: [lower, leaf]}}` to restrict a branch
that binds `$TARGET` to files under either folder. The names are whole
path segments, matched without case. Branches without that capture still
apply. Use `exceptStemSuffix: button` to skip one branch in files whose
stem ends in Button, regardless of case. Every example of a rule with `when` needs a repository-relative `path`.
Use `source` and `path` for passing cases and include `lines` for bad cases.
The reader applies file selection and capture conditions to that path.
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
imports are playwright, selenium and appium. Two scopes read owned
`.py` files only. `owned-source` excludes tests. `module` includes tests
and excludes package initializers and test fixtures.

Use `constants: {DELAY: {below: 17}}` to require a numeric capture below
17. Use `constants: {VALUE: {unlessText: {characters: 20, words: 2}}}`
to exclude text meeting both minimums. Each key names a capture without
the dollar sign. A branch without that capture has no value test.

The engine folds arithmetic on number literals and joins of string literals.
A name may refer to a visible `const` or an unreassigned `let` with a literal
initializer in this file. Calls, reassigned bindings, imports and expressions with names stay
unknown. An unknown value fails the numeric test and cannot exclude a hit.
