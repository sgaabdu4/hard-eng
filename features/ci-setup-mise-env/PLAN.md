# Isolate pytest from hosting CI mise cache-hit environment variables

Status: Complete

## Outcome + scope

Prevent pytest runs under a warm `hard-eng-mise` CI cache (`MISE_CACHE_HIT=true`, `NATIVE_CACHE_HIT`, `HARD_ENG_NATIVE_DATA_DIR`) from leaking into `tests/test_ci_setup.py::generated_tools` or other fixture subprocesses, while keeping warm-cache `install` skipping intact when a test sets `MISE_CACHE_HIT=true` directly. Non-goals: changing `.hooks/` code, changing workflow cache behavior, or altering tests that explicitly pass `MISE_CACHE_HIT`.
Journeys: N/A — test-isolation bug fix only; no user-facing or cross-channel journey changes.

## Sources + coverage

Sources: Coordinator escaped base-branch bug reports from PR #1271 and PR #1262 (`tests/test_ci_setup.py:487` `ValueError` under `MISE_CACHE_HIT=true`), read in full
Reviewer: N/A — small escaped base-branch bug fix
Deliverables: None

- Escaped bug on `develop` (`9f287dfd5`): strip hosting `MISE_CACHE_HIT`, `NATIVE_CACHE_HIT`, and `HARD_ENG_NATIVE_DATA_DIR` in `tests/conftest.py` and clear `MISE_CACHE_HIT` in `tests/test_ci_setup.py::generated_tools` with a failing repro test first: In scope — `generated_tools` returns both `install` and `exec` tools even when `MISE_CACHE_HIT=true` is set in `os.environ`, warm-cache runs with explicit `MISE_CACHE_HIT=true` still skip `install` (covered by `tests/test_mise_cache.py`), and `tests/conftest.py` strips `MISE_CACHE_HIT`, `NATIVE_CACHE_HIT`, and `HARD_ENG_NATIVE_DATA_DIR` at import

## Repository context

Owners: `tests/conftest.py`, `tests/test_ci_setup.py`.
Same cause: Escaped bug introduced by PR #1269 on `develop` (`9f287dfd5`): when a CI test shard restores `hard-eng-mise`, the hosting workflow step sets `MISE_CACHE_HIT=true` in `os.environ`. `tests/conftest.py` stripped `GITHUB_ACTIONS`, `GITHUB_EVENT_NAME`, `GITHUB_EVENT_PATH`, and `HARD_ENG_GATE_STORE`, but not `MISE_CACHE_HIT`, `NATIVE_CACHE_HIT`, or `HARD_ENG_NATIVE_DATA_DIR`; and `generated_tools` passed `**os.environ` directly into `checks["run"]`, causing `[ "$MISE_CACHE_HIT" = true ]` to skip `install` and crash `install, execute = map(shlex.split, output.splitlines())`. Audited every other test in `tests/` that runs workflow `run` scripts or passes `os.environ` (`test_apple_jobs.py`, `test_canary_reuse.py`, `test_mise_cache.py`, `test_shard_workflow.py`, `test_tool_environment.py`, `test_runner_variable.py`, `test_pr_text.py`, `test_gitlab_ci.py`); none of them inherit `MISE_CACHE_HIT` or `NATIVE_CACHE_HIT`.
Single source: `tests/conftest.py` owns stripping hosting CI environment variables at test startup (`_HOST_ENV`, `_CACHE_ENV`, `HARD_ENG_NATIVE_DATA_DIR`), and `generated_tools` explicitly clears `MISE_CACHE_HIT` so isolated or monkeypatched calls stay deterministic.

## Decisions + authorization

Blockers: None
Handoff: Approval
Authority: Autonomous — the coordinator authorized an immediate base-branch bug fix on `fix/ci-setup-mise-env` from `origin/develop` (`9f287dfd5`), with no `.hooks/` edits, without merging or watching.

## Acceptance + steps

- [x] Regression: `generated_tools` returns both `install` and `exec` tools even when `MISE_CACHE_HIT=true` is set in `os.environ`, warm-cache runs with explicit `MISE_CACHE_HIT=true` still skip `install` (covered by `tests/test_mise_cache.py`), and `tests/conftest.py` strips `MISE_CACHE_HIT`, `NATIVE_CACHE_HIT`, and `HARD_ENG_NATIVE_DATA_DIR` at import → `tests/test_ci_setup.py::test_generated_tools_ignores_hosting_mise_cache_hit_env` and `tests/test_mise_cache.py` (repro fails before the fix in `tests/conftest.py`)

## Baseline + execution

Result: Passed
Evidence: On `origin/develop` (`9f287dfd5`), `tests/test_ci_setup.py::test_generated_tools_ignores_hosting_mise_cache_hit_env` reproduced the exact CI failure (`ValueError: not enough values to unpack (expected 2, got 1)` at `tests/test_ci_setup.py:487`).
Execution: One builder, this session. Follow strict plan -> red test -> minimal fix -> complete plan commit order, verify under `MISE_CACHE_HIT=true NATIVE_CACHE_HIT=true HARD_ENG_NATIVE_DATA_DIR=/tmp/fake`, run independent review and `Complete` check, and open a priority PR into `develop`.

## Risks + recovery

1. Clearing `MISE_CACHE_HIT` in `conftest.py` must not break tests that intentionally test warm-cache skipping (`tests/test_mise_cache.py`). Recovery: `tests/test_mise_cache.py` passes `MISE_CACHE_HIT` explicitly to its subprocess env and is re-run under warm CI env vars to verify.
2. `tests/conftest.py` sits at the 1,000-line limit. Recovery: replace the four single-line `os.environ.pop` calls with a four-line tuple loop so `tests/conftest.py` stays at 1,000 lines.

## ux_reference

N/A — test-harness environment isolation only; no visible UI.

## Verification

Result: Passed
Evidence: Repro commit `3fccda073` failed `tests/test_ci_setup.py::test_generated_tools_ignores_hosting_mise_cache_hit_env` with `ValueError: not enough values to unpack (expected 2, got 1)` at `tests/test_ci_setup.py:487`. After the fix, warm-cache CI env pytest (`MISE_CACHE_HIT=true NATIVE_CACHE_HIT=true HARD_ENG_NATIVE_DATA_DIR=/tmp/fake`) passed across `tests/test_ci_setup.py`, `tests/test_mise_cache.py`, `tests/test_tool_environment.py`, `tests/test_apple_jobs.py`, `tests/test_runner_variable.py`, `tests/test_base_gate_cache.py`, `tests/test_tool_setup.py`, and `tests/test_shard_workflow.py` (223 passed, 0 failed). `ruff format`, `ruff check`, complexity, annotations, `pyrefly@1.5.3` (0 diagnostics), and line counts (`tests/conftest.py`: 1,000, `tests/test_ci_setup.py`: 983) all passed.
E2E: N/A — test-harness environment isolation only; no user-facing journey.
Real service: N/A — test-harness environment isolation calls no outside service.
AI calls: N/A — no AI or paid-media call is added.
Retro: Escaped base-branch bug from PR #1269 (new CI workflow env vars `MISE_CACHE_HIT`, `NATIVE_CACHE_HIT`, and `HARD_ENG_NATIVE_DATA_DIR` were not stripped by `tests/conftest.py` or `generated_tools`, and PR #1269's own CI ran cold so `MISE_CACHE_HIT` was empty) → `tests/test_ci_setup.py::test_generated_tools_ignores_hosting_mise_cache_hit_env` now proves isolation at the pytest gate; `ruff` caught `SIM905` and `ISC004` locally → fixed immediately before push.

Delivery target: Merge
Delivery: Pending — awaiting priority merge to `develop`.
