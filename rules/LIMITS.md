# Partial parses

Call `into_parts()` to get findings and one partial record per affected
path. Each unread range has zero-based half-open byte offsets. The
printed lines and byte columns start at one and include both ends.
A missing token can have an empty span at its insertion point. Damage
inside a call can make the whole call unread. Recovery keeps complete
subtrees separate where the parser preserves their boundaries.
YAML recovery can leave later lines outside the parsed
tree. Its last range extends through the end of the file. The range
filter drops a match when it shares a byte with an unread range or
needs an import whose statement shares a byte with one. Matches that
touch only the boundary can report, even on the same line.

The class "finding needs an import inside an unread range" covers
95 missing findings in 85 cases with 31 distinct texts. Another three
cases belong to "finding needs a name inside an unread range". The
options object is intact but the declaration linking it to a call
is unread. The reader cannot recover that name. The job `own-rules`
of `check` prints one line for each partial file and keeps every range
in its evidence. It blocks an added line in an unread range of a Dart
or YAML file. The table in `limits.md` gives the reason.

A whole subtree can still match under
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

## Reference checks on pushes

On a push event the base is the branch tip before the push. A forged
answer that an earlier push put on the branch is then part of the base.
A second push soon after the first can cancel the run that would have
failed. A forged answer pushed directly to the target branch is in the
base of every later pull request. The pull request check catches a
forged answer introduced by that pull request. It serves as the gate
only when a host rule requires every change to the target branch to
go through a pull request. A push run alone does not prove the
reference answers.

## Single-file limits

- The Python `real-clock-tests` rule does not read `conftest.py`. A fake clock that a fixture there installs for a test is not seen.
- `ui-loading-text` and `ui-loading-states` can both name one loading text where the second rule reads the file.
The Python import resolver joins branches without evaluating conditions.
It does not follow exports. A package
prefix on a Dart palette can therefore report a different class of the
same name. A growable Boolean list needs a repair that preserves growth
before it can be reported. A fixed list with explicit `growable: false`
counts. Sequential awaits are paired in source order. The reader does
not validate whether a declaration such as a late local await is legal.

| Work owed at integration | Test |
| --- | --- |
| Growable Boolean list | Needs a message with a repair that fits before it can stop. No real sites changed. |
| Grammar pin freshness | At each language update, check the partial cases against its compiler and update the pinned reader for accepted syntax. |

Semgrep 1.187.0 also reports partial parses for `interface Box<in T>`,
`interface Box<in out T>` and `import source x from "./a.wasm"`.
Both scanners report a boolean array on the next line. Grammars can
recover different spans for other invalid input.

## Following names

A delay, move event or regex pattern can use a name only if its variable
has one write. Count a local variable in its function, every other
variable in the file, including any writes from nested functions. Only
a plain declaration or assignment of an accepted value or another such
name qualifies. Order, branches and exits have no effect. Even a later
update or an unused setter can prevent a finding. This excluded 175 of
5,325 reference timer findings, 96 of 3,042 regex findings and 8 of 4,035
drag findings in the written comparison. Across 48,004 real files the
change lost no reference finding and removed two engine-only regex hits.

JavaScript `var` belongs to the function. Block bindings stay in their
block. An unresolved scope prevents following the name. So does a
parameter, update, deletion, import, loop target or pattern binding of
the same variable. A wildcard import does not bind each other name.
A Python string can join known parts. A JavaScript numeric initializer
cannot be arithmetic or a cast through `unknown`. Direct call arguments
can fold arithmetic. Following stops at depth 64 for web values, 12 for
Python patterns and 8 for Dart patterns.

The ruling of 20 December 2026 covers “Dart, a local function or a
class method hides an outer string of the same name.” The reference
follows the outer string on line 2. The engine stops at the declaration
in the block or class and reports only the outer use on line 3.
Passing the function to `RegExp` on line 2 does not compile.

These Dart cases still hide the outer string. Each input starts with
`const p = 'a';` on line 1. The first nine end with
`void f() { RegExp(p); }` on line 3. The last ends on line 2.

| Dart form | Line 2 | Reported lines | Missed line |
| --- | --- | --- | --- |
| Super parameter | `class B { B(String p); } class C extends B { C(super.p); }` | `[]` | 3 |
| Top-level setter | `set p(String v) {}` | `[]` | 3 |
| Method without a body | `abstract class C { void m(String p); }` | `[]` | 3 |
| Extension type | `extension type E(String p) {}` | `[]` | 3 |
| Parameter default | `void g({String s = p}) {}` | `[]` | 3 |
| Enum value | `enum E { p; }` | `[]` | 3 |
| Enum static constant | `enum E { a; static const p = 'b'; }` | `[]` | 3 |
| Enum field | `enum E { a; final String p = 'b'; void g() { RegExp(p); } }` | `[]` | 3 |
| Setter with a function-typed parameter | `set q(String Function(String p) f) {}` | `[]` | 3 |
| Collection guard reading the outer name | `void g(Object x) { print([if (x case String q when RegExp(p).hasMatch(q)) 1]); }` | `[]` | 2 |

The lists below apply to identifiers inside recognised syntax only.
Each grammar includes the shared row. An occurrence outside the listed
positions and plain writes counts as a write of an unknown value.
An unrecognised enclosing form does this to every identifier inside it.
The grammar can represent a non-variable name as its own token kind.

| Grammar | Reads | Names that do not denote variables at this position |
| --- | --- | --- |
| Shared | Declaration values, assignment right sides, operands, conditions, calls and arguments, receivers, indices, grouping, collection values (subject to the Dart exceptions below), expression statements, returns, interpolation and awaited expressions | Member names after a dot, labels, type names and import sources |
| JavaScript and JSX | Initializers and increments in loop headers, iteration sources, constructor calls, arrow bodies, sequences, ternaries, spread, computed keys in subscripts, shorthand properties, export values and JSX expressions | Uncomputed property keys, binding keys in pairs, import names before an alias and export aliases |
| TypeScript and TSX | Web reads, including `export { d }`, `export default d`, `export { d as e }` and `export = d`, plus the value in an assertion, `satisfies` or non-null expression, unless used as a target | Web names, type annotations and the namespace name in `export as namespace d` |
| Python | Iteration sources, comprehension and generator results and filters, slice bounds, defaults, keyword values, conditional expressions, dictionary keys and values, adjacent strings and raised expressions | Keyword names, dotted import components and scope directives |
| Dart | Iteration sources, expression bodies, named argument values, conditional expressions, thrown expressions and string substitutions. Plain list and map values are reads. A set entry, a map key, a null-aware element, a spread in a set or map literal and every part of an `if` or `for` element (including the condition, `else` branch and iteration source) count as writes. | Named argument labels and signature names |

In JavaScript, JSX, TypeScript and TSX, `export { d } from "./x"` and
`export { d as e } from "./x"` take `d` from another module. Neither
form writes the local `d`. The alias in `export { e as d }` also leaves
it alone. If the only write is `let d = 0`, the engine reports
`setTimeout(run, d)` even when the reference does not. The ruling of
20 December 2026 allows this engine-only finding because the local
delay has one literal value.

One export alias is an exception to the table. The engine counts the
`d` in `export * as d from "./x"` as a write of the local `d`, so with
`let d = 0` it reports nothing at `setTimeout(run, d)`.

In TypeScript and TSX, `export = d` reads the local value.
The name in `export as namespace d` belongs to a separate namespace.
Neither writes the local `d`. The `=` and `namespace` tokens distinguish
these forms even though the identifier has no field name.
The reviewer found `export =` in 48 of 48,004 real files. None used
the exported name as a delay.

Repeated Python imports still need one matching path. An import or a
write of its name in a switch, a `finally` block or a loop with an
`else` excludes it everywhere in the file, including writes in the
loop body or its `else`. In the written comparison this removes three
property-test findings. It removes none on the real files.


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
| Python | 23 sets with changing inputs, 1 changing regex pattern, 1 duplicate cache site and 1 numeric threshold | 24 constant regex constructions and 3 reads of module names assigned once after the function definition |

The count rule no longer reports two Python patterns with more than one
write. One chooses between strings and bytes. The other assigns literals
in several branches.

The 301 JavaScript additions include 252 regexes, 40 timers, 8 sequential
awaits and 1 URL construction. In Dart the two URL calls with an
interpolated loop item now pass. Four prefixed palette findings were
restored, two for each colour rule. Fixed Boolean lists, multiline strings
in SQL and column checks, code after closed block comments, transparent
colour with modified opacity and the new module extensions added no real
stops in this comparison. The written examples still cover these forms.
