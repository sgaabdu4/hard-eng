# Reuse a passed job on GitHub Actions

Only a heavy job whose result depends solely on the tree may ask. If the work fits an existing Hard Eng gate or local-stack job, put it there without adding a `reuse` step.
Never add `reuse` to deploys, staging journeys, live checks, Hard Eng’s own gate jobs, matrix jobs or called workflows.

Use a runner with uv and the GitHub CLI. Keep setup unconditional. Match `--job` to the job key and put this exact `if` on every later step.
Remove commented reuse commands and move other steps that name `hard-eng.py` to a job without reuse.
The check misses commands hidden by YAML escapes inside a word or assembled at run time from variables, expressions or script files.

```yaml
name: Tests
on: [push, pull_request]
permissions: {}
concurrency:
  group: tests-${{ github.ref }}
  cancel-in-progress: true
jobs:
  tests:
    name: tests
    runs-on: ubuntu-latest
    permissions:
      actions: read # Read earlier job records.
      checks: read # Verify check runs on the commit.
      contents: read # Check out the tree.
      pull-requests: read # Find the merged pull request.
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1
        with:
          fetch-depth: 0
          persist-credentials: false
      - id: prior
        env:
          GH_TOKEN: ${{ github.token }}
        run: uv run --no-project --with pyyaml python .hooks/hard-eng.py reuse --job tests
      - if: steps.prior.outputs.reused != 'true'
        run: ./scripts/test.sh
```

GitHub records a skipped step when the earlier run covers this tree. Hard Eng follows that record back to the run that did the work.
A skip inside a script can look like fresh success. A second condition can hide a real pass.
