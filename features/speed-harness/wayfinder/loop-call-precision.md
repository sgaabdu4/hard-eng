# Loop-call and nested-read precision

Type: research
Status: answered
Assignee: research builder
Blocked by: none

## Question

On real code, how many hits of a draft rule for parallel N+1 (Prisma, Drizzle), per-record Appwrite and Supabase calls, and Supabase nested `child(*)` reads are true, checked against counted queries? A rule ships only if its precision is high enough to block without a false fail; otherwise slice 10's count metric carries these cases.

## Answer (14 Dec 2026)

**Method.**
- The scan covered the default-branch tree of every installed repository on this Mac: 26 trees. Local clones that share one tree count once.
- Each tree was a `git archive` copy. Nothing ran in the copies except Semgrep 1.187.0 from the uv cache, with `--offline`, `--metrics=off` and `--disable-version-check`.
- These paths were excluded: tests, generated Dart, `node_modules`, `.hooks` and `.agents`. A hit repeated in byte-identical files counts once.
- Before the scan, the JS/TS, Dart, Prisma, Drizzle, Python HTTP and Python ORM rules were proved on one matching and one non-matching sample outside the copies. The nested-read rule had only a matching sample. The three Python Appwrite rules had no sample.
- Recall was not measured. The rules need the loop variable in the call arguments, so they miss a per-item call inside a named per-item function.
- Hits were judged by reading the code, not by counted queries, because nothing ran. Four reviewer agents did the reading, with one written test. They traced callers and read the SDK version that each copy pins. I did not re-read their verdicts. Two reviewers treated lists capped at two run-time values in different ways, so I applied one test to both: such a list counts as false. The 13 Prisma hits were judged by me from each matched line.
- A hit is true when the loop makes one query or request per item, and one batched call in the same SDK at the pinned version could serve all items.
- Scan errors: 4 files parsed only in part. One of them holds SDK calls and counts as not fully scanned.

**Use in the copies.**
- No copy uses Prisma, Drizzle, SQLAlchemy or Django.
- No copy holds a nested `child(*)` read. A multi-line search across all copies found none.
- Supabase appears in 1 repository. Appwrite TablesDB appears in most, in TypeScript, Dart and Python.
- Most per-item calls sit in the callbacks of the bounded-concurrency and in-order helpers, or in `map`. They are seldom in raw `for` loops, which the existing `await-in-loop-*` rules already block.

| Rule | Hits | True | False | Unsure | Verdict |
|---|---|---|---|---|---|
| Appwrite read by ID in a loop, Dart | 29 | 13 | 16 | 0 | decline |
| Appwrite read by ID in a loop, JS/TS | 3 | 2 | 1 | 0 | decline (reviewer-judged, not re-read) |
| Appwrite list per item, Dart | 17 | 1 | 15 | 1 | decline |
| Appwrite list per item, JS/TS | 2 | 1 | 1 | 0 | decline (reviewer-judged, not re-read) |
| Appwrite write per item, Dart | 40 | 17 | 21 | 2 | decline |
| Appwrite write per item, JS/TS | 25 | 9 | 16 | 0 | decline |
| Appwrite write per item, Python | 1 | 1 | 0 | 0 | not shipped: 1 hit is too few; reviewer-judged, and the reviewer could not open that SDK version's source |
| Appwrite read or list per item, Python | 0 | 0 | 0 | 0 | not measured |
| Supabase query per item, JS/TS | 2 | 0 | 2 | 0 | decline |
| Prisma query per item, JS/TS | 13 | 0 | 13 | 0 | decline |
| Drizzle query per item, JS/TS | 0 | 0 | 0 | 0 | not measured |
| Python HTTP call per item | 0 | 0 | 0 | 0 | not measured: HTTP clients appear in 4 repositories, but the rule sees only module-level `requests` and `httpx` calls |
| Python ORM call per item | 3 | 0 | 3 | 0 | decline |
| Supabase nested `child(*)` read | 0 | 0 | 0 | 0 | not measured |
| **Total** | **135** | **44** | **88** | **3** | |

**Causes of the false hits.** Each cause is counted once per hit, and some hits have more than one.
- The list is fixed or capped at 1 to 3 items, such as a pair or two named values.
- The items go to different tables.
- The list already holds chunks, and each pass makes one batched call.
- Each item is read, then written only if a check passes. Or an outside call per item decides the value.
- Each row gets different data, and the pinned SDK has no batch write that leaves the other columns as they are.
- The write changes only permissions, and the batch update takes no permissions argument.
- The browser or client SDK at the pinned version has no batch writes.
- One transaction per item keeps each failure apart, and a batch would let one failure undo all items.
- A poll loop, or a fallback that runs only after the server refuses a batch call.
- The rule matched something that is not that SDK:
  - Prisma: set and map deletes, permission builders, text helpers, and one per-item call on a project's own database wrapper;
  - Supabase: a hand-written REST helper that calls stored procedures;
  - Python ORM: an HTTP test client.

**Unsure.**
- 1 batch create: it is not known whether one duplicate fails the whole batch, while the loop skips each duplicate.
- 1 staged delete in a transaction.
- 1 list per value with a per-item row cap.

**Things a reader should know.**
- Hits with only two or three distinct values count as false. An update per value would cut them to two or three calls, but not to one.
- Four true reads inside a transaction depend on how a list call shows earlier writes in the same transaction.

**Conclusion for slice 10.** No measured rule can block without false fails. The Appwrite rules are right on 44 of their 117 hits. Most false hits come from loops that are small by design, rows that need different data, and per-item checks. A static rule cannot see any of these. So the plan's choice stands: slice 10's query and request count metric carries these cases. The one Python hit is too few to ship a blocking rule on. The rules with no hits (Drizzle, Python HTTP, Python read and list, and nested `child(*)`) stay unshipped until they meet real use.

Draft rules: this generator prints the exact rule file that was run.

```python
import sys

JS_LOOPS = """      - pattern-either:
          - pattern-inside: |
              for (const $I of $XS) { ... }
          - pattern-inside: |
              for (let $I of $XS) { ... }
          - patterns:
              - pattern-either:
                  - pattern-inside: $XS.$ITER(($I, ...) => $BODY, ...)
                  - pattern-inside: $XS.$ITER(async ($I, ...) => $BODY, ...)
                  - pattern-inside: $XS.$ITER(($I, ...) => { ... }, ...)
                  - pattern-inside: $XS.$ITER(async ($I, ...) => { ... }, ...)
                  - pattern-inside: $XS.$ITER(function ($I, ...) { ... }, ...)
              - metavariable-regex:
                  metavariable: $ITER
                  regex: ^(map|forEach|flatMap)$
          - patterns:
              - pattern-either:
                  - pattern-inside: $HELPER($XS, ($I) => $BODY, ...)
                  - pattern-inside: $HELPER($XS, ($I) => { ... }, ...)
                  - pattern-inside: $HELPER($XS, ($I, ...) => $BODY, ...)
                  - pattern-inside: $HELPER($XS, ($I, ...) => { ... }, ...)
                  - pattern-inside: $HELPER($XS, async ($I) => $BODY, ...)
                  - pattern-inside: $HELPER($XS, async ($I) => { ... }, ...)
                  - pattern-inside: $HELPER($XS, async ($I, ...) => $BODY, ...)
                  - pattern-inside: $HELPER($XS, async ($I, ...) => { ... }, ...)
                  - pattern-inside: $HELPER($XS, $W, ($I) => $BODY, ...)
                  - pattern-inside: $HELPER($XS, $W, ($I) => { ... }, ...)
                  - pattern-inside: $HELPER($XS, $W, ($I, ...) => $BODY, ...)
                  - pattern-inside: $HELPER($XS, $W, ($I, ...) => { ... }, ...)
                  - pattern-inside: $HELPER($XS, $W, async ($I) => $BODY, ...)
                  - pattern-inside: $HELPER($XS, $W, async ($I) => { ... }, ...)
                  - pattern-inside: $HELPER($XS, $W, async ($I, ...) => $BODY, ...)
                  - pattern-inside: $HELPER($XS, $W, async ($I, ...) => { ... }, ...)
              - metavariable-regex:
                  metavariable: $HELPER
                  regex: ^(inOrder|mapWithConcurrency|mapLimit|pMap)$
"""

DART_LOOPS = """      - pattern-either:
          - pattern-inside: |
              for (final $I in $XS) { ... }
          - pattern-inside: |
              for (var $I in $XS) { ... }
          - patterns:
              - pattern-either:
                  - pattern-inside: $XS.$ITER(($I) => $BODY)
                  - pattern-inside: $XS.$ITER(($I) async => $BODY)
                  - pattern-inside: $XS.$ITER(($I) { ... })
                  - pattern-inside: $XS.$ITER(($I) async { ... })
              - metavariable-regex:
                  metavariable: $ITER
                  regex: ^(map|forEach|expand)$
          - patterns:
              - pattern-either:
                  - pattern-inside: $HELPER($XS, ($I) async { ... }, ...)
                  - pattern-inside: $HELPER($XS, ($I) async => $BODY, ...)
                  - pattern-inside: $HELPER($XS, ($I) => $BODY, ...)
                  - pattern-inside: $HELPER($XS, $W, ($I) async { ... }, ...)
                  - pattern-inside: $HELPER($XS, $W, ($I) async => $BODY, ...)
                  - pattern-inside: $HELPER($XS, $W, ($I) => $BODY, ...)
              - metavariable-regex:
                  metavariable: $HELPER
                  regex: ^(inOrder|mapWithConcurrency)$
"""

PY_LOOPS = """      - pattern-either:
          - pattern-inside: |
              for $I in $XS:
                ...
          - pattern-inside: "[$E for $I in $XS]"
          - pattern-inside: "[$E for $I in $XS if $C]"
          - pattern-inside: "($E for $I in $XS)"
          - pattern-inside: "{$K: $E for $I in $XS}"
"""

CLASSES = {
    "read-by-id": "getRow|getDocument",
    "list-per-item": "listRows|listDocuments",
    "write-per-item": "createRow|updateRow|upsertRow|deleteRow|incrementRowColumn|decrementRowColumn|createDocument|updateDocument|upsertDocument|deleteDocument",
}


def rule(rid, langs, msg, loops, body):
    return f"""  - id: {rid}
    languages: [{langs}]
    severity: WARNING
    message: {msg}
    patterns:
{loops}{body}"""


def call(method_regex, lang):
    named = {"dart": "          - pattern: '$DB.$METHOD(..., $NAME: <... $I ...>, ...)'\n",
             "py": "          - pattern: $DB.$METHOD(..., $NAME=<... $I ...>, ...)\n"}.get(lang, "")
    return f"""      - pattern-either:
          - pattern: $DB.$METHOD(..., <... $I ...>, ...)
{named}      - metavariable-regex:
          metavariable: $METHOD
          regex: ^({method_regex})$
"""


out = ["rules:"]
for cls, rx in CLASSES.items():
    out.append(rule(f"loop-call-appwrite-{cls}-js", "typescript, javascript",
                    f"One Appwrite call per item ({cls}); one batched call may serve all items", JS_LOOPS, call(rx, "js")))
    out.append(rule(f"loop-call-appwrite-{cls}-dart", "dart",
                    f"One Appwrite call per item ({cls}); one batched call may serve all items", DART_LOOPS, call(rx, "dart")))
    out.append(rule(f"loop-call-appwrite-{cls}-python", "python",
                    f"One Appwrite call per item ({cls}); one batched call may serve all items", PY_LOOPS,
                    call({"read-by-id": "get_row|get_document", "list-per-item": "list_rows|list_documents",
                          "write-per-item": "create_row|update_row|upsert_row|delete_row|create_document|update_document|delete_document"}[cls], "py")))
out.append(rule("loop-call-supabase-js", "typescript, javascript",
                "One Supabase query per item; one query with in(), an array insert or upsert may serve all items", JS_LOOPS,
                """      - pattern-either:
          - pattern: $SB.from($T). ... .$F(..., <... $I ...>, ...)
          - pattern: $SB.from($T).$F(..., <... $I ...>, ...)
          - pattern: $SB.rpc($FN, <... $I ...>, ...)
      - metavariable-regex:
          metavariable: $SB
          regex: ^[\\w$.]+$
"""))
out.append(rule("loop-call-prisma-js", "typescript, javascript",
                "One Prisma query per item; one query with in or a relation include may serve all items", JS_LOOPS,
                """      - pattern: $P.$MODEL.$F(..., <... $I ...>, ...)
      - metavariable-regex:
          metavariable: $F
          regex: ^(findMany|findFirst|findFirstOrThrow|findUnique|findUniqueOrThrow|count|aggregate|create|update|upsert|delete)$
"""))
out.append(rule("loop-call-drizzle-js", "typescript, javascript",
                "One Drizzle query per item; one query with inArray may serve all items", JS_LOOPS,
                """      - pattern-either:
          - pattern: $DB.select(...). ... .where(<... $I ...>)
          - pattern: $DB.update($T). ... .where(<... $I ...>)
          - pattern: $DB.delete($T).where(<... $I ...>)
          - pattern: $DB.insert($T).values(<... $I ...>)
          - pattern: $DB.query.$T.$F(..., <... $I ...>, ...)
"""))
out.append(rule("loop-call-http-python", "python",
                "One HTTP request per item; one batched request may serve all items", PY_LOOPS,
                """      - pattern-either:
          - pattern: requests.$M(..., <... $I ...>, ...)
          - pattern: httpx.$M(..., <... $I ...>, ...)
          - pattern: urllib.request.urlopen(..., <... $I ...>, ...)
      - metavariable-regex:
          metavariable: $M
          regex: ^(get|post|put|patch|delete|request)$
"""))
out.append(rule("loop-call-orm-python", "python",
                "One ORM query per item; one query with IN or a join may serve all items", PY_LOOPS,
                """      - pattern-either:
          - pattern: $S.query(...). ... .filter(..., <... $I ...>, ...)
          - pattern: $S.execute(..., <... $I ...>, ...)
          - pattern: $MODEL.objects.$F(..., <... $I ...>, ...)
          - pattern: $MODEL.objects.$F(..., $KW=<... $I ...>, ...)
          - pattern: $S.query(...). ... .filter_by(..., $KW=<... $I ...>, ...)
"""))
out.append("""  - id: nested-whole-row-supabase-js
    languages: [typescript, javascript]
    severity: WARNING
    message: A nested Supabase read takes every column of the child table; name the columns this code reads
    patterns:
      - pattern: $SB.from($T).select("$COLS", ...)
      - metavariable-regex:
          metavariable: $COLS
          regex: (?s).*?\\b\\w+(?:![\\w]+)?(?::\\w+)?\\s*\\(\\s*\\*\\s*[,)]
""")
sys.stdout.write("\n".join(out))
```
