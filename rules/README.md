# Syntax rules

Add one file for each rule and language in this folder. Name it
`<id>.typescript.yml` or `<id>.javascript.yml`. The build embeds every rule.
Only README.md and CANDIDATES.md are documentation.
TypeScript rules also run on TSX, and JavaScript rules also run on JSX.

Use only `id`, `language`, `rule` and optional `constraints` at the top level.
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
