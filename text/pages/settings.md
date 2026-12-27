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
  "own_checks": [{ "check": ".github/workflows/project.yml#licences", "why": "no other check reads the licences", "minutes": 2, "caught": "one copyleft package in May" }],
  "deploy_units": [{ "name": "site", "path": "apps/web" }],
  "functions": [{ "folder": "functions/feed", "events": ["databases.main.tables.posts.rows.*.update"], "writes": ["databases.main.tables.log"] }]
}
```

- `deploy_units`: `hard-eng units` and `hard-eng impact` need it.
- `environments`: each has its settings that are not secret in `environments/<name>.json`.
- `prepare`: runs on the hosted machine after the packages are installed. `prepare_variables` are repository variables of the host that it gets, never secrets.
- `flutter` or `dart`: the one SDK version of the hosted machine.
- `delivery`: a command that prints `{"status": "passed", "revision": "<full ID of the live commit>"}`, for `hard-eng delivered`.
- `way_minutes`: how long the checks of a request, and then the way of a push to live, can take with all the `timeout-minutes` of their jobs; 30 without it. Only a person merges a change of it.
- `own_checks`: the checks of the project that Hard Eng does not know: a job that a request waits for, a Git hook, or a command of an agent hook (`.claude/settings.json#<command>`). A new one that is not listed is refused, and so is a new step that does what `check` or `verify` does. The `timeout-minutes` of a job is at most three times its `minutes`, or 10. Only a person merges a change of the list.
- `functions`: what no check can read of a backend function, so that one that starts itself is found. `events` when its settings are in another repository, `writes` when the ids of its tables come from outside the code; with more than one table there, a write that shows none is named and not judged.
- `screens.apps`: `"none": "<why>"` in place of `words` for an app with no screen check. While its pages are measured, the browser calls only this machine; `"--open", "api.example.com"` in `words` lets the pages call that host too. The server of the app itself is not held back, so give it test settings.
