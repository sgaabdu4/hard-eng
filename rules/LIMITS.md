# JavaScript parsing limits

- Auto-accessors such as `class C { accessor x = 1 }` fail with tree-sitter-javascript 0.25.0. Semgrep 1.187.0 reads the file.
- Deferred imports such as `import defer * as mod from "./mod.js"` fail with tree-sitter-javascript 0.25.0. Semgrep 1.187.0 reports a partial parse and can still find a match on the next line.
