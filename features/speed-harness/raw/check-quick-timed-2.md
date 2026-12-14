# check-quick-timed-2.out

Raw output; ANSI color codes removed.

```text
  6.06 CHECK ./secrets-files
  6.07 CHECK ./lint
  6.08 CHECK ./format
  6.08 CHECK ./annotations
  6.08 CHECK ./types
  6.09 CHECK ./shipped-format
  6.09 CHECK ./shipped-focused-tests
  6.22 OUTPUT ./annotations
  6.22 All checks passed!
  6.22 PASS annotations (exit 0; elapsed 0.142s; limit 600s per command) @ .
  6.24 OUTPUT ./format
  6.24 825 files already formatted
  6.24 PASS format (exit 0; elapsed 0.170s; limit 600s per command) @ .
  6.36 OUTPUT ./shipped-focused-tests
  6.36 Checked 231 files in 99ms. No fixes applied.
  6.36 PASS shipped-focused-tests (exit 0; elapsed 0.267s; limit 600s per command) @ .
  6.38 OUTPUT ./shipped-format
  6.38 Checked 236 files in 143ms. No fixes applied.
  6.38 PASS shipped-format (exit 0; elapsed 0.296s; limit 600s per command) @ .
  6.40 OUTPUT ./lint
  6.40 All checks passed!
  6.40 PASS lint (exit 0; elapsed 0.324s; limit 600s per command) @ .
  8.35 OUTPUT ./types
  8.35  INFO 0 diagnostics (3 suppressed)
  8.35 PASS types (exit 0; elapsed 2.267s; limit 600s per command) @ .
 23.86 OUTPUT ./secrets-files
 23.86 2:08PM INF scanned ~28511854 bytes (28.51 MB) in 2.65s
 23.86 2:08PM INF no leaks found
 23.86 PASS secrets-files (exit 0; elapsed 17.794s; limit 600s per command) @ .
```
