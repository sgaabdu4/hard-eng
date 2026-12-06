# Hosted test data

Use this when E2E cases run against a hosted environment.

- Get a run tag string from `python3 .hooks/hard-eng.py e2e-tag`. Store it on every created row, and remove those rows at the end, including on failure.
- Declare `e2e.leftovers` in `hard-eng.gates.json`: a command that prints `0` when no older tagged rows remain.
- Run `python3 .hooks/hard-eng.py e2e-cleanup` in the hosted E2E CI job.
- Where removal is not possible (sent messages, test-mode payments), use a test-only tenant or country that default staff queries exclude.
