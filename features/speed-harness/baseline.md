# Speed harness: measured baseline (14 Dec 2026)

Machine: the maintainer's Mac. Rows below come from develop `94476739e` unless the raw-file table names `4fd4182bf` (the owner's baseline of the same day). Load average was 103 to 130 during the local runs (other agents ran at the same time), so local wall times are high. Each multiplier in the plan is re-measured by its slice under the same conditions on both sides: 2 runs each side, no cache, inside a real check.

## Stop check (`check --quick`)

| What | Command | Result |
| --- | --- | --- |
| Whole Stop check, pass | `python3 .hooks/hard-eng.py check --quick`, each line timestamped | 24 s and 26 s; first gate starts at 6.1 s and 9.2 s; all gates except `secrets-files` end by 8.4 s and 11.7 s |
| `secrets-files` gate | same run | 16.7 s and 17.8 s (`gitleaks` reports 2.4 s to 2.7 s of scanning) |
| Snapshot copy in the gate | `gitleaks_scan.copy_scan_tree` under `cProfile`, 2 runs | 10.1 s each, 4,497 files; `os.link` 4.6 s, `lstat` and `realpath` 3.5 s |
| `gitleaks dir` on the snapshot | wall clock, 3 runs | 8.4 s, 9.1 s, 15.1 s at the higher load; its own report says 2.4 s to 14.9 s |
| `gitleaks dir` on 2 files | wall clock, 2 runs | 0.06 s and 0.09 s: the cost grows with the file count, not with start-up |
| Snapshot delete | `shutil.rmtree` | 3.6 s |
| Git object IDs for every tracked file | `git ls-files -s` | 0.14 s for 3,949 entries, no file opens |
| Changed and new files | `git status --porcelain=v1 -z --untracked-files=all` | 1.6 s |
| Imports in the Stop check | `PYTHONPROFILEIMPORTTIME=1 … check --quick` | 0.8 s of the 6 s to 9 s before the first gate; the rest is not split yet |
| Output on pass | baseline file `check-quick-pass.out` | 7 lines, 361 bytes |
| Output on fail (4 Python faults, 5 reports, 1 duplicate) | baseline file `check-quick-fail.out` | 107 lines, 3,465 bytes |
| Same fail, written by hand as one line per fault | `wc -c` | 7 lines, 609 bytes (5.7x fewer bytes) |

## CI

| What | Command | Result |
| --- | --- | --- |
| Actions use, last 150 runs | `ci-usage` | 0 billed minutes: standard runners on a public repository are free; 4,708 runner-weighted minutes from `ci-usage` (each job rounded up to whole minutes and multiplied by its runner's rate); test shard medians 160 s to 328 s; shard 12 slowest (p90 402 s); `hard-eng-checks` median 66 s |
| Shard balance | median of the 12 shard medians | mean 223 s against the slowest 328 s |
| Test weights | `shard-times`, refreshed copy | 499 files, 8,658 s; 64 files had no weight (scaled by size); 20 heaviest files 48% |
| Browser test files (`tests/test_ui_*`, measured by `measure_pages`) | weight sum | about 27% of all test weight |
| Heaviest file | `uv run pytest tests/test_ui_faults_browser.py -n 4 --durations=0` | 72 tests pass in 150.6 s; call time 568.9 s; pytest setup 1.6 s |
| One browser test, per step | pytest plugin that times each `plain_step`, 10 tests | first `set` (starts the session) 3.40 s, `open` 0.57 s, `close` 0.98 s, `measure` about 1 s; about 74% of each test starts or closes the browser |
| Recent PR runs (from research) | two public runs | 5 min 52 s and 9 min 4 s; non-test steps 165 s and 141 s |

## Merges

| What | Command | Result |
| --- | --- | --- |
| CI runs per merged PR, last 30 PRs into develop | `gh pr list` and `gh run list` | median 2, mean 2.2, max 5; last run median 6.0 min; merge 1.3 min after the last run |
| Green runs run again after another PR merged | same data | at most 9 of 66 runs (14%), about 54 CI minutes over 30 PRs; at most 1.2x |
| GitHub merge queue | GitHub Docs and `gh api users/<owner>` | only for organization-owned repositories; this repository is user-owned |

## Static checks

| What | Command | Result |
| --- | --- | --- |
| `check --static` with one new hook file (coordinator run) | baseline file `check-static-fail.out` | `security` (Semgrep 1.187.0, 285 rules, 3,542 files) timed out at 600 s; recent passes 182 s and 197 s; `dead-code` 31.6 s; other static gates about 1 s each |
| Rules that need data from other files | gate commands and rule files | 0 of 285: no gate uses `--pro`, and the cache refuses a `--pro` scan |
| Per-file Semgrep reuse | `.hooks/gate_cache.py` (`semgrep_plan`, `left_out`) | already built; a key covers the whole rule set, tool and ignore files |
| Rule-set keys in the local store, last 14 days | count of `files-*.json` | 83 keys; 11 rule-file commits on develop in the same time |
| Security gate in a fresh worktree, this plan | `check --static --gate ./security` | the scan got no `--exclude`, so it reused no file; stopped after 12 min at load 111 to 130; the cause is not found yet |

## Installed projects

Read-only `python3 .hooks/hard-eng.py ci-usage --repo <owner/name> --runs 150` on three installed projects, plus the gate times printed in one recent passing PR run of each. Names are left out. Single runs: each slice measures again before it starts.

| Project | Stack | CI result |
| --- | --- | --- |
| A | Bun web app and Bun functions in one repository; self-hosted runners | Hard Eng job median 551 s, p90 859 s (run time median 468 s). Slowest gates in one run: Bun `tests` 263 s and 224 s, `security` 205 s and 181 s, `lint:boundaries` 114 s; other `tests` gates 40 s to 42 s |
| B | web app with deploy functions; self-hosted runners | gate job median 127 s, p90 374 s; deploy jobs 9 s to 70 s |
| C | Flutter app with an Appwrite backend; self-hosted macOS VM for tests | `Analyze & Test` median 840 s, p90 2,116 s on PRs. Slowest gates in one run: Flutter `tests` 1,027 s; type and lint gates 71 s to 158 s; `workspace-lockfiles` 145 s |

No Vitest or Deno tests gate is among the slow gates of A, B or C.

### Local check on a sealed copy (15 Dec 2026)

Project D: a web app with Appwrite functions, 1,498 files. A sealed local copy: local bare origin, `gh`, `codex` and `claude` stubbed, app addresses on a dead local port. It was updated with the release canary's path. The default local `check` runs 14 gates; security, tests, dead code and performance are left to CI. Two runs each, load 130 to 230, so the times are noisy.

| Hard Eng on the copy | `check` cold | `check` warm | Stop, passing change | Failing `check` bytes (seeded lint fault / as found) |
| --- | --- | --- | --- | --- |
| Release of 12 Dec (as installed) | 35.3 s, 35.7 s | 37.3 s, 38.8 s | 13.2 s | 99,467 / 102,230 |
| main `57bb266ff` | 25.6 s, 22.9 s | 37.1 s, 19.9 s | 7.3 s | 99,270 / 102,004 |

No `check` passed at either point: seven dependencies had newer releases. A Stop with nothing to check printed 71 bytes and 123 bytes.

## First-party list

| What | Command | Result |
| --- | --- | --- |
| Commits that edit the `known_first_party` line | `git log --since=2026-11-30 origin/develop -- pyproject.toml`, then the line in each diff | 120 of 123 |
| Deptry with no list, roots `. .hooks .agents/starters/python` | `uv run --no-sync --with deptry deptry … --config <copy without the list>` | deptry 0.25.1: 570 files, no issue |
| Deptry with no list, roots `. .hooks` | same | 2 issues, both the Python starter's own `main` module |
| Deptry today | `uv run --no-sync --with deptry deptry .` | 294 files, no issue; `.hooks` itself is not scanned |
| Time, 2 runs each | `/usr/bin/time -p` | today 0.83 s and 0.90 s; with the extra roots 1.22 s and 1.37 s (load about 60 to 90) |

## Raw files

| File | Command | develop |
| --- | --- | --- |
| [ci-usage.out](raw/ci-usage.md) | `python3 .hooks/hard-eng.py ci-usage --runs 150` | `4fd4182bf` |
| [check-quick-pass.out](raw/check-quick-pass.md), [check-quick-fail.out](raw/check-quick-fail.md) | `check --quick` on a clean tree, and with one seeded Python file of 4 faults | `4fd4182bf` |
| [check-static-pass.out](raw/check-static-pass.md), [check-static-fail.out](raw/check-static-fail.md) | `check --static`, the same two cases | `4fd4182bf` |
| [check-sizes.txt](raw/check-sizes.md) | `wc` and wall clock of the four check outputs | `4fd4182bf` |
| [bloat-audit.out](raw/bloat-audit.md) | `python3 .hooks/hard-eng.py bloat-audit` | `4fd4182bf` |
| [tool-pins.out](raw/tool-pins.md) | `python3 .hooks/hard-eng.py tool-pins` | `4fd4182bf` |
| [tool-pins-94476739e.out](raw/tool-pins-94476739e.md) | `python3 .hooks/hard-eng.py tool-pins` | `94476739e` |
| [shard-times.out](raw/shard-times.md) | `python3 .hooks/hard-eng.py shard-times` on recent CI JUnit files | `4fd4182bf` |
| [check-quick-timed-1.out](raw/check-quick-timed-1.md), [check-quick-timed-2.out](raw/check-quick-timed-2.md) | `check --quick`, each line timestamped | `94476739e` |

## Output size and tokens

Tokens are counted with the `o200k_base` tokenizer (tiktoken 0.12.0). It is a proxy: Claude's own counts differ. Slice 3 measures with the agent's real usage figures.

| Output | Bytes | Lines | Tokens |
| --- | --- | --- | --- |
| `check --quick` pass | 361 | 7 | 145 |
| `check --quick` fail (4 faults) | 3,465 | 107 | 1,153 |
| `check --static` pass | 163 | 3 | 38 |
| `check --static` fail | 3,893 | 43 | 991 |
| Hand-written one-line-per-fault form of the quick fail (a projection, not tool output) | 609 | 7 | 168 |

## Starting failures

| Check | Result |
| --- | --- |
| `tool-pins` on `94476739e` | exit 1: biome 2.6.10 (newest 2.6.11), fallow 3.56.0 (3.57.0), mise 2026.12.6 (2026.12.7), skylos 5.11.0 (5.12.0), uv 0.13.14 (0.13.15); Semgrep has a dated hold |
| local `check --static` | `security` timed out at 600 s with one changed hook file. Reproduced by the repair builder on develop `774782127` with 4 seeded Python faults: 1,088 s at load 79 to 130, failed on the seeded `shell=True`; Semgrep scanned all 834 targets; no gate-store entry for the rules key (83 keys in the main store, several new each day), so no file was reused |
| `bloat-audit` | 830 files; 1 thin wrapper module; 63 pass-through functions (review candidates, not failures) |

## macOS Flutter canary (push only)

| What | Command | Result |
| --- | --- | --- |
| Step times, 2 recent passing push runs | `gh api …/actions/runs/<id>/jobs` | checkout 10 s and 11 s; tool cache restore 45 s and 40 s (1.92 GB, 16 s of it unpacking); "Set up and check the new project" 156 s and 150 s |
| Longest gap in one job log | `gh run view --job <id> --log`, gaps between timestamps | 154 s with no output inside the set-up step, so the log cannot split it |
