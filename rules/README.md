# Syntax rules

Add one file for each rule and language in this folder. Name it
`<id>.typescript.yml` or `<id>.javascript.yml`. The build embeds every rule.
Only README.md and CANDIDATES.md are documentation.
TypeScript rules also run on TSX, and JavaScript rules also run on JSX.

Use `id`, `language`, `rule` and optional `constraints` and `constants` at the top level.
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

Use `constants: {DELAY: {below: 17}}` to require a numeric capture below
17. Use `constants: {VALUE: {unlessText: {characters: 20, words: 2}}}`
to exclude text meeting both minimums. Each key names a capture without
the dollar sign. A branch without that capture has no value test.

The engine folds arithmetic on number literals and joins of string literals.
A name may refer to a visible `const` with a literal initializer in this file.
Calls, mutable bindings, imported values and expressions with names stay
unknown. An unknown value fails the numeric test and cannot exclude a hit.
