# Possible changes to the syntax checks

The URL and positional selector checks are stricter by design. The other
hot-path tables describe possible changes where Semgrep 1.187.0 and the
embedded rules agree. Count the effect of each proposal on real code
before adopting it.

## Rust comparison

One of 306 variant comparisons adds a true finding. In a match arm,
`let once = OnceLock::new();` followed by
`let r = once.get_or_init(|| Regex::new("x"));` creates a fresh lock
on every visit. Semgrep 1.187.0 misses the constructor on line four
of this variant. The scanner reports it. A shared lock still passes.
The two annotated inputs agree on all 28 findings.

## Dart comparison

The annotated examples agree on all 59 findings. Three embedded
examples differ from Semgrep 1.187.0.

| Side | Check | Count | Example | Verdict |
| --- | --- | ---: | --- | --- |
| Reference only | hot-path-json-column | 1 | `/* 'jsonb' */` | Wrong stop. The quoted text is part of a block comment. |
| Reference only | hot-path-whole-rows | 1 | `/* 'select * from t' */` | Wrong stop. A comment cannot execute a query. |
| Scanner only | hot-path-bool-array | 1 | `List<bool>.filled(n, value)` | True hit. The explicit element type establishes a Boolean list even when the fill value is a variable. |

Both readers also report 16 findings on another rule's examples.
Eight lines in the colour-literal examples contain typed colours, including
`Color.new(0xFFFF0000)`. Eight lines in the typed examples have raw
colours such as `Colors.red`. All 16 are true hits. A raw colour can
violate both checks. The public starter sources produced no hits.
The pinned revision has no production Dart application.

## Scope and recovery review

At `17f491410`, `.hooks/ui_whole.py` lines 243–264 and
`.hooks/ui_raw.py` lines 111–149 and 235–256 check named colours
and lengths with units in ordinary objects. Bare numeric sizes need
style context. The style condition in `60bbdf4e6` protected
`const box = {width: 10}`. It was too broad for the first two groups.
The same applies to nested component options. The issue strings
`"#1024"` and `"#100"` still satisfy the colour check.

The comparison covers every rule file. Inspect the exact edit groups
in `tests/data/rule_differences.tsv` before extending these decisions.
Each group fixes the source, both line lists and parse state. The
following limits explain why the original and current scopes differ.

| Site or condition | Decision |
| --- | --- |
| Imported target | A rebound name or an import local to another function cannot establish the target. Stars include the known targets of the named module. An optional renamed assertion can still run. An unrelated prefix does not establish a palette. Static imports nested inside generated functions are invalid module syntax. |
| UI tags and properties | Markup inside a string and incomplete utility names do not create elements or styles. Repeating a call as a key need not yield the same value. A loading branch reports its expression line even when the hook points to the enclosing line. |
| Drag fields | The generated examples have no manifest. A called drag-library binding is visible locally. Checkbox fields stay excluded even in a constant template. A draggable text input is still a field in JSX parsed from a plain script. |
| Loops and awaits | A property of another receiver is a distinct input. Moving an alias into a block or nested function removes it from the subsequent use. Grouped declarations, mutable aliases, annotations and destructuring can alter which aliases the matchers follow. The scanner follows the recorded syntax cases only. Independent awaits still run in sequence when the second declaration destructures its result. |
| Timers and tests | The clock exemption follows a fake-clock installation through type arguments and grouping. A shadowed delay in an inner block does not replace the outer binding. A timer loaded in a statement block uses the promise overload. The first page request is a page use in the journey hook. Rust test modules stay excluded when nested. |
| File and job selection | The engine reads the TypeScript module extensions even when the reference performance rules produce no findings there. The two workflow checks require a root jobs mapping. |
| Incomplete files | The match must itself be intact. The reference can lose complete subtrees or report in an unread range. Both can recover at different boundaries. A comment is not executable even when a text hook reports it. See `LIMITS.md` for the caller checks still owed. |

### Dart differences waiting for a ruling

The 76 annotated files, 160 embedded files and seven starter files
produced zero additional findings in each class below. Repeated
mutations of one example are separate comparisons in the sweep.
The existing explicit Boolean type exception above remains separate.

| Check | Site | Assessment |
| --- | --- | --- |
| hot-path-sequential-awaits | Typed or nullable declaration | True sequential work. The reference matches the untyped spelling and can start one statement later. |
| hot-path-sequential-awaits | Late local initializer | Invalid input. Dart 3.14.2 `dart analyze sample.dart` returned 3 with two `await_in_late_local_variable_initializer` errors. The syntax rule retains the match. |
| hot-path-regex-in-function | Arrow method, getter or extension | True construction on every call. The reference misses these expression bodies. |
| hot-path-whole-rows and hot-path-json-column | Triple-quoted literal | True query or column. The extra quote delimiters defeat the old string matcher. |
| hot-path-whole-rows and hot-path-json-column | Code following a block comment | True operation after a closed comment. The old filter drops the whole line. |
| hot-path-bool-array | Growable list | True Boolean list. The extra named argument is outside the reference shape. |
| ui-colour-literal and ui-typed-values | Opacity on transparent | The expression creates a colour with explicit opacity. The old hook exempts the transparent prefix regardless of the rest of the expression. Plain transparent stays exempt. |

## Closed exceptions for the generated comparison

The original hook decisions below also apply to the listed sites. A wrapper in this table
means one of the generated syntax changes with the same operands,
receiver, bindings, branch and return value. Check the changed expression
before assigning an exception. A different receiver, condition, scope
or binding needs its own comparison.

| Reference error | Example | Verdict |
| --- | --- | --- |
| Positional locator | `page.getByRole("button").nth(1)` | The hook misses a position that can change when the page order changes. |
| Literal key spelling | `<X key={"a"}/><X key={("a")}/>` | Comparing the source spelling misses identical sibling keys. Parentheses, static templates and erased type annotations preserve the key. |
| Erased TypeScript syntax or grouping on a hook operand | `await page.waitForTimeout<number>(500)`, `const r = (await fetch(url)); if (!r.ok) return` | A text hook can miss a call, value or binding across a type argument, annotation, assertion, `satisfies` or parentheses. Those operators do not alter the value or the operation. This permits only an extra true hit on that operation. |
| Optional execution of a hook call | `page?.waitForTimeout?.(500)` | The receiver can exist. A text hook that misses the optional chain leaves the same fixed wait unchecked. The same reasoning applies to a hook call on the same binding with the same arguments. |
| Literal spelling in a hook | ``page.locator(`li:nth-child(2)`)`` | A template without substitutions has the same value as the quoted string. A hook that loses the literal solely because of the delimiter misses the same fault. |
| Boolean branch or arrow notation in a hook | `loading ? <Spinner/> : <List/>`, `retry(() => { return c.run() })` | Parentheses around a condition and an explicit return in place of an implicit return preserve the branch or result. A hook that loses this operation misses the fault. |
| Qualified lookalikes in text hooks | `const c = new Client(); retry(() => page.c.run())` | A property on a different object does not refer to the imported or local binding. A textual suffix match alone cannot establish that the named client, import or test API is used. |
| Inaccessible local in a hook | `if (ready) { const r = await fetch(url) } if (!r.ok) return` | A block-local declaration cannot provide a value outside its scope. Linking its name to the outer read is a wrong stop. |
| A hook counting the same operation twice | `page.request.post("/")` | Nested matching expressions around one call do not perform two writes. One report per operation is sufficient. Separate operations on a line still count separately when the reference reports both. |

The file-level clock decision below is a plan exception. The other
candidate proposals are outside this list. No Semgrep discrepancy is
waived by the hook exceptions.

## Retained decisions

| Check | Example | Decision |
| --- | --- | --- |
| real-clock-tests | `test("a", () => Date.now()); test("b", () => vi.useFakeTimers())` | The plan exempts the file. The reference limits the exception to the covered test and reports the first read. |
| Theme file names | `ApiTokens.tsx` with two sibling `key="a"` elements or `EditColor.tsx` with `bg-[#abc]` | Both readers treat these names as themes and skip the key or colour-literal check. |
| ui-typed-values | `const ticket = "#1024"` and `const issue = "#100"` | Both readers report these as colours even when the digits label tickets. |
| ui-screen-styling | `<p className="sr-only"/>` | The reference exempts the class when a library stylesheet defines `.sr-only`. The scanner needs that cross-file list before it can apply the exemption. |

## positional-selectors

In a test, `page.getByRole("button").nth(1)` selects by position.
The reference hook misses this call. The syntax rule reports it in
both languages. The 581 production files gave no extra hits. They do
not establish how often the rule would stop a real test suite.

## UI findings from the first comparison

The reference alone reported 33 findings. The first two rows cover
production. Each embedded example below counts once per language.

| Class | Count | Example | Verdict and reason |
| --- | ---: | --- | --- |
| Local selectors | 12 | `<div className="h"/>` | Reference wrong. Each bare class has a local CSS definition and lacks a utility value (four h, two pl, two col and one each of row, size, from and top). |
| Local row class | 1 | `<div className="row-label"/>` | Reference wrong. The locally defined suffix names a role outside the grid row utilities. |
| Bare stems together | 2 | `<Box className="h pl from top row col size"/>` | Reference wrong. Combining incomplete utility names supplies none of the missing values. |
| Transition-like names | 2 | `const x = "my-transition-all transition-all-fast"` | Reference wrong. Neither custom class is a transition utility. |
| Object declarations | 8 | `const style = {padding: 12, color: "red"}` | Reference wrong for screen styling. None of the four declarations passes a style prop, though literal values can fail a different check. |
| Control text | 2 | `const a = "<button>"` | Reference wrong. A quoted tag creates no native control. |
| Disclosure text | 2 | `const s = "<details>"` | Reference wrong. A quoted tag renders no disclosure. |
| Repeated key binding | 2 | `<><X key={n}/><X key={n}/></>` | Engine missed a fault. Adjacent siblings read the same identifier without an intervening change. |
| Unused drag import | 2 | `import {useSortable} from "@dnd-kit/sortable"; const el=<div onPointerMove={e => dragReorder(e.clientX, translate)}/>` | Engine missed a fault. The unused import did not implement any of the drag handling. |

All 30 findings on examples written for another rule are true hits.
The reference reports these locations too.

| Reporting rule and class | Count | Example | Reason |
| --- | ---: | --- | --- |
| Base controls | 6 | `<div draggable={false}><input/></div>` | All three drag examples render native inputs outside the library, including the checkbox. |
| Screen style props | 4 | `<Box style={{width:"14px"}}/>` | Both width and touch action are assigned directly to a style prop. |
| Screen utility strings | 8 | `const a="bg-[rgb(var(--tone))]"` | The two arbitrary colour classes, palette class and spacing class apply utilities even when a token supplies the colour. |
| Screen transition | 2 | `<div className="hover:transition-all"/>` | A hover variant still styles a screen with a utility. |
| Typed colour values | 8 | `const a="bg-[#abc]"` | Two hex classes and two functional colour classes specify raw colours. |
| Typed palette | 2 | `clsx("hover:bg-red-500")` | The helper uses a default palette shade instead of a token. |

## Additional examples from the two fixes

These eight reference-only findings come from new near misses.
They are separate from the original 33.

| Class | Count | Example | Verdict and reason |
| --- | ---: | --- | --- |
| Repeated call | 2 | `<><X key={next()}/><X key={next()}/></>` | Reference wrong. Two evaluations can return different keys. |
| Called drag binding | 6 | `import {useSortable as hook} from "@dnd-kit/sortable"; hook(item)` | Reference wrong for the source rule. All three forms (direct, aliased and required) call the binding, while the reference looks for a package manifest absent from each snippet. |

The drag rule does not establish whether the package is installed or the
handler uses the result. The key rule cannot track intervening mutation.

## hot-path-url-parse-in-loop

Put `for (const [x,y] of pairs) {` on line 1 and `URL.parse(base); }` on
line 102 with only blank lines between them. The generic reference stops
at a span of 100 lines. The embedded rule reports line 102 because the
parse is in the loop body and uses neither binding. Both report the
same call on line 101. The production comparison found no extra hits
in 581 files.

## hot-path-bool-array

| Input | Today | Proposed | Reason |
| --- | --- | --- | --- |
| `Array.from({ length: 4 }, (_, i) => false)` | Pass | Report | The index is unused and every entry is false. |
| `Array.from({ length: n }, x => false)` | Pass | Report | A parameter does not change the constant result. |

## hot-path-whole-rows

| Input | Today | Proposed | Reason |
| --- | --- | --- | --- |
| `"SELECT *\nFROM users"` | Pass | Report | The escape becomes whitespace at runtime. |
| `"SELECT * " + "FROM users WHERE id = $1"` | Pass | Report | The joined strings form a whole-row query. |
| `"select u.id, p.* from u join p on p.id = u.id"` | Pass | Report | A later projection still reads a whole row. |
| `'select "t".* from t'` | Pass | Report | The identifier is quoted. |
| `"select public.t.* from public.t"` | Pass | Report | The table name includes its schema. |
| `"select id from t where exists (select 1) union select * from u"` | Pass | Report | The second query is outside the existence check. |
| `db.user?.findMany()` | Pass | Report | The optional call still requests whole rows when it runs. |
| `db.from("t")?.select("*")` | Pass | Report | Optional chaining does not narrow the projection. |
| `"select count(*) from (select * from t where a > 1) s"` | Report | Pass | The outer query returns a count. |
| `"with x as (select * from t) select id from x"` | Report | Pass | The outer query projects one field. |
| `"select * from (values (1, 2)) as v(a, b)"` | Report | Pass | The values already specify all fields. |
| `"select * from json_populate_recordset(null::t, $1)"` | Report | Pass | The row source builds records from JSON. |

## hot-path-in-process-cache

| Input | Today | Proposed | Reason |
| --- | --- | --- | --- |
| `import type { LRUCache } from "lru-cache"` | Report | Pass | The type import is erased. |
| `import { type Options } from "lru-cache"` | Report | Pass | Check whether compiler settings preserve a module load. |

## hot-path-regex-in-function

| Input | Today | Proposed | Reason |
| --- | --- | --- | --- |
| ``function f() { return new RegExp(`x`) }`` | Pass | Report | The template is constant. |
| `function f() { return new globalThis.RegExp("x") }` | Pass | Report | This calls the global constructor. |
| `function f() { return new RegExp("a" + "b") }` | Pass | Report | The arguments combine into constant text. |
| ``function f() { return new RegExp("x", `i`) }`` | Pass | Report | The flags are constant. |
| `const once = (() => { return /setup/ })()` | Report | Pass | This function runs once at module load. |

## File selection

Each file below contains `Array(5).fill(false)`, checked by `hot-path-bool-array`.

| Input | Today | Proposed | Reason |
| --- | --- | --- | --- |
| `src/BloodTests/panel.ts` | Skip | Report | A production folder can end in `Tests`. |
| `src/two/x.TS` | Skip | Report | Case-sensitive suffix selection skips this file. |
| `src/upper.Mjs` | Skip | Report | The same issue applies to module scripts. |

## Skipped checks

| Rule | Intent | Can the syntax tree express it without line layout? |
| --- | --- | --- |
| hot-path-await-in-loop | Report an await inside a loop unless the loop can stop early, deliberately sleeps or carries a value between iterations. | Yes for the structural cases, including the helper shape. Reproducing the reference's dependence on the preceding loop's closing brace would require layout. |
| comment-markers | Report TODO, FIXME, HACK and XXX inside comments. | Yes for the markers. Reporting once per physical line, including inside a multiline comment, needs positions within the comment text. |
| comment-blocks | Report adjacent comment lines or a multiline block comment in a changed hunk. | No. The same two sibling comments can be adjacent or separated by a blank line. The check needs source positions and hunk boundaries. |
