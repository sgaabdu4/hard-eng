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
  "own_checks": [{ "check": ".github/workflows/project.yml#licences", "why": "no other check reads the licences", "minutes": 2, "caught": "one copyleft package in May" }],
  "deploy_units": [{ "name": "site", "path": "apps/web" }],
  "functions": [{ "folder": "functions/feed", "events": ["databases.main.tables.posts.rows.*.update"], "writes": ["databases.main.tables.log"] }],
  "report_to_hard_eng": true
}
```

- `deploy_units`: `hard-eng units` and `hard-eng impact` need it.
- `environments`: each has its settings that are not secret in `environments/<name>.json`.
- `prepare`: runs on the hosted machine after the packages are installed. `prepare_variables` are repository variables of the host that it gets, never secrets.
- `flutter` or `dart`: the one SDK version of the hosted machine.
- `delivery`: a command that prints `{"status": "passed", "revision": "<full ID of the live commit>"}`, for `hard-eng delivered`.
- `own_checks`: the checks of the project that Hard Eng does not know: a job in GitHub's workflows that runs while a request is open, a Git hook (a file in `.githooks` or `.husky`, or a list of `pre-commit`, `lefthook` or `overcommit`), or a command of an agent hook that can stop it (`.claude/settings.json#<command>`). Other hosts are not judged, and a job with `hard-eng stack -- <command>` needs no entry. A new one that is not listed is refused, and so is a new step that does what `check` or `verify` does. The `timeout-minutes` of a job is at most three times its `minutes`, or 10. Only a person merges a change of the list.
- `functions`: what no check can read of a backend function, so that one that starts itself is found. `events` when its settings are in another repository, `writes` when the ids of its tables come from outside the code; with more than one table there, a write that shows none is named and not judged.
- `screens.apps`: `"none": "<why>"` in place of `words` for an app with no screen check. While its pages are measured, the browser calls only this machine; `"--open", "api.example.com"` in `words` lets the pages call that host too. The server of the app itself is not held back, so give it test settings.
- `report_to_hard_eng`: a lesson or an idea that helps every repository becomes a public issue of Hard Eng, written by the account of `gh`, so that account is seen. Only words of a fixed public list about programs may stand in it, with no name of this project and no shape of an address, a file, code or a long number. Code cannot close this fully: public words together can still tell something about this project. Switch it on only where that is acceptable. It counts once it is on the base branch that the default branch of the host names, the host is asked again just before a report is sent, and `decide` leaves switching it on to a person. Without it nothing is asked or kept.
