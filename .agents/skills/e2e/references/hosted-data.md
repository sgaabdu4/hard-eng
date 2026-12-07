# Hosted test data

Use this when E2E cases run against a hosted environment.

- Get a run tag string from `python3 .hooks/hard-eng.py e2e-tag`. Store it on every created row, and remove those rows at the end, including on failure.
- Declare `e2e.leftovers` in `hard-eng.gates.json`: a command that prints `0` when no rows with this run's tag remain. The tag is `he-e2e-` and the run id, which comes from the first of these variables that is set: `HARD_ENG_E2E_RUN_ID`, `GITHUB_RUN_ID`, `CI_PIPELINE_ID`. The command reads the three in the same order. Count only this run's rows: other runs can use the same hosted environment at the same time. Jobs or shards of one run that run at the same time share `GITHUB_RUN_ID`, so give each its own `HARD_ENG_E2E_RUN_ID`, such as the run id and the shard number. Set it on the whole job, so that the cleanup step sees it too.
- Run `python3 .hooks/hard-eng.py e2e-cleanup` in the hosted E2E CI job.
- Where removal is not possible (sent messages, test-mode payments), use a test-only tenant or country that default staff queries exclude.
