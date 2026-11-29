---
name: gitlab
description: "Configure .gitlab-ci.yml pipelines, glab CLI authentication, GitLab merge request shipping, self-hosted GitLab subgroups, and GitLab CI job budgets when working in a GitLab-hosted repository."
---

# GitLab CI and merge request workflow

Installed only in GitLab repositories (detected from `origin` on `gitlab.com`, `gitlab.*`, `*.gitlab.*`, `GITLAB_CI=true`, or `.gitlab-ci.yml` without `.github/workflows/`). Non-GitLab repositories do not receive this skill, `.gitlab-ci.yml`, or `glab` rules.

## Prerequisites

- Install GitLab CLI (`glab`) and authenticate against the repository host (`glab auth login`, or `glab auth login --hostname <host>` for self-hosted GitLab).
- Push to GitLab over HTTPS so long pre-push checks do not drop an idle SSH connection.
- Enable **Pipelines must succeed** (`only_allow_merge_if_pipeline_succeeds`) and protect the shipping base branch in GitLab project settings:

```sh
glab api -X PUT projects/<url-encoded-project-path> -F only_allow_merge_if_pipeline_succeeds=true
```

## GitLab CI (`.gitlab-ci.yml`)

- Setup generates `.gitlab-ci.yml` when `hard-eng.gates.json` defines `shipping` and no `.gitlab-ci.yml` exists yet. Existing custom `.gitlab-ci.yml` pipelines are preserved rather than overwritten.
- Generated pipelines trigger on `merge_request_event` and base-branch pushes (`workflow: rules:`), run `hard-eng` with `BASE_SHA="${CI_MERGE_REQUEST_DIFF_BASE_SHA:-$CI_COMMIT_BEFORE_SHA}"`, set `interruptible: true` and `timeout:` from `shipping.ci_seconds`, upload `**/fallow.json` on failure, and run `pr-text` on merge requests.
- When a pytest gate sets `"shards": N`, setup generates `hard-eng-checks` (`--shard rest`), `hard-eng-tests` (`parallel: N`, `--shard "$CI_NODE_INDEX"`), and `hard-eng` (`--shard merge`).
- Blocking rules refuse `allow_failure` (boolean, dict, or rule-level), `when: manual|never|delayed|on_failure`, narrowing `changes:` filters, `after_script`-only checks, `before_script` early exits, overridden `BASE_SHA`/`PATH`, and non-blocking shell commands (`|| true`, `--quick`).

## Merge request shipping and guards

- Use the standard Hard Eng commands with the full GitLab MR URL (`https://<host>/<group>[/<subgroup>...]/<project>/-/merge_requests/<iid>`):
  - `python3 .hooks/hard-eng.py pr-text --pr <MR URL or IID>`
  - `python3 .hooks/hard-eng.py ship --plan <plan> --pr <MR URL> --stage ready`
  - `python3 .hooks/hard-eng.py ship --plan <plan> --pr <MR URL> --stage merge`
  - `python3 .hooks/hard-eng.py ship --plan <plan> --pr <MR URL> --stage delivered`
  - `python3 .hooks/hard-eng.py update-pr`
  - `python3 .hooks/hard-eng.py ci-usage`
- `ship --stage ready` verifies MR identity, non-fork source project, resolved discussions, current-with-base status, required pipeline jobs on HEAD (rejecting `allow_failure: true`, skipped/manual jobs, and durations above `shipping.ci_seconds`), MR text, and GitLab `/uploads/` UI evidence when `ui_paths` is set.
- `ship --stage merge` runs `glab mr merge <iid> --repo <host>/<project> --auto-merge=false --yes --sha <head>` (never `--skip-ci`), then verifies post-merge delivery (handling fast-forward merges where `merge_commit_sha` is null).
- PreToolUse and Codex rules block unverified `glab mr merge`, `glab mr accept`, `--auto-merge` on `mr create`/`new`/`update`, `--skip-ci`, typed `--rebase`, `glab api` merge/GraphQL/opaque calls, and `glab alias set`.
