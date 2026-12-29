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
- `functions`: what no check can read of a backend function, so that one that starts itself is found. `events` when its settings are in another repository, `writes` when the ids of its tables come from outside the code; with more than one table there, a write that shows none is named and not judged.
- `screens.apps`: `"none": "<why>"` in place of `words` for an app with no screen check. While its pages are measured, the browser calls only this machine; `"--open", "api.example.com"` in `words` lets the pages call that host too. The server of the app itself is not held back, so give it test settings.
- `report_to_hard_eng`: a lesson or an idea that helps every repository becomes a public issue of Hard Eng, written by the account of `gh`, so that account is seen. It is one line of at most 12 words of a fixed public list about programs, with no name of this project, no digit and no sign, two a day. This stops an accident, and no agent that wants to give something away: 12 chosen words can still carry about 21 characters of a key. Switch it on only where that is acceptable. A fault goes out as a made-up project that shows it (`hard-eng learn --fault <file>`, five a day): it is tried with the newest version first, and only words that stand in the public files of Hard Eng may be in it. That is wider than 12 words, and stops accidents too, not intent. It counts once it is on the base branch that the default branch of the host names, the host is asked again just before a report is sent, and `decide` leaves switching it on, and another `base_branch`, to a person. Without it nothing is sent, and nothing is asked or kept but by `learn --fault`, which asks GitHub for the newest version and leaves the tried text as a file for you.
