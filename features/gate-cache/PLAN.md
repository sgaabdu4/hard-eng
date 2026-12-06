# A gate whose exact inputs already passed does not run again

Status: Ready

## Outcome + scope

The security gate (Semgrep) and the uv and Deno freshness gates keep a content-addressed record of their passes. A whole-gate hit skips the gate and prints the gate and its key. A Semgrep miss scans only the files that have no pass for the same rules, tool and bytes. CI keeps the record in the platform cache, so a PR reads its base branch's passes. No check is skipped, sampled or weakened: any input that the key cannot name means the gate runs. Non-goals: caching any other role, a new queue, any change to the gate order or to what a gate reports.

## Sources + coverage

Sources: /Users/abid/hard-eng-wt/gate-cache-BRIEF.md (builder brief); research item 1 of the 2026-12-05 determinism findings (Semgrep 36 to 146 s and Freshness 20 to 85 s per PR, measured).
Deliverables: None

## Repository context

Owners: `run_gate`, `run_limited_gate` and `run_settled` in `.hooks/gate_runner.py` (the gate run and its verdict); `semgrep_report.py` (the report checks); `freshness.py` (the day-floored verdict); `.github/hard-eng.yml` and `ci_setup.py` (the shipped workflow); `gitlab_ci.py` (the GitLab file). New owner: `.hooks/gate_cache.py` (the key, the store and the Semgrep file plan). `gate_runner.py` has 963 lines, so it gets only short calls.
Same cause: every PR scans every file again because nothing records a pass by content. `compiler_twin.py` already reuses a result within one run by byte identity; this change reuses it across runs.
Single source: one store in the git common folder (`hard-eng/gate-cache`), shared by worktrees; in CI the same folder is the platform cache path.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous. The owner asked for the fastest CI with no check weakened, in the brief for this task.
Decisions:

1. Cached roles: `security` when it runs Semgrep through the managed `uvx semgrep@<pin>`, and `freshness` when its tool is uv or Deno. Bun and Poetry use a live clock and Dart can ask a live resolver, so those run each time. Every other role runs as before.
2. Semgrep key K = SHA-256 over: the format number; the final command, with each local `--config` path replaced by the SHA-256 of its bytes and the `--jobs` value left out; the bytes of each registry pack, fetched from the URL Semgrep uses (`SEMGREP_URL` or `https://semgrep.dev`, `/c/<pack>`) with Semgrep's own User-Agent (a proxy capture showed the same bytes as Semgrep's own fetch); the SHA-256 of every `RECORD` file in the uvx environment that the command resolves to (each `RECORD` lists the SHA-256 of every file of its package, `semgrep-core` included); the bytes of `gate_cache.py`, `semgrep_report.py` and the modules it imports; every `SEMGREP_` variable. Not cached when: a Semgrep login token is set, a config is neither a local file nor a registry pack, `--pro` or `--project-root` is given, the gate has a debt record, the run is related-only, a shard or a recording, or a fetch fails.
3. Whole-gate key W = K plus the name and content SHA-256 of every file that Git lists in the package folder. A hit is one file read. A hit prints `PASS <gate> (inputs unchanged since a passing run, cache key <W>; elapsed 0.000s)` after the usual `CHECK` line, and skips the time record, the memory record and the debt judge.
4. A Semgrep miss passes Semgrep one anchored `--exclude` for each listed file whose recorded SHA-256 matches. A file the record does not know is scanned. Semgrep ignores excludes for files named as targets, so those always scan. The smallest excluded file stays in the scan, so every report still holds a scan and its checks. When the excludes would pass 200 KB of arguments, the scan runs in full.
5. A record is written only when the gate passes after the debt judge and the time limit. A file is recorded when the report scanned it with no partial-parse line and no timeout, its bytes are the same after the scan as before, and the registry packs fetched again after the scan match the key. W is written only when every scanned file is a listed file and no file was partly parsed, so a skip never hides a printed gap.
6. Freshness key = the gate entry (command and holds), the bytes of every manifest and lockfile the tool reads, the cutoff day, the tool binary bytes and the registry variables. A yank inside the same day is not seen until the next day: a stated limit, the same one the day floor already has.
7. Store: `<git common dir>/hard-eng/gate-cache/`, one JSON file per whole-gate key and one per Semgrep key. Writes go to a temporary file and `os.replace`. An entry whose format or key does not match is ignored. A write removes entries older than 14 days.
8. CI: the checks job restores and saves the store with `actions/cache`, keyed by OS and commit, with an OS prefix as restore key, so a PR reads the newest record of its base branch. GitLab keeps the same folder in its job cache.

## Acceptance + steps

- [ ] A changed input file forces the gate to run → `tests/test_gate_cache.py`
- [ ] Changed tool bytes force the gate to run → `tests/test_gate_cache.py`
- [ ] A changed config forces the gate to run → `tests/test_gate_cache.py`
- [ ] A changed environment forces the gate to run → `tests/test_gate_cache.py`
- [ ] A failed earlier run leaves no record, so the gate runs → `tests/test_gate_cache.py`
- [ ] A corrupt or foreign entry is ignored → `tests/test_gate_cache.py`
- [ ] A Semgrep miss scans only files with no matching pass, and a real cached merge gives the same findings as a fresh scan, including a file that changes a finding → `tests/test_gate_cache.py` and a real-tool comparison
- [ ] Freshness reruns on a new day or a changed lockfile → `tests/test_gate_cache.py`
- [ ] The shipped workflow and the GitLab file keep the store → `tests/test_gate_cache.py`
- [ ] Replays on this repository and one installed project: first run, unchanged run, run after one file change

## Baseline + execution

Result: Pending
Evidence: Pending
Execution: one builder; store and key first, then the Semgrep file plan, then freshness, then CI, then the replays.

## Risks + recovery

- The registry could change between the key fetch and Semgrep's fetch. The fetch after the scan must match, or nothing is written.
- Many excludes could slow Semgrep. Measured on this repository: 549 excludes, 5.9 s against 24.2 s for the full scan.
- Recovery: revert the commits; delete `.git/hard-eng/gate-cache`. An old record is ignored by a new format number.

## ux_reference

N/A — no screen changes.

## Verification

Result: Pending
Evidence: Pending

Delivery target: Merge
Delivery: Pending — the builder does not push; the coordinator ships it.
