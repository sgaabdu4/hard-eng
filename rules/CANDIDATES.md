# Possible changes to the syntax checks

The URL rule below is stricter by design. For the other cases, Semgrep
1.187.0 and the embedded rules agree. Count the effect of each proposal
on real code before adopting it.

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
