# Settings

`hard-eng.json` in the top folder. It is optional, but it needs `schema_version` when it is there.

A wrong entry is named with what it takes. This example holds every setting but `dart`:

```json
{
  "schema_version": 1,
  "base_branch": "develop",
  "environments": ["local", "staging", "production"],
  "screens": {
    "pages": ["apps/web/app"],
    "library": ["packages/ui/src"],
    "apps": [{ "app": "apps/web", "words": ["--start", "bun run start"] }]
  },
  "prepare": ["bun run generate"],
  "prepare_variables": ["API_URL"],
  "flutter": "3.47.9",
  "xcode_settings": ["CODE_SIGNING_ALLOWED=NO"],
  "delivery": [{ "name": "site", "command": ["bun", "run", "live-commit"], "branch": "main" }],
  "way_minutes": 20,
  "deploy_units": [{ "name": "site", "path": "apps/web" }],
  "functions": [{ "folder": "functions/feed", "events": ["databases.main.tables.posts.rows.*.update"], "writes": ["databases.main.tables.log"] }]
}
```

- `deploy_units`: `hard-eng units` and `hard-eng impact` need it.
- `environments`: each has its settings that are not secret in `environments/<name>.json`.
- `prepare`: runs on the hosted machine after the packages are installed. `prepare_variables` are repository variables of the host that it gets, never secrets.
- `flutter` or `dart`: the one SDK version of the hosted machine.
- `delivery`: a command that prints `{"status": "passed", "revision": "<full ID of the live commit>"}`, for `hard-eng delivered`.
- `way_minutes`: how long the checks of a request, and then a push up to its deploy, can take with all the `timeout-minutes` of the jobs that run one after the other; 30 without it. `decide` also refuses a request whose jobs really worked over 20 minutes one after the other, or over this time when it is longer, and over one and a half times as long as usual in the project. The time in which a job waits for a machine or a person does not count. Only a person merges a change of it. Not judged: GitLab, a called workflow of another repository, and a deploy that starts when another workflow has ended (`workflow_run`).
- `functions`: what no check can read of a backend function, so that one that starts itself is found. `events` when its settings are in another repository, `writes` when the ids of its tables come from outside the code; with more than one table there, a write that shows none is named and not judged.
- `screens.apps`: `"none": "<why>"` in place of `words` for an app with no screen check. While its pages are measured, the browser calls only this machine; `"--open", "api.example.com"` in `words` lets the pages call that host too. The server of the app itself is not held back, so give it test settings.
