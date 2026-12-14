# check-quick-timed-1.out

Raw output; ANSI color codes removed.

```text
  9.23 CHECK ./dependencies-locked
  9.37 OUTPUT ./dependencies-locked
  9.37 Resolved 13 packages in 12ms
  9.37 Checked 11 packages in 2ms
  9.37 PASS dependencies-locked (exit 0; elapsed 0.137s; limit 600s per command) @ .
  9.37 CHECK ./secrets-files
  9.37 CHECK ./format
  9.39 CHECK ./lint
  9.39 CHECK ./types
  9.40 CHECK ./shipped-format
  9.40 CHECK ./annotations
  9.41 CHECK ./shipped-focused-tests
  9.64 OUTPUT ./annotations
  9.64 All checks passed!
  9.64 PASS annotations (exit 0; elapsed 0.239s; limit 600s per command) @ .
  9.65 OUTPUT ./lint
  9.65 All checks passed!
  9.65 PASS lint (exit 0; elapsed 0.255s; limit 600s per command) @ .
  9.71 OUTPUT ./shipped-focused-tests
  9.71 Checked 231 files in 108ms. No fixes applied.
  9.71 PASS shipped-focused-tests (exit 0; elapsed 0.304s; limit 600s per command) @ .
  9.74 OUTPUT ./format
  9.74 825 files already formatted
  9.74 PASS format (exit 0; elapsed 0.370s; limit 600s per command) @ .
  9.79 OUTPUT ./shipped-format
  9.79 Checked 236 files in 154ms. No fixes applied.
  9.79 PASS shipped-format (exit 0; elapsed 0.393s; limit 600s per command) @ .
 11.71 OUTPUT ./types
 11.71  INFO 0 diagnostics (3 suppressed)
 11.71 PASS types (exit 0; elapsed 2.326s; limit 600s per command) @ .
 26.03 OUTPUT ./secrets-files
 26.03 2:07PM INF scanned ~28511854 bytes (28.51 MB) in 2.38s
 26.03 2:07PM INF no leaks found
 26.03 PASS secrets-files (exit 0; elapsed 16.658s; limit 600s per command) @ .
```
