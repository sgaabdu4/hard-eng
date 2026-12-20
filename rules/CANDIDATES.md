# Possible changes to the syntax checks

The URL and positional selector checks are stricter by design. The other
hot-path tables describe possible changes where Semgrep 1.187.0 and the
embedded rules agree. Count the effect of each proposal on real code
before adopting it.

## positional-selectors

In a test, `page.getByRole("button").nth(1)` selects by position.
The reference hook misses this call. The syntax rule reports it in
both languages. The 581 production files gave no extra hits. They do
not establish how often the rule would stop a real test suite.

## UI differences

The syntax checks ignore a quoted `"<button>"` or `"<details>"` outside
markup and skip sibling keys computed from a variable. The text checks
flag all three. A drag-library import exempts manual drag setup even
without a package manifest. The reference checks the dependency list.
Conversely, a dependency without an import does not exempt the file.
Neither change added a finding in 581 production files.

The screen rule excludes bare stems such as `pl`, `h`, `row` and `from`
that lack a utility value. It also distinguishes a style prop from a
variable named `style`. The reference reported 13 additional class
names on 581 production inputs.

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
