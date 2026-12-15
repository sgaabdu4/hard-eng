# check-quick-fail.out

Raw output; ANSI color codes removed. The Python path is shown as `<python>`; the byte counts in the baseline are from the output before that change.

```text
Secret history scan covers commits since 4fd4182.
Checking every package: .hooks/zz_baseline_fault.py changes how every package is checked.
Size: big, because it adds, deletes or renames the file .hooks/zz_baseline_fault.py; a plan is needed.
CHECK ./dependencies-locked
OUTPUT ./dependencies-locked
Using CPython 3.15.3 interpreter at: <python>
Creating virtual environment at: .venv
Resolved 13 packages in 24ms
Installed 11 packages in 58ms
 + coverage==7.16.2
 + execnet==2.1.2
 + iniconfig==2.3.0
 + packaging==26.3
 + pluggy==1.6.0
 + pygments==2.21.0
 + pytest==9.2.0
 + pytest-cov==7.1.0
 + pytest-xdist==3.9.0
 + pyyaml==6.0.4
 + types-pyyaml==6.0.12.20261206
PASS dependencies-locked (exit 0; elapsed 0.185s; limit 600s per command) @ .
CHECK ./format
CHECK ./lint
CHECK ./annotations
CHECK ./secrets-files
CHECK ./shipped-format
CHECK ./shipped-focused-tests
CHECK ./types
OUTPUT ./shipped-focused-tests
Checked 231 files in 177ms. No fixes applied.
PASS shipped-focused-tests (exit 0; elapsed 0.334s; limit 600s per command) @ .
OUTPUT ./annotations
ANN201 Missing return type annotation for public function `f`
 --> .hooks/zz_baseline_fault.py:4:5
  |
4 | def f(x):
  |     ^
5 |     unused = 1
6 |     return x == None
  |
help: Add return type annotation

ANN001 Missing type annotation for function parameter `x`
 --> .hooks/zz_baseline_fault.py:4:7
  |
4 | def f(x):
  |       ^
5 |     unused = 1
6 |     return x == None
  |

Found 2 errors.
FAIL annotations (exit 1; elapsed 0.365s; limit 600s per command) @ .
Rerun: python3 .hooks/hard-eng.py check --gate ./annotations --base origin/develop
OUTPUT ./shipped-format
Checked 236 files in 228ms. No fixes applied.
PASS shipped-format (exit 0; elapsed 0.395s; limit 600s per command) @ .
OUTPUT ./format
824 files already formatted
PASS format (exit 0; elapsed 0.495s; limit 600s per command) @ .
OUTPUT ./lint
F401 [*] `os` imported but unused
 --> .hooks/zz_baseline_fault.py:1:8
  |
1 | import os
  |        ^^
help: Remove unused import: `os`
  |
  - import os
1 |
  |

F841 Local variable `unused` is assigned to but never used
 --> .hooks/zz_baseline_fault.py:5:5
  |
4 | def f(x):
5 |     unused = 1
  |     ^^^^^^
6 |     return x == None
  |
help: Remove assignment to unused variable `unused`
  |
4 | def f(x):
  -     unused = 1
5 |     return x == None
  |
note: This is an unsafe fix and may change runtime behavior

Found 2 errors.
[*] 1 fixable with `--fix` (1 unsafe fix available with `--fix --unsafe-fixes`).
FAIL lint (exit 1; elapsed 0.517s; limit 600s per command) @ .
Rerun: python3 .hooks/hard-eng.py check --gate ./lint --base origin/develop
OUTPUT ./types
ERROR `f` is missing an annotation for parameter `x` [implicit-any-parameter]
 --> .hooks/zz_baseline_fault.py:4:7
  |
4 | def f(x):
  |       ^
 INFO 1 diagnostic (3 suppressed)
FAIL types (exit 1; elapsed 3.870s; limit 600s per command) @ .
Rerun: python3 .hooks/hard-eng.py check --gate ./types --base origin/develop
OUTPUT ./secrets-files
1:56PM INF scanned ~28468625 bytes (28.47 MB) in 2.84s
1:56PM INF no leaks found
PASS secrets-files (exit 0; elapsed 20.335s; limit 600s per command) @ .
Hard Eng: repository changes need an applicable PLAN.md; use the HE Plan template
Hard Eng: verification failed in ./annotations, ./lint, ./types; the next stage is blocked.
```
