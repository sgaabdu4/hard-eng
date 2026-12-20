# Partial parses

Call `into_parts()` to get findings and one partial record per affected
path. Each unread range has zero-based half-open byte offsets. The
printed lines and byte columns start at one and include both ends.
A missing token can have an empty span at its insertion point. Damage
inside a call can make the whole call unread. Recovery keeps complete
subtrees separate where the parser preserves their boundaries.
YAML recovery can leave later lines outside the parsed
tree. Its last range extends through the end of the file. A finding
outside a range can still need an import inside it. The class
"finding needs an import inside an unread range" covers 86 missing
findings in 76 damaged cases with 27 distinct texts and zero losses
in real files. Each unread range contains the required import keyword.
Removing the damage restores all 86 findings.

Structural matches normally skip subtrees with errors or missing
tokens. The property and configuration readers can inspect individual
lines in damaged documents. They skip lines covered by unread ranges,
which can also hide intact text beside the damage. A whole subtree can still match under
an error node. For example, an unfinished declaration can leave
a later call intact in TypeScript but only loose SQL tokens in Dart.
A rule that ignores type arguments can still
match a call with an error confined to those arguments. For example,
`new Array<boolean,,string>(n).fill(false)` keeps its finding, as in
Semgrep 1.187.0.
If an earlier damaged branch contains a rule's `unreadContext`
pattern, the reader skips matches from that branch through the end of
the enclosing block or file. The damaged text could contain the
exception that would excuse the match. This can also hide a genuine
finding later in the same block. Rule examples must parse completely.

## Single-file limits

The resolver joins possible branches without evaluating conditions.
It does not follow exports. A package
prefix on a Dart palette can therefore report a different class of the
same name. A growable Boolean list needs a repair that preserves growth
before it can be reported. A fixed list with explicit `growable: false`
counts. Sequential awaits are paired in source order. The reader does
not validate whether a declaration such as a late local await is legal.

| Work owed at integration | Test |
| --- | --- |
| Caller and compiler job | Block a rejected file even when there are no findings. On compiler success print each partial path and range. The printed line must warn that findings outside the range can be missing when they need a fact inside it. |
| Printing unread ranges | A command prints the record: not proven, no command is wired in this slice. |
| Growable Boolean list | Needs a message with a repair that fits before it can stop. No real sites changed. |
| Grammar pin freshness | At each language update, check the partial cases against its compiler and update the pinned reader for accepted syntax. |

Semgrep 1.187.0 also reports partial parses for `interface Box<in T>`,
`interface Box<in out T>` and `import source x from "./a.wasm"`.
Both scanners report a boolean array on the next line. Grammars can
recover different spans for other invalid input.

## Following names

A `var` declared inside an earlier branch is visible in the enclosing
function. A block-local `let` or `const` cannot supply a value after its
block. A later straight-line update cannot reach a timer. Inside a loop
the same update can reach the next iteration.

On a write, the engine follows the forms that the reference follows in
that grammar. For example, Python accepts joins of literal strings and
names. JavaScript numeric writes exclude `8 + 8` and casts through
`unknown`, even though arithmetic directly in a call can fold.
Following names stops at depth 64 for web values, 12 for Python patterns
and 8 for Dart patterns. Unknown bindings or unsupported statements can
hide findings. A wildcard import does not count as a write to other names.

A timer or regex check can lose a reference finding for any of these reasons.

- A second write to an outer name makes its value uncertain. A nested
  function that writes the name counts even when declared after the
  call and never invoked.
- A write the reference overlooks can replace a literal. Examples
  include a destructuring assignment, an import, a function or class
  definition, a deletion and a write through a closure.
- A handler can supply a different value. This can hide a real finding
  when the try body cannot fail.

A missing value on one path does not cancel a known literal on another.
The unbound Python read fails and an unset JavaScript delay acts like
zero. Drag event names and repeated Python imports require only one
matching path. A parameter or loop target can hide an outer event name.
An intervening update can replace it on every path.

An imported `retry` does not bind the property in `page.retry()`.
The syntax identifies a member access on a separate receiver, so the
import rule excludes it even when the receiver's runtime type is unknown.
The web URL check treats a writer as potentially active if it is a
method, arrow, function expression or referenced function declaration.
Only a declaration with no reference outside its body in the file is
treated as unused. In a script that is not a module another script can
reach a top-level function by its global name.

Findings retain multiplicity. Two short timers on one line report
twice, as can the overlapping qualified and bare Rust configuration
matches. The Python set and web drag rulings keep one finding per
rule, file and line. Other rule files can request their own grouping
with `oncePerLine`.

A workflow can contain several YAML documents or whitespace that a
different reader rejects. When the parser reads those documents
without error, each is checked. Acceptance by the CI host is unverified.
The pinned reference rows and their comparison checks retire together.

## JavaScript grammar limits

- Auto-accessors such as `class C { accessor x = 1 }` fail with tree-sitter-javascript 0.25.0. Semgrep 1.187.0 reads the file.
- Deferred imports such as `import defer * as mod from "./mod.js"` fail with tree-sitter-javascript 0.25.0. Semgrep 1.187.0 reports a partial parse and can still find a match on the next line.

## TypeScript grammar limits

The release comparison found 41 partial files among 4,487 TypeScript
files and none in the single TSX sample. Of those 41 files, 25 were
`.d.ts`, four were `.d.cts`, one was `.d.mts` and 11 were `.ts`.
There were zero findings of today's tools inside these ranges on the real corpus of 4,487 files.
The registry listed 0.23.2 as
the latest stable release of tree-sitter-typescript on 20 December 2026.
The counts group files by the syntax at the first failed declaration.

| Syntax at the failure | Files |
| --- | ---: |
| Generic parameters marked `out` | 9 |
| Generic parameters marked `in` | 3 |
| Type arguments on `import("x").Box<T>` | 5 |
| Indexed access on an import type | 2 |
| A `global` block inside an ambient module | 8 |
| Type-only wildcard re-exports | 3 |
| Anonymous default function signatures in declaration files | 3 |
| An interface field named `abstract` | 1 |
| Mapped keys over `keyof readonly any[]` | 1 |
| Module declarations with a `with` attribute | 1 |
| Overloaded signatures following a conditional return type | 1 |
| Empty type parameter lists in examples | 2 |
| Fenced text in examples | 2 |

Two of the five generic import files also contain unread indexed import
types, for four files with that form. The last two rows include invalid
input. A partial parse alone does not establish compiler validity.

The reader marks the whole damaged interface, type alias, ambient module,
class with an import type,
type-only export or anonymous default signature as unread and withholds
matches that start inside that declaration. The compiler can accept a file with such a range.
For example, a literal type such as
`'jsonb' | 'SELECT * FROM t' | 'bg-[#abc]' | 'transition-all' | '#a12'`
can otherwise trigger the JSON column, whole row, literal colour,
transition and typed value rules inside an interface or type argument.
The same five checks can read strings in a module specifier. A valid call
outside the declaration remains eligible, even on the same line.

## CSS grammar limits

On 20 December 2026 the latest stable tree-sitter-css release was
0.25.0. Six of nine files contained valid CSS forms that the grammar
does not read. No reference finding fell inside an unread range.
Five affected files were each a single line. The range covers the
declaration or the media prelude. Later declarations on that line
remain eligible.

| Form | Example |
| --- | --- |
| Local fragment | `mask: url(#shape-mask)` |
| Unquoted relative font URL followed by a format | `src: url(./icon.woff)format("woff")` |
| Media query with a comparison | `@media only screen and (width<=600px)` |
| Escaped dot in a custom property | `--theme\.ink: #ffffff` |

## Trial of a new stable grammar

Before changing either pin, rerun both tables with the release build and
the same input and reference lists. Run
`RULE_TYPES_REAL="$types" RULE_CSS_REAL="$css" cargo test --release --test rule_types -- --nocapture`.
Each directory holds the neutral sources, a `files` list of relative
paths followed by a tab and the UI flag, and the `reference` file
of tab-separated rule, path and line results from the pinned tools.
The test prints the partial count, files and ranges and compares them
with the recorded table. Since the reference lists report lines, a reference hit on any
line touched by a range fails the trial for inspection. The joined-line
cases check the exact bytes and retained findings separately. The ordinary gate checks the recorded comparison and the
generated declarations without access to those sources.

## Real code decisions on 20 December 2026

These counts compare findings by rule, file and line, including repeated
findings. A removal is a reference finding with no matching engine finding.
A new stop counts only where the reference had no corresponding finding.

| Grammar | Removed findings | New stops |
| --- | --- | --- |
| Dart | 50 names without a construction, 7 completed futures, 5 sets from loop items | 12 typed or nullable awaits, 2 independent awaits, 10 interpolated clock calls, 5 typed microtasks, 3 scheduler callbacks, 7 arrow and 2 closure regex constructions |
| JavaScript | 144 stateful regexes, 100 bare tags in prose, 7 host names, 7 warnings, 4 empty style assignments, 4 listener maps, 3 changing outer delays, 2 derived URLs, 1 attribute read, 1 property key and 1 selector name | 301 in files with reference syntax errors or partial parses, 14 factory class values, 14 drag events on joined lines, 4 factory disclosure props and 1 loading state |
| TypeScript | 13 type or key positions, 7 host names, 6 event types and 4 listener maps | 0 |
| Python | 23 sets with changing inputs, 1 changing regex pattern, 1 duplicate cache site and 1 numeric threshold | 24 constant regex constructions, 1 annotated choice between a string literal and a bytes literal, 1 literal on every branch and 3 reads of module names assigned once after the function definition |

The annotated Python choice was ruled a true stop on 20 December 2026.
Every path reaching the call binds the name to a literal. The two
patterns can be compiled once outside the function.

The 301 JavaScript additions include 252 regexes, 40 timers, 8 sequential
awaits and 1 URL construction. In Dart the two URL calls with an
interpolated loop item now pass. Four prefixed palette findings were
restored, two for each colour rule. Fixed Boolean lists, multiline strings
in SQL and column checks, code after closed block comments, transparent
colour with modified opacity and the new module extensions added no real
stops in this comparison. The written examples still cover these forms.
