# Step 1b evidence for package selection and stored reports

The evidence covers Linux. Each row distinguishes the production job from an isolated reader or graph trial. The history used the real copy and a fixed deployment map.

| Acceptance sentence | State | Evidence or gap |
|---|---|---|
| File graph, machine store, booking table and report reader work together | Not proven | The file graph is for inspection. It keeps the package selection and can add packages. No stored job is narrowed by the file graph. |
| The machine store shares passing results | Proven | The round 6 repair run of `cargo test --locked --test store second_worktree` passed all four cases. Five TypeScript jobs restored reports. In the pure Dart trial the first worktree stored a pass and the second hit twice. |
| The booking table admits work and recovers leases | Proven | In the two-worktree Linux sweep with a 1,536 MiB ceiling, 15 of 19 arrivals waited. The trial killed five parents. No process was killed for memory and no lease remained. Lint and format each reused their own peak across three file lists in two projects. The observer caught a short reservation and a missing lease removal. |
| A no-change run starts no tool and ends under 0.1 s | Not proven | The [parallel directory trial](#parallel-directory-trial) met the time target on all 20 hits in the standard 50,000-file fixture. No job tool started. Git still ran 19 times per trace. The earlier [repeat under heavier load](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.1/README.md#warm-verification-on-linux) missed the target. The new build has no repeat at that load. |
| Two worktrees of one tree share each stored job result | Proven | Five TypeScript jobs and the pure Dart control hit across worktrees. The generated Flutter app also hit in a linked worktree using the same external packages. |
| A job kind excluded from storage stays uncached | Proven | The switch-off scan ran on a warm store. Four invalid analyzer reports each ran twice without a hit. |
| A shared package test hit supplies its coverage file to changed-line cover | Proven | For both covered and uncovered edits the restored LCOV bytes and the coverage verdict matched the forced run. |
| The app analyzer hit supplies its report to the merge decision | Proven | For pure Dart and Flutter the restored bytes matched a fresh CI run. With the CI record and a local artifact server the decision accepted either report and refused missing, truncated and diagnostic reports. |
| Flutter reuse with active analyzer plugins | Not proven | The analyzer resolves a separate package outside the key. Storage stays off when the app enables plugins. |
| Analyzer reuse for nested packages | Not proven | Storage stays off for a nested manifest or package list inside the app or an external root. A sibling package in the same repository stored and hit. After an edit it missed and reported the same undefined function as a fresh run. |
| Both named jobs are stored and the reader passes its row | Not proven | Test and Flutter analyzer reports were stored and restored. The four-format production claim still lacks a SARIF consumer. |
| Whole valid SARIF, JUnit, LCOV and JSON reports are read | Not proven | Intact controls pass through all four readers. SARIF has no production consumer. |
| Missing, malformed and partial reports fail even at exit zero for all four formats | Not proven | The production readers rejected 186 JUnit, 105 LCOV and 118 JSON inputs. The public SARIF reader rejected 140. No production job consumes SARIF. |
| A skipped needed JUnit test fails | Proven | Each start passes its own discovered test files. The reader rejects an absent or wholly skipped file. A skip alongside a run is a finding with file, line and case name. |
| A lone CR widens coverage to every line of that source | Proven | The coverage tests check the last executable line after two separators, missing data and a covered control. Ordinary CRLF keeps the narrow rule. |
| On 20 past changes every known affected package, test and deploy unit is picked | Not proven | All 20 picks widened to every test. Zero missing bundles cannot demonstrate that a narrow selection would be complete. |
| The known set comes from a full build, changed outputs and planted failures | Not proven | The build comparison covers 20 changes. Five also have observed reads and planted failures. The other 15 lack that evidence. |
| Extra work is counted separately | Not proven | The 20-change comparison counts unchanged bundles. The five traced rows below count selected tests outside the observed set. |
| A resolved pick excludes a known unrelated package | Not proven | Generated import chains exclude a neighbor. The 20 historical picks excluded nothing and package tests alone cannot prove this file-level claim. |
| An unresolved pick includes the whole relevant set | Not proven | Widening covers syntax errors, computed names, non-source edits, manifests, missing targets, missing declarations and sources with no importer. All four preload, worker and direct-read controls picked the failing test. Undeclared runtime reads can still be invisible. |
| Removing the last import catches the unchanged file | Proven | `file_impact_follows_imports_and_widens_unresolved_edges` restores the target, removes its only import from the relay and checks the exact file and unit sets in TypeScript, TSX, Python and Dart. |

## Warm runs on Linux

Run 26 used `python3 26-workers.py parallel 2 4 8` to time `hard-eng verify --base HEAD --records <folder>` from release build `909849b34`. The [repeat trial](https://github.com/sgaabdu4/hard-eng/blob/hard-eng-0.1.1/README.md#warm-verification-on-linux) lists the build for each configuration.

Each size had 20 warm runs with an aged digest index. Load is the one-minute average on eight CPUs at the start of the first warm run. The walk still visits the installed tree and compares file metadata before reusing a digest. The measurements give no cutoff between the sampled sizes.

| Workers | Installed files | Median ms | Worst ms | Above 100 ms | Median walk ms | Load |
|---:|---:|---:|---:|---:|---:|---:|
| 2 | 5,000 | 20.672 | 26.001 | 0 | 9.422 | 10.99 |
| 2 | 50,000 | 101.834 | 143.351 | 15 | 87.221 | 10.35 |
| 2 | 200,000 | 355.920 | 480.309 | 20 | 325.490 | 9.60 |
| 4 | 5,000 | 18.535 | 27.847 | 0 | 7.962 | 8.65 |
| 4 | 50,000 | 87.785 | 123.168 | 7 | 73.314 | 8.36 |
| 4 | 200,000 | 259.005 | 330.900 | 20 | 227.262 | 7.47 |
| 8 | 5,000 | 18.713 | 26.358 | 0 | 7.414 | 7.07 |
| 8 | 50,000 | 89.456 | 119.458 | 4 | 72.688 | 6.91 |
| 8 | 200,000 | 248.237 | 312.596 | 20 | 215.882 | 6.54 |

### Parallel directory trial

The earlier walk listed and sorted the tree before it checked file metadata. When a saved index exists, the new walk splits sibling folders between workers and checks metadata while decoding that index. In a folder with more than 256 regular files, workers share the remaining file checks after the walk. It still checks every path, link and file. A complete match reuses the tree digest without copying each file digest.

The comparison ran `SIZE=<files> python3 s3-time.py <trial> s3-newbase s3-newhead` on eight Linux CPUs at nice level +15 under the shared lock. The two release builds were `345f30ca7` and `f0452d02f`. They ran `hard-eng verify --base HEAD --records <folder>` on the same generated fixture, alternating which build went first. Each build had two empty-store runs after the files aged, 20 hits and three separate process traces per size and layout. The standard fixture added files in folders of 100. A second layout put all generated files in one folder. Load is the one-minute average at the first hit. Times are milliseconds. CPU is median user and system time together, including children.

| Files | Build | Load | Cold runs | Warm median | Worst | Above 100 ms | Walk median | Worst walk | CPU |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 5,000 | Before | 8.43 | 133.944, 139.999 | 17.291 | 22.110 | 0 | 6.330 | 10.265 | 30.918 |
| 5,000 | After | 8.43 | 131.388, 135.018 | 18.564 | 27.736 | 0 | 7.739 | 11.383 | 29.678 |
| 50,000 | Before | 9.42 | 321.001, 298.766 | 66.977 | 96.237 | 0 | 49.782 | 81.788 | 165.687 |
| 50,000 | After | 9.42 | 272.785, 287.016 | 54.366 | 81.018 | 0 | 40.066 | 61.218 | 155.174 |
| 50,000 flat | Before | 6.67 | 305.400, 404.948 | 67.895 | 161.167 | 2 | 50.610 | 129.560 | 167.267 |
| 50,000 flat | After | 6.67 | 312.879, 389.949 | 65.644 | 95.046 | 0 | 50.457 | 75.872 | 160.849 |
| 200,000 | Before | 7.23 | 1139.366, 969.354 | 278.693 | 357.452 | 20 | 244.553 | 323.551 | 637.463 |
| 200,000 | After | 7.23 | 945.733, 902.764 | 212.861 | 333.244 | 20 | 185.446 | 303.497 | 589.295 |

At 50,000 files in the standard layout the warm median improved by a factor of 1.232. The cold median fell from 309.883 to 279.901 ms. With the generated files in one folder the gain was smaller, a factor of 1.034. At 5,000 files the warm median and worst time rose. At 200,000 files every hit exceeded 100 ms.

All 24 traces showed 19 Git starts and no job tool. Both jobs passed throughout. The JUnit cases, LCOV bytes and coverage evidence agreed with the cold control for each fixture. Every hit restored the exact JUnit bytes of its source run. Two separate trials checked a file among 32 sibling folders and a file beyond the first 256 in one folder. Changing each saved metadata field or the clock boundary forced a fresh read. Changing the installed bytes while restoring size and modification time failed the test that read them.

## Offline Flutter trial

A generated app used Flutter 3.50.2, Dart 3.14.2, a private package cache and a path dependency. Enabling `prefer_final_locals` in that dependency left the app's clean report byte-identical. Enabling it in the app gave that diagnostic and exit 1. Both trials used fresh analysis caches.

| Input | Covered by key | Opened in the clean run |
|---|---|---|
| App analysis_options.yaml | Yes | Yes |
| package:flutter_lints/flutter.yaml | Yes | Yes |
| package:lints/recommended.yaml | Yes | Yes |
| package:lints/core.yaml | Yes | Yes |
| Framework lib/analysis_options.yaml | Yes | No |
| Framework development plugin root | No | No |

A separate control enabled the plugin by path. The analyzer wrote a new entry point and manifest under its analysis cache, opened the plugin's own manifest and launched a separate `dart pub upgrade`. Offline resolution lacked a dependency. This trial did not establish plugin execution. The analyzer still returned an empty report with exit zero. Storage stays off for active plugins.

Run 25 used `python3 25g-flutter-proof.py proof <binary>` to time `hard-eng check --base HEAD --records <folder>` from release build `56c776d6d`. This app found Flutter on PATH and had no SDK pin.

The first run stored a clean report in 16.016 s (load not recorded). Across 20 hits the median was 43.628 ms and the worst was 57.703 ms (load not recorded). A separate process trace showed nine Git starts and no Dart start. A second worktree also hit. Changing app options, the last included YAML file, a path dependency source or the SDK version file caused separate misses. Each restoration hit again.

## Five historical changes

Run 25 used `python3 25g-trace.py <batch> <case>` with Bun 1.5.0 for the timings. Cases 2, 15, 18, 19 and 39 correspond to the rows below in order. The static comparison used `python3 25g-compare.py <binary>` with release build `d96619a50`. The warm estimate below used `python3 25g-estimate.py` on those traces.

The change numbers follow the [20-change comparison](impact-causes.md). All five use the same installed dependencies and fixed deployment map. On each base, a test belongs to the observed set if it opened a changed path, looked for a missing path later added, or was itself changed. New tests also belong. The extra column counts selected tests outside this set. They may still matter in another execution.

Bun 1.5.0 reused a process across files in a two-worker probe. To attribute operations, each test file ran in its own process with its usual preload. Linux `strace -ff -yy -e trace=%file` followed each process tree separately. The control put an import, a file read, a worker and a preload in distinct tests. Each input appeared only with its own test. A missing lookup appeared only with the direct read. Deliberately assigning the worker input to that reader failed validation.

The test file with the most bytes in the five bases was 35,374 bytes. Its traced run peaked at 194,105,344 bytes in its scope. Child maximum RSS was 218,768 KiB. Three slots fit below 8 GiB using either reading. Each batch had a 9 GiB hard limit, no swap and a 6 GiB available-memory floor before each start. The two timings use the same isolated schedule. Their difference measures tracing plus trace writes. It excludes parsing and the cost of changing from ordinary shared workers.

| Change | Static | Observed | All | Missed | Extra | Planted file | Readers | Failures | Plain s | Traced s | Load |
|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|
| 2 | 437 | 307 | 437 | 0 | 130 | 71fa2 | 302 | 302 | 81.328 | 105.073 | load not recorded |
| 8 | 378 | 105 | 378 | 0 | 273 | 674ed | 105 | 104 | 97.485 | 167.073 | load not recorded |
| 9 | 378 | 104 | 378 | 0 | 274 | ef15b | 104 | 103 | 72.383 | 93.426 | load not recorded |
| 10 | 378 | 104 | 378 | 0 | 274 | ef15b | 104 | 103 | 67.519 | 92.691 | load not recorded |
| 19 | 378 | 105 | 378 | 0 | 273 | 2bd68 | 105 | 105 | 73.254 | 117.871 | load not recorded |

Each full run with a planted exception used a changed source. File IDs use the path hashes in the 20-change comparison. The reader column counts tests that opened that file. The failure column counts tests reporting the exception. On change 19 one other test failed the same assertion in all three batches. It is excluded from the failure column. Opening a source does not imply executing it. A bundler can read it without running it. Removing an observed test from each pick exposed one miss in every row.

The static pick included all 1,949 test files counted across five changes, 1,224 beyond the 725 observed. No newly added path matched a failed lookup in these five. The missing-path control above covers that part of capture.

## Can each test file have a stored result?

On a cold run, each file must execute under the tracer. The untraced batches took 391.969 s together (load not recorded). With tracing they took 576.134 s (load not recorded), an increase of 47.0%.

For a warm estimate, a Python trial precomputed path and content digests once per checkout and a marker per missing name. Combining these values into one SHA-256 key per test took 17.605 to 20.326 ms per batch across the five medians of 20 runs each, or 46.513 to 50.105 microseconds per test (load not recorded). That excludes walking, reading, hashing shared files, validating absences, external inputs and restoring reports. It is only the cost of combining digests.

A recorded set of opens and missing paths can explain why to rerun a test. It cannot prove the next run would read the same inputs. The isolated runs observed temporary files, system libraries, fonts and time zone data outside the checkout. A directory listing, environment value, clock, random value or service response can change the next branch before the first new path is opened. A missing-path check needs directory membership, case and link resolution, including new candidates for module lookup.

A reusable result would need a fixed process environment, complete input tracking and isolation from writes by other tests. On every execution replace the trace only after a whole successful run with unchanged inputs. Keep the old record out of use after an incomplete trace, a failed run or an input that cannot be verified. Recheck the recorded misses and directory contents as well as the bytes on every lookup. Start a new file cold.

Shared setup and a changed preload still require all affected tests. The real copy has global DOM state and module mocks. Its normal workers run multiple files, so these single-file runs cannot establish order independence. A shared worker with unproven state must run as a unit. Keep coverage whole until per-file results have the same paths, instrumentation and source version, the merge can account for each file exactly once and the merged output agrees with a clean run. Never reuse a slice to claim a whole package passed.

Linux strace is unavailable on macOS. A Mac implementation needs a permitted way to observe children, file opens, directory reads and failed lookups, plus a check for dropped events. A log of successful opens alone cannot supply the missing paths. Repeat the attribution and planted failure trials there before relying on it.

### Recommendation

Keep the package as the stored unit. Use traces to check proposed selections.

Try per-file reuse only after isolation, complete input capture and merged coverage agree with whole jobs on both systems.
