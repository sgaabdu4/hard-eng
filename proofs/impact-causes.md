# Why all 20 changes selected every test

This is the graph before the narrowing trial. Rows follow the same first-parent order and fixed deploy map as the step 1b trial on the real copy. File IDs are the first five hex digits of SHA-256 of the relative path. They let the private input identify each example without publishing its names. Each row lists all active rules. The first file in each large group is shown alongside the count. A single trigger suffices.

| Change | Script triggers | Python trigger and count | Changed non-source and count | No owner and count | Tests with different output / picked |
|---:|---|---|---|---|---:|
| 1 | A G | | b7a74 JSON 26 | bfd0e lock 25 | 362 / 438 |
| 2 | A G | | 35061 YAML 5 | 35061 YAML 5 | 279 / 437 |
| 3 | A B G | | bdcaf JSON 17 | 170ae Markdown 8 | 399 / 437 |
| 4 | A B G M | f8f59 165 | 5dbcc extensionless 69 | 5dbcc extensionless 230 | 0 / 378 |
| 5 | A B G M | | | | 1 / 378 |
| 6 | A B G M | | | | 0 / 378 |
| 7 | A B G M | | | | 0 / 378 |
| 8 | A B G M | | 3dc5d Markdown 3 | 3dc5d Markdown 2 | 104 / 378 |
| 9 | A B G M | | 1d972 Markdown 1 | 1d972 Markdown 1 | 104 / 378 |
| 10 | A B G M | | 3dc5d Markdown 4 | 3dc5d Markdown 2 | 182 / 378 |
| 11 | A B G M | | 3dc5d Markdown 6 | 3dc5d Markdown 3 | 277 / 378 |
| 12 | | f8f59 102 | 282c3 JSON 11 | 282c3 JSON 27 | 0 / 378 |
| 13 | A B G M | | 1d972 Markdown 3 | 1d972 Markdown 2 | 173 / 378 |
| 14 | | f8f59 99 | 794b6 Markdown 4 | 794b6 Markdown 6 | 0 / 378 |
| 15 | | f8f59 99 | 61979 Markdown 13 | 61979 Markdown 28 | 0 / 378 |
| 16 | | 3257d 96 | e50be JSON 24 | e50be JSON 89 | 0 / 378 |
| 17 | A B G M | | 92489 TOML 1 | | 53 / 378 |
| 18 | | 3257d 71 | d2378 Markdown 2 | d2378 Markdown 16 | 0 / 378 |
| 19 | A B G M | | | | 106 / 378 |
| 20 | A B G M | | 6a94d YAML 1 | 6a94d YAML 1 | 1 / 378 |

## Rules, triggers and reach

The original graph parses every file of a changed language on both sides. A parse or resolution failure discards the file's edges and adds an unknown input. One unknown input selects every package and every file. Missing ownership widens independently. Counts below overlap. File occurrences count each path once per change across both sides.

| Rule and file | Changes | Occurrences | What happened and what can reach tests |
|---|---:|---:|---|
| A, parser error in 64219 | 15 | 15 | A test uses `using` as a parameter with a default at lines 214 and 218. Renaming that identifier in memory removes the parse errors. The imports resolve. This is one consumer and the syntax does not connect it to other tests. |
| B, parser error in 1f860 | 13 | 13 | An object property called `abstract` at line 23 is valid TypeScript. The parser rejects it in the browser helper. The property is no evidence of a dependency from every test. |
| G, nonliteral import in 6e052 | 15 | 15 | At line 64 or 66 a helper maps the results of a Bun glob over sibling TSX files to a template import, excluding one entry. It can reach tests importing that helper. It does not establish a dependency of every test on every file. |
| M, no workspace manifest for bare imports | 12 | 84 | Seven unowned scripts load declared dependencies. 95673 resolves an animation library at line 130. 8e423, 3065f and 3f5b6 import a browser library at lines 4, 2 and 2. 96e8e, fa029 and 3f56f require it at lines 8, 24 and 23. Their local manifests declare these libraries. fa029 also computes a manifest path at line 25. No test entry was shown to load these scripts. |
| Python module lookup | 6 | 632 | The resolver requires a matching repository module even for standard library imports. Examples are `argparse` at f8f59 line 1 and `json` at 3257d line 3. No Python test entry was present. No test output changed in these six comparisons. |
| Changed file without a supported source language | 16 | 190 | The graph widens before looking for readers. This includes settings, locks, assets and documents. A setup change can reach every test. The full build does not prove a specific document or asset has no runtime reader. |
| No package owns the changed path | 15 | 445 | Neither manifest tree assigns the path to a package. Some are tools, some are root inputs. Ownership alone says nothing about readers. A root lock or setup can reach every package. |

No comparison changed every test output. The last column measures the whole change. It cannot assign a changed bundle to a particular trigger or prove the absence of an arbitrary runtime read. Changes 5, 6, 7 and 19 had only script triggers. These give a direct trial of the script fixes with no other rule masking them.
