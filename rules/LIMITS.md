# Partial parses

Both scan methods return a single result. Call `into_parts()` to get
findings together with partly read files and their inclusive, one-based
error ranges. A rule skips unread tokens and matches with errors or
missing tokens in their own subtree. A whole subtree still matches
under an error node. For example, an unfinished declaration can leave
a later call intact in TypeScript but only loose SQL tokens in Dart.
A rule that ignores type arguments can still
match a call with an error confined to those arguments. For example,
`new Array<boolean,,string>(n).fill(false)` keeps its finding, as in
Semgrep 1.187.0.
Other matches in the file and later files are retained. Rule examples
must parse completely.

| Work owed at integration | Test |
| --- | --- |
| Caller and compiler job | Block a rejected file even when there are no findings. On compiler success print each partial path and range, since the grammar may lag the language. |
| Grammar pin freshness | At each language update, check the partial cases against its compiler and update the pinned reader for accepted syntax. |

Semgrep 1.187.0 also reports partial parses for `interface Box<in T>`,
`interface Box<in out T>` and `import source x from "./a.wasm"`.
Both scanners report a boolean array on the next line. Grammars can
recover different spans for other invalid input.

## Delay names after blocks

Semgrep can propagate a numeric delay from a preceding `if`, `try`
or `switch` block into an unresolved read after the block. The syntax
reader follows that result. For example, `if (ready) { let d = 0; }
setTimeout(run, d)` reports a short delay. A block-local binding cannot
supply that value at runtime. A finding does not establish that the
read resolves to the same declaration.

## JavaScript grammar limits

- Auto-accessors such as `class C { accessor x = 1 }` fail with tree-sitter-javascript 0.25.0. Semgrep 1.187.0 reads the file.
- Deferred imports such as `import defer * as mod from "./mod.js"` fail with tree-sitter-javascript 0.25.0. Semgrep 1.187.0 reports a partial parse and can still find a match on the next line.
